//! Generated trees of boxes and list rows, shared by the Criterion benchmarks and the
//! GPU stress test in `app-shell` (feature `bench-scenes`). See `bench/README.md`.
//!
//! Text uses the Inter fixture registered under its own family and only ASCII labels, so
//! shaping does not depend on the fonts installed on the machine.

use core_protocol::{
    Color, Dimension, Edges, FlexDirection, FontFace, NodeId, NodeKind, Overflow, Props,
    ROOT_NODE_ID, Style, UiCommand,
};

use crate::{FontData, SceneTree, Viewport};

/// The window size every scene is laid out at.
pub const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
};
const INTER: &[u8] = include_bytes!("../testdata/fonts/InterSubset-Regular.ttf");

#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Rows of 1 row box + 9 cells that share the row's width: no text, so it measures
    /// Taffy and the tree alone and never touches fonts. 10 nodes per row.
    Boxes,
    /// Rows like a real list: row box, icon box, `text` + `rawText` label and a trailing
    /// box. Labels are distinct ASCII sentences in a box 25% of the row wide, so they
    /// wrap and their line breaks depend on the viewport width. 5 nodes per row.
    List,
}

impl Shape {
    pub const ALL: [Shape; 2] = [Shape::Boxes, Shape::List];

    pub fn name(self) -> &'static str {
        match self {
            Shape::Boxes => "boxes",
            Shape::List => "list",
        }
    }

    pub fn nodes_per_row(self) -> usize {
        match self {
            Shape::Boxes => 10,
            Shape::List => 5,
        }
    }

    /// One batch that creates exactly `nodes` nodes (ids from 1, `rawText` included) and
    /// attaches them under the root.
    pub fn batch(self, nodes: usize) -> Vec<UiCommand> {
        self.batch_under(ROOT_NODE_ID, nodes)
    }

    /// Like [`Shape::batch`], with the rows inside a scroll container that fills the
    /// window: node `nodes + 1`, created first, as [`Shape::scroll_container`] says.
    pub fn scrolling_batch(self, nodes: usize) -> Vec<UiCommand> {
        let container = self.scroll_container(nodes);
        let style = Style {
            width: Some(Dimension::Percent(1.0)),
            height: Some(Dimension::Percent(1.0)),
            flex_direction: Some(FlexDirection::Column),
            overflow: Some(Overflow::Scroll),
            ..Default::default()
        };
        let mut batch = vec![
            create(container, NodeKind::Box, style),
            append(ROOT_NODE_ID, container),
        ];
        batch.extend(self.batch_under(container, nodes));
        batch
    }

    /// The scroll container of [`Shape::scrolling_batch`].
    pub fn scroll_container(self, nodes: usize) -> NodeId {
        nodes as NodeId + 1
    }

    fn batch_under(self, parent: NodeId, nodes: usize) -> Vec<UiCommand> {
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
            batch.push(append(parent, row));
        }
        batch
    }

    /// The id of a row in the middle of the tree.
    pub fn middle_row(self, nodes: usize) -> NodeId {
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

pub fn row_style(width: Dimension) -> Style {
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
pub fn new_tree() -> SceneTree {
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
pub fn built(batch: &[UiCommand], nodes: usize) -> SceneTree {
    let mut tree = new_tree();
    let errors = tree.apply_batch(batch);
    assert!(errors.is_empty(), "fixture batch failed: {errors:?}");
    assert_eq!(tree.len(), nodes + 1, "the root plus every generated node");
    tree
}

/// A built tree after its first layout.
pub fn laid_out(shape: Shape, batch: &[UiCommand], nodes: usize) -> SceneTree {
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

/// A tree built from [`Shape::scrolling_batch`], laid out and scrolled so that its middle
/// row is at the top of the window: most rows are off-screen above and below.
pub fn scrolled_to_middle(shape: Shape, nodes: usize) -> SceneTree {
    let mut tree = new_tree();
    let errors = tree.apply_batch(&shape.scrolling_batch(nodes));
    assert!(errors.is_empty(), "fixture batch failed: {errors:?}");
    tree.compute_layout(VIEWPORT).expect("layout");
    let container = shape.scroll_container(nodes);
    let middle = tree
        .layout_rect(shape.middle_row(nodes))
        .expect("middle row rect");
    let errors = tree.apply_batch(&[UiCommand::ScrollTo {
        id: container,
        x: None,
        y: Some(middle.y),
    }]);
    assert!(errors.is_empty(), "scrollTo failed: {errors:?}");
    tree.compute_layout(VIEWPORT).expect("layout");
    let (_, y) = tree.scroll_offset(container).expect("scroll offset");
    assert!(y > 0.0, "the container should have scrolled");
    tree
}
