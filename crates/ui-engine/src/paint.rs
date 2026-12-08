//! Encodes the laid-out scene tree into a Vello scene (CPU-side only).

use core_protocol::{BoxShadow, Color, NodeId, NodeKind, Paint, ROOT_NODE_ID, Style};
use parley::PositionedLayoutItem;
use parley::editing::Selection;
use vello::kurbo::{
    Affine, BezPath, Diagonal2, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke, Vec2,
};
use vello::peniko::{Color as VColor, Fill, Mix};
use vello::{FontEmbolden, Glyph, Scene};

use crate::gradient::{GradientBrush, gradient_brush};
use crate::layout::{LayoutRect, clips_content};
use crate::scene_tree::CachedPaint;
use crate::shapes::{fit_radii, shrink, single_radius, spread_radii};
use crate::{Node, SceneTree};

/// Highlight color of selections whose paragraph has no `selectionColor`.
const DEFAULT_SELECTION_COLOR: Color = Color::rgba(0x33, 0x90, 0xff, 0x66);

/// Caret width in logical px.
const CARET_WIDTH: f32 = 1.0;

/// Outline expansion for synthetic bold, as a fraction of the font size.
const SYNTHETIC_BOLD_EM: f64 = 0.02;

/// Tolerance for flattening rounded rects into the even-odd shadow paths, in logical px.
const PATH_TOLERANCE: f64 = 0.1;

/// How far past its rect a blurred shape is visible: Vello cuts the gaussian at 2.5
/// standard deviations, and the standard deviation is half the CSS blur.
fn blur_reach(blur: f32) -> f64 {
    blur.max(0.0) as f64 * 1.25
}

fn offset(shadow: &BoxShadow) -> Vec2 {
    Vec2::new(shadow.offset_x as f64, shadow.offset_y as f64)
}

/// `outer` with `hole` cut out (even-odd).
fn ring(outer: &impl Shape, hole: &impl Shape) -> BezPath {
    let mut path = outer.to_path(PATH_TOLERANCE);
    path.extend(hole.path_elements(PATH_TOLERANCE));
    path
}

/// Draws the outer shadows of the border box `shape`, bottom one first, only outside it.
fn paint_outer_shadows(
    scene: &mut Scene,
    transform: Affine,
    shape: &RoundedRect,
    shadows: &[BoxShadow],
    current_color: Color,
) {
    let rect = shape.rect();
    let reach = shadows
        .iter()
        .filter(|s| !s.inset)
        .map(|s| {
            blur_reach(s.blur) + s.spread.max(0.0) as f64 + offset(s).x.abs().max(offset(s).y.abs())
        })
        .fold(0.0, f64::max)
        + 1.0;
    // Everything around the box within the shadows' reach, minus the box itself.
    let outside = ring(&rect.inflate(reach, reach), shape);
    scene.push_clip_layer(Fill::EvenOdd, transform, &outside);
    // CSS lists the top shadow first.
    for shadow in shadows.iter().rev().filter(|s| !s.inset) {
        let color = to_vello(shadow.color.unwrap_or(current_color), 1.0);
        let spread = shadow.spread as f64;
        let r = rect.inflate(spread, spread) + offset(shadow);
        if !(r.width() > 0.0 && r.height() > 0.0) {
            // A negative spread larger than the box leaves no shadow.
            continue;
        }
        let radii = spread_radii(shape.radii(), spread);
        if shadow.blur > 0.0 {
            let std_dev = shadow.blur as f64 / 2.0;
            scene.draw_blurred_rounded_rect(transform, r, color, single_radius(radii), std_dev);
        } else {
            scene.fill(
                Fill::NonZero,
                transform,
                color,
                None,
                &RoundedRect::from_rect(r, radii),
            );
        }
    }
    scene.pop_layer();
}

/// Draws the inset shadows inside the padding box `padding`, bottom one first.
fn paint_inset_shadows(
    scene: &mut Scene,
    transform: Affine,
    padding: &RoundedRect,
    shadows: &[BoxShadow],
    current_color: Color,
) {
    let rect = padding.rect();
    scene.push_clip_layer(Fill::NonZero, transform, padding);
    for shadow in shadows.iter().rev().filter(|s| s.inset) {
        let color = to_vello(shadow.color.unwrap_or(current_color), 1.0);
        let spread = shadow.spread as f64;
        // The lit area: the padding box moved by the offset and shrunk by the spread.
        let hole = rect.inflate(-spread, -spread) + offset(shadow);
        if !(hole.width() > 0.0 && hole.height() > 0.0) {
            scene.fill(Fill::NonZero, transform, color, None, &rect);
            continue;
        }
        let radii = shrink(padding.radii(), spread);
        if shadow.blur > 0.0 {
            let std_dev = shadow.blur as f64 / 2.0;
            scene.draw_blurred_rounded_rect_in(
                &rect,
                transform,
                hole,
                color,
                single_radius(radii),
                std_dev,
                true,
            );
        } else {
            let path = ring(&rect, &RoundedRect::from_rect(hole, radii));
            scene.fill(Fill::EvenOdd, transform, color, None, &path);
        }
    }
    scene.pop_layer();
}

fn to_vello(c: Color, opacity: f32) -> VColor {
    let a = (c.a as f32 * opacity.clamp(0.0, 1.0)).round() as u8;
    VColor::from_rgba8(c.r, c.g, c.b, a)
}

/// A node's own `opacity`, clamped to [0, 1] (default 1).
fn own_opacity(node: &Node) -> f32 {
    node.props.style.opacity.unwrap_or(1.0).clamp(0.0, 1.0)
}

/// One step of the paint traversal.
enum Visit {
    Enter(NodeId),
    /// Closes the layer opened when the matching node was entered.
    PopLayer,
}

/// The geometry a node needs for drawing, either in window coordinates (layers opened
/// during composition) or in its own local coordinates (its cached fragment).
struct Boxes {
    rect: Rect,
    shape: RoundedRect,
    border: f64,
    padding_box: Rect,
    padding_radii: RoundedRectRadii,
    /// The rounded padding box, when the node clips and the border leaves room.
    clip: Option<RoundedRect>,
}

impl Boxes {
    fn new(rect: Rect, style: &Style) -> Self {
        let radii = fit_radii(rect, style.corner_radii());
        let border = style.border_width.filter(|w| *w > 0.0).unwrap_or(0.0) as f64;
        // The padding box (inside the border) with the inner radii, as in CSS.
        let padding_box = rect.inset(-border);
        let padding_radii = shrink(radii, border);
        let clip = (clips_content(style) && is_visible(padding_box))
            .then(|| RoundedRect::from_rect(padding_box, padding_radii));
        Boxes {
            rect,
            shape: RoundedRect::from_rect(rect, radii),
            border,
            padding_box,
            padding_radii,
            clip,
        }
    }
}

fn is_visible(rect: Rect) -> bool {
    rect.width() > 0.0 && rect.height() > 0.0
}

impl SceneTree {
    /// Appends draw commands for the whole tree to `scene`.
    ///
    /// `scale` is the window's DPI scale factor: layout is in logical px, the surface
    /// in physical px. A laid-out node with 0 < opacity < 1 paints its subtree into a
    /// Vello layer blended once with that opacity (group opacity, as in CSS); opacity 0
    /// skips the subtree. Inline spans are faded through their glyph color instead.
    ///
    /// Each node paints, bottom to top: its outer shadows (clipped to outside its border
    /// box), `backgroundColor`, `backgroundImage`, its inset shadows (clipped to its
    /// padding box), its border, then its children or glyphs. Every shape uses the
    /// node's corner radii fitted to its rect as CSS does. A node with `overflow: hidden`
    /// or `scroll` clips its children (or its glyphs) to its rounded padding box with a
    /// Vello clip layer, opened after its own decorations so it never cuts them.
    ///
    /// A node's own drawing (everything above except the layers that wrap its children)
    /// is a fragment encoded in coordinates local to its border box at scale 1, and
    /// appended at the node's position and the window's scale. Opacity groups and box
    /// clips are encoded directly in window coordinates.
    pub fn paint(&mut self, scene: &mut Scene, scale: f64) {
        let transform = Affine::scale(scale);
        // Opacity must not clip overflowing children, so groups of nodes that do not clip
        // cover the whole viewport.
        let viewport = self
            .last_viewport()
            .map(|v| Rect::new(0.0, 0.0, v.width as f64, v.height as f64));

        let mut stack = vec![Visit::Enter(ROOT_NODE_ID)];
        while let Some(visit) = stack.pop() {
            let id = match visit {
                Visit::Enter(id) => id,
                Visit::PopLayer => {
                    scene.pop_layer();
                    continue;
                }
            };
            let Some(node) = self.node(id) else {
                continue;
            };
            // Inline nodes have no rect: their glyphs are drawn with the paragraph root.
            let Some(r) = self.layout_rect(id) else {
                continue;
            };
            let opacity = own_opacity(node);
            if opacity <= 0.0 {
                continue;
            }
            let style = &node.props.style;
            let has_size = r.width > 0.0 && r.height > 0.0;
            // A scroll container clips like a hidden one; its children's rects are
            // already shifted by its scroll offset.
            let clips = clips_content(style);
            if clips && !has_size {
                // Everything inside would be clipped away.
                continue;
            }
            let origin = Vec2::new(r.x as f64, r.y as f64);
            let boxes = Boxes::new(
                Rect::new(
                    origin.x,
                    origin.y,
                    origin.x + r.width as f64,
                    origin.y + r.height as f64,
                ),
                style,
            );
            let content_visible = !clips || boxes.clip.is_some();
            let has_outer_shadow = has_size
                && style
                    .box_shadow
                    .as_deref()
                    .unwrap_or_default()
                    .iter()
                    .any(|s| !s.inset);
            // A paragraph root draws its inline subtree itself, inside its fragment.
            let is_paragraph = matches!(node.kind, NodeKind::Text | NodeKind::RawText);

            if opacity < 1.0 {
                // A clipping node shows nothing outside its border box, except its outer
                // shadows, so its group can be that tight; otherwise overflowing children
                // and shadows need the whole viewport.
                let pushed = if clips && !has_outer_shadow {
                    scene.push_layer(Fill::NonZero, Mix::Normal, opacity, transform, &boxes.shape);
                    true
                } else if let Some(viewport) = viewport {
                    scene.push_layer(Fill::NonZero, Mix::Normal, opacity, transform, &viewport);
                    true
                } else {
                    false
                };
                if pushed {
                    // Below the children on the stack, so it pops after the last descendant.
                    stack.push(Visit::PopLayer);
                }
            }
            // A paragraph's clip opens and closes inside its fragment.
            let box_clip = boxes.clip.filter(|_| !is_paragraph);
            if box_clip.is_some() {
                stack.push(Visit::PopLayer);
            }
            if !is_paragraph && content_visible {
                // Reversed onto the stack, so the lowest `zIndex` is painted first.
                let children = self.children_in_paint_order(id);
                stack.extend(children.iter().rev().map(|c| Visit::Enter(*c)));
            }

            if has_size {
                self.refresh_fragment(id, r);
                if let Some(fragment) = self.paint_cache.get(&id).and_then(|c| c.fragment.as_ref())
                {
                    scene.append(fragment, Some(transform * Affine::translate(origin)));
                }
            }
            // After the node's own background and border, which the clip must not cut.
            if let Some(clip) = &box_clip {
                scene.push_clip_layer(Fill::NonZero, transform, clip);
            }
        }
    }

    /// Re-encodes the cached drawing of `id` (laid out at `r`) if it is marked dirty,
    /// has none yet, or its size or paragraph content box moved within it. A move of
    /// the whole node keeps its drawing: composition places it.
    fn refresh_fragment(&mut self, id: NodeId, r: LayoutRect) {
        let size = (r.width, r.height);
        let content = self.content_rect(id).map(|c| LayoutRect {
            x: c.x - r.x,
            y: c.y - r.y,
            ..c
        });
        let fresh = self
            .paint_cache
            .get(&id)
            .is_some_and(|c| c.size == size && c.content == content);
        if fresh && !self.paint_dirty.contains(&id) {
            return;
        }
        let fragment = self.encode_fragment(id);
        self.paint_encodes += 1;
        self.paint_dirty.remove(&id);
        self.paint_cache.insert(
            id,
            CachedPaint {
                size,
                content,
                fragment,
            },
        );
    }

    /// Encodes what node `id` draws itself, relative to its border box's top-left
    /// corner, at scale 1: shadows, backgrounds and border, and for a paragraph root its
    /// clip and glyphs. `None` when that is nothing, or the node has no size.
    pub(crate) fn encode_fragment(&self, id: NodeId) -> Option<Scene> {
        let node = self.node(id)?;
        let r = self.layout_rect(id)?;
        if !(r.width > 0.0 && r.height > 0.0) {
            return None;
        }
        let style = &node.props.style;
        let boxes = Boxes::new(Rect::new(0.0, 0.0, r.width as f64, r.height as f64), style);
        let mut scene = Scene::new();
        let t = Affine::IDENTITY;
        let shadows = style.box_shadow.as_deref().unwrap_or_default();
        let current_color = || self.resolved_color(id);
        if shadows.iter().any(|s| !s.inset) {
            paint_outer_shadows(&mut scene, t, &boxes.shape, shadows, current_color());
        }
        if let Some(bg) = style.background_color {
            scene.fill(Fill::NonZero, t, to_vello(bg, 1.0), None, &boxes.shape);
        }
        if let Some(image) = &style.background_image {
            let GradientBrush {
                brush,
                transform: bt,
            } = gradient_brush(image, boxes.rect);
            scene.fill(Fill::NonZero, t, &brush, bt, &boxes.shape);
        }
        if is_visible(boxes.padding_box) && shadows.iter().any(|s| s.inset) {
            let padding = RoundedRect::from_rect(boxes.padding_box, boxes.padding_radii);
            paint_inset_shadows(&mut scene, t, &padding, shadows, current_color());
        }
        if let Some(paint) = &style.border_color
            && boxes.border > 0.0
        {
            // Stroke is centered on the path: inset by half the width so the border stays
            // inside the border box like CSS.
            let half = boxes.border / 2.0;
            let path =
                RoundedRect::from_rect(boxes.rect.inset(-half), shrink(boxes.shape.radii(), half));
            let stroke = Stroke::new(boxes.border);
            match paint {
                Paint::Color(c) => {
                    scene.stroke(&stroke, t, to_vello(*c, 1.0), None, &path);
                }
                Paint::Gradient(g) => {
                    // Laid out in the border box, like `backgroundImage`.
                    let GradientBrush {
                        brush,
                        transform: bt,
                    } = gradient_brush(g, boxes.rect);
                    scene.stroke(&stroke, t, &brush, bt, &path);
                }
            }
        }
        if matches!(node.kind, NodeKind::Text | NodeKind::RawText)
            && (!clips_content(style) || boxes.clip.is_some())
        {
            if let Some(clip) = &boxes.clip {
                scene.push_clip_layer(Fill::NonZero, t, clip);
            }
            self.paint_paragraph(&mut scene, id, (r.x, r.y));
            if boxes.clip.is_some() {
                scene.pop_layer();
            }
        }
        // Glyph runs are resources until render time, so they add no path tags.
        let encoding = scene.encoding();
        let empty = encoding.is_empty() && encoding.resources.glyph_runs.is_empty();
        (!empty).then_some(scene)
    }

    /// Product of the opacity of `span` and of each inline ancestor up to, but not
    /// including, the paragraph `root` (whose fade comes from layers).
    pub(crate) fn inline_opacity(&self, span: NodeId, root: NodeId) -> f32 {
        let mut opacity = 1.0;
        let mut current = Some(span);
        while let Some(id) = current.filter(|id| *id != root) {
            let Some(node) = self.node(id) else {
                break;
            };
            opacity *= own_opacity(node);
            current = node.parent;
        }
        opacity
    }

    /// Draws the glyphs of the paragraph rooted at `root` inside its content box, in
    /// coordinates relative to the root's border box, whose window position is `origin`.
    fn paint_paragraph(&self, scene: &mut Scene, root: NodeId, origin: (f32, f32)) {
        let (Some(paragraph), Some(content)) = (self.paragraph(root), self.content_rect(root))
        else {
            return;
        };
        let transform =
            Affine::translate(((content.x - origin.0) as f64, (content.y - origin.1) as f64));
        let selection = self
            .selection
            .filter(|s| s.root == root)
            .map(|s| s.selection.refresh(&paragraph.layout));
        if let Some(selection) = selection.filter(|s| !s.is_collapsed()) {
            let color = to_vello(
                self.inherited(root, |s| s.selection_color)
                    .unwrap_or(DEFAULT_SELECTION_COLOR),
                1.0,
            );
            selection.geometry_with(&paragraph.layout, |rect, _line| {
                let rect = Rect::new(rect.x0, rect.y0, rect.x1, rect.y1);
                scene.fill(Fill::NonZero, transform, color, None, &rect);
            });
        }
        // Variable-font axis positions; usually empty, reused across runs.
        let mut coords: Vec<i16> = Vec::new();
        for line in paragraph.layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
                    continue;
                };
                let run = glyph_run.run();
                let span_node = paragraph
                    .span_nodes
                    .get(glyph_run.style().brush as usize)
                    .copied()
                    .unwrap_or(root);
                let opacity = self.inline_opacity(span_node, root);
                // Color glyphs ignore the brush, so brush alpha cannot fade them: draw
                // the run opaque into a layer blended at the span's opacity instead.
                let faded_layer = opacity < 1.0 && is_color_font(run.font());
                let color = to_vello(
                    self.resolved_color(span_node),
                    if faded_layer { 1.0 } else { opacity },
                );
                if faded_layer {
                    // Generous bounds: emoji often overflow the line box.
                    let size = run.font_size() as f64;
                    let x = glyph_run.offset() as f64;
                    let baseline = glyph_run.baseline() as f64;
                    let bounds = Rect::new(
                        x - size,
                        baseline - 2.0 * size,
                        x + glyph_run.advance() as f64 + size,
                        baseline + size,
                    );
                    scene.push_layer(Fill::NonZero, Mix::Normal, opacity, transform, &bounds);
                }
                coords.clear();
                coords.extend(run.normalized_coords().iter().map(|c| c.to_bits()));
                let synthesis = run.synthesis();
                let glyph_transform = synthesis
                    .skew()
                    .map(|deg| Affine::skew((-deg as f64).to_radians().tan(), 0.0));
                let mut draw = scene
                    .draw_glyphs(run.font())
                    .font_size(run.font_size())
                    .transform(transform)
                    .glyph_transform(glyph_transform)
                    .normalized_coords(&coords)
                    .brush(color);
                if synthesis.embolden() {
                    let amount = run.font_size() as f64 * SYNTHETIC_BOLD_EM;
                    draw = draw.font_embolden(FontEmbolden::new(Diagonal2::new(amount, amount)));
                }
                draw.draw(
                    Fill::NonZero,
                    glyph_run.positioned_glyphs().map(|g| Glyph {
                        id: g.id,
                        x: g.x,
                        y: g.y,
                    }),
                );
                if faded_layer {
                    scene.pop_layer();
                }
            }
        }
        // Read-only text has no caret unless a `caretColor` asks for one.
        if let Some(selection) = selection.filter(Selection::is_collapsed)
            && let Some(caret) = self.inherited(root, |s| s.caret_color)
        {
            let rect = selection.focus().geometry(&paragraph.layout, CARET_WIDTH);
            let rect = Rect::new(rect.x0, rect.y0, rect.x1, rect.y1);
            scene.fill(Fill::NonZero, transform, to_vello(caret, 1.0), None, &rect);
        }
    }
}

/// Whether Vello draws this font's glyphs in their own colors (COLR/CPAL or embedded
/// bitmaps): the same check as `vello::Scene::draw_glyphs`. Unreadable fonts count as
/// outline fonts.
fn is_color_font(font: &vello::peniko::FontData) -> bool {
    use skrifa::MetadataProvider;
    use skrifa::raw::TableProvider;
    let Ok(font) = skrifa::FontRef::from_index(font.data.data(), font.index) else {
        return false;
    };
    font.colr().is_ok() && font.cpal().is_ok() || !font.bitmap_strikes().is_empty()
}
