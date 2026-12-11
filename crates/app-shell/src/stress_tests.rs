//! GPU stress test for the bump buffer budget (`gpu_budget`): renders heavy scenes with
//! Vello's default buffer sizes and with the reduced ones and compares the pixels.
//! Needs a GPU, which CI runners lack, so it is ignored by default:
//!
//! ```bash
//! cargo test -p app-shell --release -- --ignored stress --nocapture
//! STRESS_SHIFTS=2,3,4 cargo test -p app-shell --release -- --ignored stress --nocapture
//! ```
//!
//! Scenes marked `required` are the ones the `rendering` spec says must fit (Bounded
//! rasterization memory); the others only report, so the results can be recorded in
//! `bench/README.md`.

use std::path::Path;

use core_protocol::{Dimension, NodeKind, Props, ROOT_NODE_ID, Style, UiCommand};
use ui_engine::bench_scenes::{self, Shape, VIEWPORT};
use ui_engine::{SceneTree, Viewport};
use vello::Scene;
use vello::low_level::vello_encoding;

use crate::gpu_budget::{GPU_BUFFER_SHIFT, Work};
use crate::offscreen::Offscreen;

/// The spec's scale factor for the stress scenes (a HiDPI screen).
const SCALE: f64 = 2.0;

/// A 4K window in logical pixels at scale 2, for the scenes whose `ptcl` and `tiles`
/// use grows with the window's area.
const LARGE: Viewport = Viewport {
    width: 1920.0,
    height: 1080.0,
};

struct Case {
    name: &'static str,
    required: bool,
    viewport: Viewport,
    tree: SceneTree,
}

fn cases() -> Vec<Case> {
    let mut cases = vec![
        Case {
            name: "boxes 10k",
            required: true,
            viewport: VIEWPORT,
            tree: bench_scenes::laid_out(Shape::Boxes, &Shape::Boxes.batch(10_000), 10_000),
        },
        Case {
            name: "list 1k, scrolled to the middle",
            required: true,
            viewport: VIEWPORT,
            tree: bench_scenes::scrolled_to_middle(Shape::List, 1_000),
        },
        Case {
            name: "list 10k, scrolled to the middle",
            required: false,
            viewport: VIEWPORT,
            tree: bench_scenes::scrolled_to_middle(Shape::List, 10_000),
        },
        Case {
            name: "text page",
            required: false,
            viewport: VIEWPORT,
            tree: text_page(VIEWPORT, None, &ascii_text(8_000)),
        },
        Case {
            name: "text page, 4K window",
            required: false,
            viewport: LARGE,
            tree: text_page(LARGE, None, &ascii_text(24_000)),
        },
        Case {
            name: "boxes 10k, 4K window",
            required: false,
            viewport: LARGE,
            tree: laid_out_at(Shape::Boxes.batch(10_000), LARGE),
        },
    ];
    // The CJK fallback font depends on the machine; without one the glyphs are boxes.
    cases.push(Case {
        name: "CJK page (system fallback font)",
        required: false,
        viewport: VIEWPORT,
        tree: text_page(
            VIEWPORT,
            Some("sans-serif"),
            &"电子渲染运行时测试。".repeat(300),
        ),
    });
    cases
}

fn ascii_text(chars: usize) -> String {
    let sentence = "The quick brown fox jumps over the lazy dog, 0123456789 times. ";
    sentence.chars().cycle().take(chars).collect()
}

/// One paragraph that fills the window and overflows it, in Inter unless `family` says
/// otherwise.
fn text_page(viewport: Viewport, family: Option<&str>, text: &str) -> SceneTree {
    let style = Style {
        width: Some(Dimension::Percent(1.0)),
        font_family: Some(family.unwrap_or("Inter").to_owned()),
        font_size: Some(13.0),
        ..Default::default()
    };
    let batch = [
        UiCommand::CreateNode {
            id: 1,
            kind: NodeKind::Text,
            props: Props {
                style,
                ..Default::default()
            },
        },
        UiCommand::CreateNode {
            id: 2,
            kind: NodeKind::RawText,
            props: Props::default(),
        },
        UiCommand::SetText {
            id: 2,
            text: text.to_owned(),
        },
        UiCommand::AppendChild {
            parent: 1,
            child: 2,
        },
        UiCommand::AppendChild {
            parent: ROOT_NODE_ID,
            child: 1,
        },
    ];
    laid_out_at(batch.to_vec(), viewport)
}

fn laid_out_at(batch: Vec<UiCommand>, viewport: Viewport) -> SceneTree {
    let mut tree = bench_scenes::new_tree();
    let errors = tree.apply_batch(&batch);
    assert!(errors.is_empty(), "fixture batch failed: {errors:?}");
    tree.compute_layout(viewport).expect("layout");
    tree
}

/// Shifts to compare with Vello's defaults: `STRESS_SHIFTS=2,3,4`, else the shipped one.
fn shifts() -> Vec<u32> {
    match std::env::var("STRESS_SHIFTS") {
        Ok(list) => list
            .split(',')
            .map(|s| {
                s.trim()
                    .parse()
                    .expect("STRESS_SHIFTS is a list of integers")
            })
            .collect(),
        Err(_) => vec![GPU_BUFFER_SHIFT],
    }
}

fn render(offscreen: &mut Offscreen, scene: &Scene, shift: u32) -> Vec<u8> {
    vello_encoding::set_bump_buffer_shift(shift);
    offscreen.pixels(scene).expect("offscreen render")
}

/// How many RGBA pixels differ.
fn differing_pixels(a: &[u8], b: &[u8]) -> usize {
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    a.iter().zip(b).filter(|(x, y)| x != y).count()
}

#[test]
#[ignore = "needs a GPU: cargo test -p app-shell -- --ignored stress"]
fn stress() {
    let out = std::env::temp_dir().join("electrust-stress");
    let mut failures = Vec::new();
    eprintln!("building scenes...");
    for mut case in cases() {
        eprintln!("{}: painting", case.name);
        let mut scene = Scene::new();
        case.tree.paint(&mut scene, SCALE);
        let mut offscreen = Offscreen::new(Path::new(&out), case.viewport, SCALE)
            .expect("no GPU adapter for offscreen rendering");
        let estimate = Work::estimate(&scene, SCALE);
        eprintln!("{}: rendering with Vello's default buffers", case.name);
        let reference = render(&mut offscreen, &scene, 0);
        // GPU atomics can order some work differently between runs: measure the noise.
        let noise = differing_pixels(&reference, &render(&mut offscreen, &scene, 0));
        // An overflow does not drop a little content: the whole frame comes out wrong.
        // A reference with one color everywhere means even Vello's defaults overflowed.
        let blank = reference
            .as_chunks::<4>()
            .0
            .windows(2)
            .all(|w| w[0] == w[1]);
        println!(
            "{:<36} shift 0: {noise:>9} pixels differ between two runs{}",
            case.name,
            if blank { " | REFERENCE IS BLANK" } else { "" }
        );
        if case.required && blank {
            failures.push(format!("{}: blank even with Vello's defaults", case.name));
        }
        for shift in shifts() {
            let pixels = render(&mut offscreen, &scene, shift);
            let capacity = Work::capacity();
            let differ = differing_pixels(&reference, &pixels);
            let headroom = f64::from(capacity.lines.min(capacity.segments))
                / f64::from(estimate.lines.max(estimate.segments).max(1));
            println!(
                "{:<36} shift {shift}: {:>9} differing pixels | estimate {:>8} lines {:>8} \
                 segments | capacity {:>8} | headroom {headroom:.2}x{}",
                case.name,
                differ,
                estimate.lines,
                estimate.segments,
                capacity.lines,
                if estimate.fits(capacity) {
                    ""
                } else {
                    " (would warn)"
                },
            );
            if case.required && differ > noise.max(16) {
                failures.push(format!("{} at shift {shift}: {differ} pixels", case.name));
            }
        }
    }
    vello_encoding::set_bump_buffer_shift(GPU_BUFFER_SHIFT);
    assert!(failures.is_empty(), "required scenes changed: {failures:?}");
}
