//! Encodes the laid-out scene tree into a Vello scene (CPU-side only).

use core_protocol::{Color, NodeId, NodeKind};
use parley::PositionedLayoutItem;
use vello::kurbo::{Affine, Diagonal2, Rect, RoundedRect, Stroke};
use vello::peniko::{Color as VColor, Fill};
use vello::{FontEmbolden, Glyph, Scene};

use crate::SceneTree;

/// Outline expansion for synthetic bold, as a fraction of the font size.
const SYNTHETIC_BOLD_EM: f64 = 0.02;

fn to_vello(c: Color, opacity: f32) -> VColor {
    let a = (c.a as f32 * opacity.clamp(0.0, 1.0)).round() as u8;
    VColor::from_rgba8(c.r, c.g, c.b, a)
}

impl SceneTree {
    /// Appends draw commands for the whole tree to `scene`.
    ///
    /// `scale` is the window's DPI scale factor: layout is in logical px, the surface
    /// in physical px. Opacity is currently folded into each color's alpha (no
    /// compositing layers yet, see TASKS.md Phase 2).
    pub fn paint(&self, scene: &mut Scene, scale: f64) {
        let transform = Affine::scale(scale);
        let mut opacity_stack: Vec<(usize, f32)> = Vec::new();

        self.walk(|node, depth| {
            while opacity_stack.last().is_some_and(|(d, _)| *d >= depth) {
                opacity_stack.pop();
            }
            let inherited = opacity_stack.last().map_or(1.0, |(_, o)| *o);
            let opacity = inherited * node.props.style.opacity.unwrap_or(1.0);
            opacity_stack.push((depth, opacity));

            // Inline nodes have no rect: their glyphs were drawn with the paragraph root.
            let Some(r) = self.layout_rect(node.id) else {
                return;
            };
            if r.width <= 0.0 || r.height <= 0.0 {
                return;
            }
            let rect = Rect::new(
                r.x as f64,
                r.y as f64,
                (r.x + r.width) as f64,
                (r.y + r.height) as f64,
            );
            let style = &node.props.style;

            let radius = style.border_radius.unwrap_or(0.0) as f64;
            let shape = RoundedRect::from_rect(rect, radius);
            if let Some(bg) = style.background_color {
                scene.fill(
                    Fill::NonZero,
                    transform,
                    to_vello(bg, opacity),
                    None,
                    &shape,
                );
            }
            if let (Some(bw), Some(bc)) = (style.border_width, style.border_color)
                && bw > 0.0
            {
                // Stroke is centered on the path: inset by half the width so the border
                // stays inside the border box like CSS.
                let half = bw as f64 / 2.0;
                let inner = RoundedRect::from_rect(rect.inset(-half), (radius - half).max(0.0));
                scene.stroke(
                    &Stroke::new(bw as f64),
                    transform,
                    to_vello(bc, opacity),
                    None,
                    &inner,
                );
            }
            if matches!(node.kind, NodeKind::Text | NodeKind::RawText) {
                self.paint_paragraph(scene, scale, node.id);
            }
        });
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
                    self.effective_opacity(span_node),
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
