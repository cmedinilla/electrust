//! Encodes the laid-out scene tree into a Vello scene (CPU-side only).

use core_protocol::{Color, NodeKind};
use vello::Scene;
use vello::kurbo::{Affine, Rect, RoundedRect, Stroke};
use vello::peniko::{Color as VColor, Fill};

use crate::SceneTree;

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

            match node.kind {
                NodeKind::Box | NodeKind::Text => {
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
                        // Stroke is centered on the path: inset by half the width so
                        // the border stays inside the border box like CSS.
                        let half = bw as f64 / 2.0;
                        let inner =
                            RoundedRect::from_rect(rect.inset(-half), (radius - half).max(0.0));
                        scene.stroke(
                            &Stroke::new(bw as f64),
                            transform,
                            to_vello(bc, opacity),
                            None,
                            &inner,
                        );
                    }
                }
                NodeKind::RawText => {
                    // Phase 3 placeholder: draw the measured text run as a soft bar so
                    // layout and updates are visible before real glyph rendering lands.
                    let color = self
                        .node(node.parent.unwrap_or_default())
                        .and_then(|p| p.props.style.color)
                        .unwrap_or(Color::BLACK);
                    let bar = RoundedRect::from_rect(rect.inset(-2.0), 3.0);
                    scene.fill(
                        Fill::NonZero,
                        transform,
                        to_vello(color, opacity * 0.35),
                        None,
                        &bar,
                    );
                }
            }
        });
    }
}
