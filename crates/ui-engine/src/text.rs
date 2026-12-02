//! Text measurement stand-in.
//!
//! Phase 3 replaces this with `parley` shaping. Until then we approximate glyph
//! advances so that Taffy produces plausible boxes for `<text>` nodes and the layout
//! pipeline is exercised end-to-end.

pub(crate) const DEFAULT_FONT_SIZE: f32 = 16.0;
const AVG_ADVANCE_EM: f32 = 0.55;
const LINE_HEIGHT_EM: f32 = 1.25;

/// Data attached to a Taffy leaf so the measure function can size it.
#[derive(Debug, Clone, Default)]
pub(crate) struct TextContext {
    pub text: String,
    pub font_size: f32,
}

/// Measures `ctx` constrained to `max_width` (if any). Returns `(width, height)`.
pub(crate) fn measure(ctx: &TextContext, max_width: Option<f32>) -> (f32, f32) {
    let advance = ctx.font_size * AVG_ADVANCE_EM;
    let line_height = ctx.font_size * LINE_HEIGHT_EM;
    let chars = ctx.text.chars().count() as f32;
    let natural = chars * advance;
    match max_width {
        Some(max) if natural > max && max > advance => {
            let per_line = (max / advance).floor().max(1.0);
            let lines = (chars / per_line).ceil();
            (per_line * advance, lines * line_height)
        }
        _ => (natural, line_height),
    }
}
