//! Encodes the laid-out scene tree into a Vello scene (CPU-side only).

use core_protocol::{Color, NodeId, NodeKind, ROOT_NODE_ID};
use parley::PositionedLayoutItem;
use vello::kurbo::{Affine, Diagonal2, Rect, RoundedRect, Stroke};
use vello::peniko::{Color as VColor, Fill, Mix};
use vello::{FontEmbolden, Glyph, Scene};

use crate::layout::clips_content;
use crate::{Node, SceneTree};

/// Outline expansion for synthetic bold, as a fraction of the font size.
const SYNTHETIC_BOLD_EM: f64 = 0.02;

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

impl SceneTree {
    /// Appends draw commands for the whole tree to `scene`.
    ///
    /// `scale` is the window's DPI scale factor: layout is in logical px, the surface
    /// in physical px. A laid-out node with 0 < opacity < 1 paints its subtree into a
    /// Vello layer blended once with that opacity (group opacity, as in CSS); opacity 0
    /// skips the subtree. Inline spans are faded through their glyph color instead.
    /// A node with `overflow: hidden` or `scroll` draws its background and border, then
    /// clips its children (or its glyphs) to its rounded padding box with a Vello clip
    /// layer.
    pub fn paint(&self, scene: &mut Scene, scale: f64) {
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
            let rect = Rect::new(
                r.x as f64,
                r.y as f64,
                (r.x + r.width) as f64,
                (r.y + r.height) as f64,
            );
            let radius = style.border_radius.unwrap_or(0.0) as f64;
            let shape = RoundedRect::from_rect(rect, radius);
            let border = style.border_width.filter(|w| *w > 0.0).unwrap_or(0.0) as f64;
            // The padding box (inside the border) with the inner radius, as in CSS. `None`
            // when the border leaves no room, so the content is fully clipped.
            let clip = if clips {
                let inner = rect.inset(-border);
                (inner.width() > 0.0 && inner.height() > 0.0)
                    .then(|| RoundedRect::from_rect(inner, (radius - border).max(0.0)))
            } else {
                None
            };
            let content_visible = !clips || clip.is_some();

            if opacity < 1.0 {
                // A clipping node shows nothing outside its border box, so its group can
                // be that tight; otherwise overflowing children need the whole viewport.
                let pushed = if clips {
                    scene.push_layer(Fill::NonZero, Mix::Normal, opacity, transform, &shape);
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
            if clip.is_some() {
                stack.push(Visit::PopLayer);
            }
            // A paragraph root draws its inline subtree itself.
            let is_paragraph = matches!(node.kind, NodeKind::Text | NodeKind::RawText);
            if !is_paragraph && content_visible {
                // Reversed onto the stack, so the lowest `zIndex` is painted first.
                let children = self.children_in_paint_order(id);
                stack.extend(children.iter().rev().map(|c| Visit::Enter(*c)));
            }

            if has_size {
                if let Some(bg) = style.background_color {
                    scene.fill(Fill::NonZero, transform, to_vello(bg, 1.0), None, &shape);
                }
                if let Some(bc) = style.border_color
                    && border > 0.0
                {
                    // Stroke is centered on the path: inset by half the width so the
                    // border stays inside the border box like CSS.
                    let half = border / 2.0;
                    let inner = RoundedRect::from_rect(rect.inset(-half), (radius - half).max(0.0));
                    scene.stroke(
                        &Stroke::new(border),
                        transform,
                        to_vello(bc, 1.0),
                        None,
                        &inner,
                    );
                }
            }
            // After the node's own background and border, which the clip must not cut.
            if let Some(clip) = &clip {
                scene.push_clip_layer(Fill::NonZero, transform, clip);
            }
            if is_paragraph && has_size && content_visible {
                self.paint_paragraph(scene, scale, id);
            }
        }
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

    /// Draws the glyphs of the paragraph rooted at `root` inside its content box.
    fn paint_paragraph(&self, scene: &mut Scene, scale: f64, root: NodeId) {
        let (Some(paragraph), Some(content)) = (self.paragraph(root), self.content_rect(root))
        else {
            return;
        };
        let transform =
            Affine::scale(scale) * Affine::translate((content.x as f64, content.y as f64));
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
                let color = to_vello(
                    self.resolved_color(span_node),
                    self.inline_opacity(span_node, root),
                );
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
            }
        }
    }
}
