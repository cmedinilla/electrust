//! Criterion benchmarks for the engine's CPU work: applying a commit, laying out and
//! painting generated trees of 1,000 and 10,000 nodes. See `bench/README.md`.
//!
//! Text uses the Inter fixture registered under its own family and only ASCII labels, so
//! shaping does not depend on the fonts installed on the machine. Setup (building the
//! batch, scanning system fonts, the first layout) never runs inside a timed closure.

use std::hint::black_box;
use std::time::Duration;

use core_protocol::{
    Color, Dimension, Edges, FlexDirection, FontFace, NodeId, NodeKind, Props, ROOT_NODE_ID, Style,
    UiCommand,
};
use criterion::{BatchSize, BenchmarkId, Criterion, criterion_group, criterion_main};
use ui_engine::vello::Scene;
use ui_engine::{FontData, SceneTree, Viewport};

const SIZES: [usize; 2] = [1_000, 10_000];
const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
};
/// Paint scale of the resize frame (a HiDPI screen).
const SCALE: f64 = 2.0;
const INTER: &[u8] = include_bytes!("../testdata/fonts/InterSubset-Regular.ttf");

#[derive(Clone, Copy)]
enum Shape {
    /// Rows of 1 row box + 9 cells that share the row's width: no text, so it measures
    /// Taffy and the tree alone and never touches fonts. 10 nodes per row.
    Boxes,
    /// Rows like a real list: row box, icon box, `text` + `rawText` label and a trailing
    /// box. Labels are distinct ASCII sentences in a box 25% of the row wide, so they
    /// wrap and their line breaks depend on the viewport width. 5 nodes per row.
    List,
}

impl Shape {
    const ALL: [Shape; 2] = [Shape::Boxes, Shape::List];

    fn name(self) -> &'static str {
        match self {
            Shape::Boxes => "boxes",
            Shape::List => "list",
        }
    }

    fn nodes_per_row(self) -> usize {
        match self {
            Shape::Boxes => 10,
            Shape::List => 5,
        }
    }

    /// One batch that creates exactly `nodes` nodes (ids from 1, `rawText` included) and
    /// attaches them under the root.
    fn batch(self, nodes: usize) -> Vec<UiCommand> {
        let per_row = self.nodes_per_row();
        assert_eq!(nodes % per_row, 0, "{nodes} is not a whole number of rows");
        let mut batch = Vec::with_capacity(nodes * 2 + nodes / per_row);
        let mut next: NodeId = 1;
        let mut alloc = || {
            let id = next;
            next += 1;
            id
        };
        for row_index in 0..nodes / per_row {
            let row = alloc();
            batch.push(create(row, NodeKind::Box, row_style(Dimension::Auto)));
            let children: Vec<NodeId> = match self {
                Shape::Boxes => (0..per_row - 1)
                    .map(|_| {
                        let cell = alloc();
                        batch.push(create(cell, NodeKind::Box, cell_style()));
                        cell
                    })
                    .collect(),
                Shape::List => {
                    let (icon, label, run, trailing) = (alloc(), alloc(), alloc(), alloc());
                    batch.push(create(icon, NodeKind::Box, square(16.0)));
                    batch.push(create(label, NodeKind::Text, label_style()));
                    batch.push(create(run, NodeKind::RawText, Style::default()));
                    batch.push(UiCommand::SetText {
                        id: run,
                        text: format!(
                            "Row {row_index}: the quick brown fox jumps over the lazy dog"
                        ),
                    });
                    batch.push(append(label, run));
                    batch.push(create(trailing, NodeKind::Box, square(24.0)));
                    vec![icon, label, trailing]
                }
            };
            for child in children {
                batch.push(append(row, child));
            }
            batch.push(append(ROOT_NODE_ID, row));
        }
        batch
    }

    /// The id of a row in the middle of the tree.
    fn middle_row(self, nodes: usize) -> NodeId {
        let per_row = self.nodes_per_row();
        (nodes / per_row / 2 * per_row + 1) as NodeId
    }
}

fn create(id: NodeId, kind: NodeKind, style: Style) -> UiCommand {
    UiCommand::CreateNode {
        id,
        kind,
        props: Props {
            style,
            ..Default::default()
        },
    }
}

fn append(parent: NodeId, child: NodeId) -> UiCommand {
    UiCommand::AppendChild { parent, child }
}

fn rgb(r: u8, g: u8, b: u8) -> Option<Color> {
    Some(Color { r, g, b, a: 255 })
}

fn row_style(width: Dimension) -> Style {
    Style {
        width: Some(width),
        flex_direction: Some(FlexDirection::Row),
        // The root is only as tall as the viewport: rows keep their height and overflow.
        flex_shrink: Some(0.0),
        gap: Some(8.0),
        padding: Some(Edges {
            top: 4.0,
            right: 8.0,
            bottom: 4.0,
            left: 8.0,
        }),
        background_color: rgb(0xf4, 0xf4, 0xf5),
        ..Default::default()
    }
}

fn cell_style() -> Style {
    Style {
        flex_grow: Some(1.0),
        height: Some(Dimension::Points(16.0)),
        background_color: rgb(0x60, 0xa5, 0xfa),
        ..Default::default()
    }
}

fn square(size: f32) -> Style {
    Style {
        width: Some(Dimension::Points(size)),
        height: Some(Dimension::Points(size)),
        background_color: rgb(0xa1, 0xa1, 0xaa),
        ..Default::default()
    }
}

fn label_style() -> Style {
    Style {
        width: Some(Dimension::Percent(0.25)),
        font_family: Some("Inter".to_owned()),
        font_size: Some(14.0),
        ..Default::default()
    }
}

/// A tree with Inter registered. Registering creates the font collection (a system font
/// scan), which is why every caller runs this outside the timed closure.
fn new_tree() -> SceneTree {
    let mut tree = SceneTree::new();
    let face = FontFace {
        family: "Inter".to_owned(),
        src: "fonts/InterSubset-Regular.ttf".to_owned(),
        weight: None,
        style: None,
    };
    tree.register_font(&FontData::new(INTER.to_vec()), &face)
        .expect("the Inter fixture is a valid font");
    tree
}

/// A tree with `batch` applied, checked once so a fixture bug fails loudly instead of
/// benchmarking error paths.
fn built(batch: &[UiCommand], nodes: usize) -> SceneTree {
    let mut tree = new_tree();
    let errors = tree.apply_batch(batch);
    assert!(errors.is_empty(), "fixture batch failed: {errors:?}");
    assert_eq!(tree.len(), nodes + 1, "the root plus every generated node");
    tree
}

/// A built tree after its first layout.
fn laid_out(shape: Shape, batch: &[UiCommand], nodes: usize) -> SceneTree {
    let mut tree = built(batch, nodes);
    tree.compute_layout(VIEWPORT).expect("layout");
    if let Shape::List = shape {
        check_labels_are_shaped(&tree);
    }
    tree
}

/// The labels of rows 1 and 2 have the same length: if Inter shaped them they wrap to
/// the same, multi-line height. A failed font registration would show up here.
fn check_labels_are_shaped(tree: &SceneTree) {
    let per_row = Shape::List.nodes_per_row() as NodeId;
    // Row ids are 1, 6, 11, ...; the label is the row's third node.
    let label = |row: NodeId| tree.layout_rect(1 + row * per_row + 2).expect("label rect");
    let (first, second) = (label(1), label(2));
    assert!(first.height > 20.0, "label should wrap: {first:?}");
    assert_eq!(first.height, second.height);
}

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
