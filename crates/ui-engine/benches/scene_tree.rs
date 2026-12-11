//! Criterion benchmarks for the engine's CPU work: applying a commit, laying out and
//! painting generated trees of 1,000 and 10,000 nodes. See `bench/README.md`.
//!
//! The trees come from `ui_engine::bench_scenes`. Setup (building the batch, scanning
//! system fonts, the first layout) never runs inside a timed closure.

use std::hint::black_box;
use std::time::Duration;

use core_protocol::{Dimension, Props, UiCommand};
use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use ui_engine::Viewport;
use ui_engine::bench_scenes::{Shape, VIEWPORT, built, laid_out, new_tree, row_style};
use ui_engine::vello::Scene;

const SIZES: [usize; 2] = [1_000, 10_000];
/// Paint scale of the resize frame (a HiDPI screen).
const SCALE: f64 = 2.0;

/// Viewports whose width moves 1 px per call across 200 widths, like a window being
/// dragged. More widths than any per-paragraph memo holds, so every call re-breaks
/// lines, and never the same width twice in a row, so `compute_layout` never returns
/// early.
struct Resizer(u32);

impl Resizer {
    fn next(&mut self) -> Viewport {
        self.0 = (self.0 + 1) % 200;
        Viewport {
            width: VIEWPORT.width + self.0 as f32,
            height: VIEWPORT.height,
        }
    }
}

/// Runs `f` once per shape and size, with the size as the parameter.
fn for_each_case(
    c: &mut Criterion,
    group: &str,
    mut f: impl FnMut(
        &mut criterion::BenchmarkGroup<'_, criterion::measurement::WallTime>,
        Shape,
        usize,
        &[UiCommand],
    ),
) {
    let mut group = c.benchmark_group(group);
    for shape in Shape::ALL {
        for nodes in SIZES {
            let batch = shape.batch(nodes);
            f(&mut group, shape, nodes, &batch);
        }
    }
    group.finish();
}

fn id(shape: Shape, nodes: usize) -> BenchmarkId {
    BenchmarkId::new(shape.name(), nodes)
}

fn apply_batch(c: &mut Criterion) {
    for_each_case(c, "apply_batch", |group, shape, nodes, batch| {
        group.bench_function(id(shape, nodes), |b| {
            b.iter_batched(
                new_tree,
                |mut tree| {
                    black_box(tree.apply_batch(black_box(batch)));
                    tree
                },
                BatchSize::PerIteration,
            );
        });
    });
}

fn layout_cold(c: &mut Criterion) {
    for_each_case(c, "layout_cold", |group, shape, nodes, batch| {
        // Each sample builds a fresh tree (and scans system fonts) during setup.
        group.sample_size(if nodes > 1_000 { 10 } else { 30 });
        group.bench_function(id(shape, nodes), |b| {
            b.iter_batched(
                || built(batch, nodes),
                |mut tree| {
                    black_box(tree.compute_layout(VIEWPORT).expect("layout"));
                    tree
                },
                BatchSize::PerIteration,
            );
        });
    });
}

fn layout_resize(c: &mut Criterion) {
    for_each_case(c, "layout_resize", |group, shape, nodes, batch| {
        let mut tree = laid_out(shape, batch, nodes);
        let mut resizer = Resizer(0);
        assert!(
            tree.compute_layout(resizer.next()).expect("layout"),
            "a new viewport must re-lay out the tree"
        );
        group.bench_function(id(shape, nodes), |b| {
            b.iter(|| black_box(tree.compute_layout(resizer.next()).expect("layout")));
        });
    });
}

fn layout_update(c: &mut Criterion) {
    for_each_case(c, "layout_update", |group, shape, nodes, batch| {
        let mut tree = laid_out(shape, batch, nodes);
        let row = shape.middle_row(nodes);
        let widths = [Dimension::Points(600.0), Dimension::Auto];
        let updates = widths.map(|width| {
            [UiCommand::UpdateProps {
                id: row,
                props: Props {
                    style: row_style(width),
                    ..Default::default()
                },
            }]
        });
        let mut turn = 0;
        group.bench_function(id(shape, nodes), |b| {
            b.iter(|| {
                turn ^= 1;
                let errors = tree.apply_batch(black_box(&updates[turn]));
                debug_assert!(errors.is_empty(), "{errors:?}");
                black_box(tree.compute_layout(VIEWPORT).expect("layout"))
            });
        });
    });
}

fn resize_frame(c: &mut Criterion) {
    for_each_case(c, "resize_frame", |group, shape, nodes, batch| {
        let mut tree = laid_out(shape, batch, nodes);
        let mut resizer = Resizer(0);
        let mut scene = Scene::new();
        tree.paint(&mut scene, SCALE);
        group.bench_function(id(shape, nodes), |b| {
            b.iter(|| {
                tree.compute_layout(resizer.next()).expect("layout");
                scene.reset();
                tree.paint(&mut scene, SCALE);
                black_box(&scene);
            });
        });
    });
}

criterion_group! {
    name = benches;
    config = Criterion::default().measurement_time(Duration::from_secs(5));
    targets = apply_batch, layout_cold, layout_resize, layout_update, resize_frame
}
criterion_main!(benches);
