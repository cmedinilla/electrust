//! Sizing of Vello's fixed GPU bump buffers, and the warning when a frame may not fit.
//!
//! Vello 0.12 reserves its bump buffers at a fixed size, whatever the scene, and a frame
//! that needs more than they hold renders with missing content and no error. The
//! vendored `vello_encoding` (see `vendor/README.md`) divides them by `2^shift`; this
//! module picks the shift and compares each frame's estimate with the result.

use std::sync::OnceLock;

use vello::Scene;
use vello::low_level::vello_encoding::{self, MAX_BUMP_BUFFER_SHIFT};

/// Default shift: 8x smaller than Vello's defaults, about 20.6 MiB instead of 165 MiB.
/// Chosen with the `stress` test; see `bench/README.md`.
pub const GPU_BUFFER_SHIFT: u32 = 3;

/// Overrides [`GPU_BUFFER_SHIFT`] without a rebuild, for diagnosing missing content.
pub const SHIFT_ENV: &str = "ELECTRUST_GPU_BUFFER_SHIFT";

/// The shift for an optional `ELECTRUST_GPU_BUFFER_SHIFT` value. An invalid value gives
/// the warning to log; the caller then uses the default.
pub fn parse_shift(value: Option<&str>) -> Result<u32, String> {
    let Some(value) = value else {
        return Ok(GPU_BUFFER_SHIFT);
    };
    match value.trim().parse::<u32>() {
        Ok(shift) if shift <= MAX_BUMP_BUFFER_SHIFT => Ok(shift),
        _ => Err(format!(
            "{SHIFT_ENV}={value:?} is not an integer from 0 to {MAX_BUMP_BUFFER_SHIFT}; \
             using {GPU_BUFFER_SHIFT}"
        )),
    }
}

/// Applies the shift (from the environment, else the default) once per process and
/// returns it. Call it before the first frame is rendered.
pub fn configure() -> u32 {
    static SHIFT: OnceLock<u32> = OnceLock::new();
    *SHIFT.get_or_init(|| {
        let value = std::env::var_os(SHIFT_ENV).map(|v| v.to_string_lossy().into_owned());
        let shift = parse_shift(value.as_deref()).unwrap_or_else(|warning| {
            tracing::warn!("{warning}");
            GPU_BUFFER_SHIFT
        });
        vello_encoding::set_bump_buffer_shift(shift);
        let capacity = Work::capacity();
        tracing::debug!(
            "GPU bump buffers: shift {shift}, {} lines and {} segments",
            capacity.lines,
            capacity.segments
        );
        shift
    })
}

/// Rasterization work, in the units of the two bump buffers Vello can estimate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Work {
    pub lines: u32,
    pub segments: u32,
}

/// Lines charged for one glyph drawn `px` physical pixels tall: about twice the average
/// of Inter's ASCII outlines flattened at Vello's tolerance (20 lines up to 16 px, 45 at
/// 256 px), so complex glyphs and mixed scripts fit. `glyph_budget_covers_real_outlines`
/// keeps it honest.
fn glyph_lines(px: f32) -> f32 {
    40.0 + 3.0 * (px - 16.0).max(0.0).sqrt()
}

/// Segments charged for one glyph: its lines, plus the 16 px tiles that a large glyph's
/// lines cross.
fn glyph_segments(px: f32) -> f32 {
    glyph_lines(px) + px.max(0.0) / 4.0
}

impl Work {
    /// The estimate for `scene`, painted at `scale` physical pixels per logical pixel.
    ///
    /// Vello's own estimate covers paths (boxes, borders, shadows, clips) and errs on
    /// the high side: it counts clipped and off-screen content too. It ignores text, so
    /// every glyph run adds a budget per glyph from its size in physical pixels. The
    /// window scale comes from the caller because `Scene::append` keeps it in the
    /// transform stream, not in the runs.
    pub fn estimate(scene: &Scene, scale: f64) -> Self {
        let paths = scene.bump_estimate(None);
        let (mut lines, mut segments) = (0.0_f64, 0.0_f64);
        for run in &scene.encoding().resources.glyph_runs {
            let [a, b, c, d] = run.transform.matrix;
            let px = run.font_size * (a * d - b * c).abs().sqrt() * scale as f32;
            let glyphs = run.glyphs.len() as f64;
            lines += glyphs * f64::from(glyph_lines(px));
            segments += glyphs * f64::from(glyph_segments(px));
        }
        // `as` saturates, so a huge or non-finite total still reads as over capacity.
        Self {
            lines: paths.lines.len().saturating_add(lines.ceil() as u32),
            segments: paths.segments.len().saturating_add(segments.ceil() as u32),
        }
    }

    /// What the bump buffers hold under the current shift.
    pub fn capacity() -> Self {
        let capacity = vello_encoding::bump_buffer_capacity();
        Self {
            lines: capacity.lines.len(),
            segments: capacity.segments.len(),
        }
    }

    pub fn fits(self, capacity: Work) -> bool {
        self.lines <= capacity.lines && self.segments <= capacity.segments
    }
}

/// Tracks whether one window's frames are over capacity, so the warning is logged once
/// each time they cross over instead of on every frame.
#[derive(Debug, Default)]
pub struct CapacityWatch {
    over: bool,
}

impl CapacityWatch {
    /// Records a frame's estimate and returns the warning to log if this frame crossed
    /// the capacity.
    pub fn observe(&mut self, estimate: Work, capacity: Work) -> Option<String> {
        let over = !estimate.fits(capacity);
        let crossed = over && !self.over;
        self.over = over;
        crossed.then(|| {
            format!(
                "frame may not fit the GPU bump buffers and can render with missing content: \
                 estimated {} lines and {} segments, capacity {} lines and {} segments; \
                 set {SHIFT_ENV} lower than {} for bigger buffers (0 is Vello's default)",
                estimate.lines,
                estimate.segments,
                capacity.lines,
                capacity.segments,
                vello_encoding::bump_buffer_shift(),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use skrifa::instance::{LocationRef, Size};
    use skrifa::outline::{DrawSettings, OutlinePen};
    use skrifa::{FontRef, MetadataProvider};
    use vello::Glyph;
    use vello::kurbo::{BezPath, PathEl, flatten};
    use vello::peniko::{Blob, Color, Fill, FontData};

    use super::*;

    const CAPACITY: Work = Work {
        lines: 1000,
        segments: 1000,
    };
    const UNDER: Work = Work {
        lines: 10,
        segments: 900,
    };
    const OVER: Work = Work {
        lines: 10,
        segments: 1001,
    };

    #[test]
    fn shift_from_the_environment() {
        assert_eq!(parse_shift(None), Ok(GPU_BUFFER_SHIFT));
        assert_eq!(parse_shift(Some("0")), Ok(0));
        assert_eq!(parse_shift(Some(" 2 ")), Ok(2));
        assert_eq!(
            parse_shift(Some(&MAX_BUMP_BUFFER_SHIFT.to_string())),
            Ok(MAX_BUMP_BUFFER_SHIFT)
        );
    }

    #[test]
    fn invalid_shift_falls_back_with_a_warning() {
        for value in [
            "",
            "x",
            "-1",
            "2.5",
            &(MAX_BUMP_BUFFER_SHIFT + 1).to_string(),
        ] {
            let warning = parse_shift(Some(value)).expect_err(value);
            assert!(warning.contains(SHIFT_ENV), "{warning}");
            assert!(
                warning.contains(&format!("using {GPU_BUFFER_SHIFT}")),
                "{warning}"
            );
        }
    }

    #[test]
    fn one_warning_per_crossing() {
        let mut watch = CapacityWatch::default();
        let warning = watch
            .observe(OVER, CAPACITY)
            .expect("first frame over capacity");
        assert!(warning.contains("1001 segments"), "{warning}");
        assert!(
            warning.contains("capacity 1000 lines and 1000 segments"),
            "{warning}"
        );
        for _ in 0..10 {
            assert_eq!(watch.observe(OVER, CAPACITY), None);
        }
    }

    #[test]
    fn warns_again_after_dropping_back() {
        let mut watch = CapacityWatch::default();
        assert!(watch.observe(OVER, CAPACITY).is_some());
        assert_eq!(watch.observe(UNDER, CAPACITY), None);
        assert!(watch.observe(OVER, CAPACITY).is_some());
    }

    #[test]
    fn no_warning_within_capacity() {
        let mut watch = CapacityWatch::default();
        for _ in 0..10 {
            assert_eq!(watch.observe(UNDER, CAPACITY), None);
        }
        assert_eq!(watch.observe(CAPACITY, CAPACITY), None, "exactly full fits");
    }

    /// Inter, the font `ui-engine` tests use, so the measurement is the same on every OS.
    const INTER: &[u8] = include_bytes!("../../ui-engine/testdata/fonts/InterSubset-Regular.ttf");

    /// Collects a glyph outline as a kurbo path (y flipped, as on screen).
    struct Outline(BezPath);

    impl OutlinePen for Outline {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.move_to(point(x, y));
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.line_to(point(x, y));
        }
        fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
            self.0.quad_to(point(cx, cy), point(x, y));
        }
        fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
            self.0
                .curve_to(point(cx0, cy0), point(cx1, cy1), point(x, y));
        }
        fn close(&mut self) {
            self.0.close_path();
        }
    }

    fn point(x: f32, y: f32) -> (f64, f64) {
        (f64::from(x), -f64::from(y))
    }

    /// The glyph budget must stay at least 1.5x the average number of lines Inter's
    /// printable ASCII glyphs flatten to at Vello's 0.25 px tolerance.
    #[test]
    fn glyph_budget_covers_real_outlines() {
        let font = FontRef::new(INTER).expect("Inter test font");
        let outlines = font.outline_glyphs();
        for px in [8.0_f32, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0, 128.0, 256.0] {
            let (mut total, mut count) = (0_usize, 0_usize);
            for ch in '!'..='~' {
                let id = font.charmap().map(ch).expect("ASCII glyph");
                let mut outline = Outline(BezPath::new());
                let settings = DrawSettings::unhinted(Size::new(px), LocationRef::default());
                outlines
                    .get(id)
                    .expect("outline")
                    .draw(settings, &mut outline)
                    .expect("draw");
                flatten(outline.0.iter(), 0.25, |el| {
                    if matches!(el, PathEl::LineTo(_) | PathEl::ClosePath) {
                        total += 1;
                    }
                });
                count += 1;
            }
            let average = total as f32 / count as f32;
            assert!(
                glyph_lines(px) >= 1.5 * average,
                "{px} px: budget {} lines < 1.5x the measured average {average}",
                glyph_lines(px)
            );
            assert!(glyph_segments(px) >= glyph_lines(px));
        }
    }

    /// A scene of text alone, which Vello's own estimate does not count, can go over
    /// capacity, and the window scale makes its glyphs bigger.
    #[test]
    fn text_counts_toward_the_estimate() {
        let font = FontData::new(Blob::new(Arc::new(INTER.to_vec())), 0);
        let glyphs = |n: usize| {
            (0..n).map(|i| Glyph {
                id: 36 + (i % 26) as u32,
                x: (i % 100) as f32 * 8.0,
                y: (i / 100) as f32 * 16.0,
            })
        };
        let mut scene = Scene::new();
        scene
            .draw_glyphs(&font)
            .font_size(16.0)
            .brush(Color::BLACK)
            .draw(Fill::NonZero, glyphs(1000));
        let paths_only = scene.bump_estimate(None);
        let at_1x = Work::estimate(&scene, 1.0);
        assert!(
            at_1x.lines >= paths_only.lines.len() + 1000 * 40,
            "{at_1x:?}"
        );
        assert!(Work::estimate(&scene, 2.0).lines > at_1x.lines);

        // 10k glyphs need more than a capacity sized for 100k lines: the watch warns.
        let mut page = Scene::new();
        page.draw_glyphs(&font)
            .font_size(16.0)
            .brush(Color::BLACK)
            .draw(Fill::NonZero, glyphs(10_000));
        let capacity = Work {
            lines: 100_000,
            segments: 100_000,
        };
        let estimate = Work::estimate(&page, 1.0);
        assert!(page.bump_estimate(None).lines.len() < capacity.lines);
        assert!(
            CapacityWatch::default()
                .observe(estimate, capacity)
                .is_some()
        );
    }
}
