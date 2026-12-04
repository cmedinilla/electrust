//! Paint tests: inspect the encoded `vello::Scene` (no GPU needed).

use core_protocol::UiBatch;
use vello::Scene;
use vello::low_level::vello_encoding::DrawTag;

use crate::SceneTree;
use crate::layout::Viewport;
use crate::text::FontSource;

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
};

/// One decoded draw command, in encoding order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Draw {
    /// A solid color brush (fill, stroke or glyph run), with its alpha byte.
    Color {
        alpha: u8,
    },
    /// A layer was pushed with this group alpha.
    BeginLayer {
        alpha: f32,
    },
    EndLayer,
}

pub(crate) fn draws(scene: &Scene) -> Vec<Draw> {
    let encoding = scene.encoding();
    let mut data = encoding.draw_data.iter();
    let mut out = Vec::new();
    for tag in &encoding.draw_tags {
        // Number of `draw_data` words this tag consumes.
        let words = (tag.0 >> 2) & 0x7;
        let mut take = || *data.next().expect("draw data matches tags");
        match *tag {
            DrawTag::COLOR => {
                // Packed premultiplied RGBA, alpha in the most significant byte.
                out.push(Draw::Color {
                    alpha: (take() >> 24) as u8,
                });
            }
            DrawTag::BEGIN_CLIP => {
                let _blend = take();
                out.push(Draw::BeginLayer {
                    alpha: f32::from_bits(take()),
                });
            }
            DrawTag::END_CLIP => out.push(Draw::EndLayer),
            _ => {
                for _ in 0..words {
                    take();
                }
            }
        }
    }
    out
}

pub(crate) fn paint(tree: &SceneTree) -> Vec<Draw> {
    let mut scene = Scene::new();
    tree.paint(&mut scene, 2.0);
    draws(&scene)
}

pub(crate) fn tree(json: &str) -> SceneTree {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    let batch: UiBatch = serde_json::from_str(json).unwrap();
    let errors = tree.apply_batch(&batch);
    assert!(errors.is_empty(), "{errors:?}");
    tree.compute_layout(VIEWPORT).unwrap();
    tree
}

/// Box #1 (`parent_style`) holding box #2 (`child_style`), both 100x100 with opaque
/// backgrounds (white and red).
fn parent_child(parent_style: &str, child_style: &str) -> SceneTree {
    tree(&format!(
        r##"[
        {{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"width":100,"height":100,"backgroundColor":"#ffffff"{parent_style}}}}}}},
        {{"op":"createNode","id":2,"kind":"box","props":{{"style":{{"width":100,"height":100,"backgroundColor":"#ff0000"{child_style}}}}}}},
        {{"op":"appendChild","parent":1,"child":2}},
        {{"op":"appendChild","parent":0,"child":1}}
    ]"##
    ))
}

fn layer_counts(draws: &[Draw]) -> (usize, usize) {
    let begins = draws
        .iter()
        .filter(|d| matches!(d, Draw::BeginLayer { .. }))
        .count();
    let ends = draws.iter().filter(|d| **d == Draw::EndLayer).count();
    (begins, ends)
}

#[test]
fn translucent_parent_wraps_its_subtree_in_one_layer() {
    let draws = paint(&parent_child(r#","opacity":0.5"#, ""));
    assert_eq!(
        draws,
        [
            Draw::BeginLayer { alpha: 0.5 },
            Draw::Color { alpha: 255 },
            Draw::Color { alpha: 255 },
            Draw::EndLayer,
        ]
    );
}

#[test]
fn nested_translucent_nodes_nest_layers() {
    let draws = paint(&parent_child(r#","opacity":0.5"#, r#","opacity":0.5"#));
    assert_eq!(
        draws,
        [
            Draw::BeginLayer { alpha: 0.5 },
            Draw::Color { alpha: 255 },
            Draw::BeginLayer { alpha: 0.5 },
            Draw::Color { alpha: 255 },
            Draw::EndLayer,
            Draw::EndLayer,
        ]
    );
}

#[test]
fn colors_keep_their_own_alpha_inside_a_layer() {
    let tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":10,"height":10,"opacity":0.5,"backgroundColor":"#ff000080","borderWidth":1,"borderColor":"#00ff00"}}},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    assert_eq!(
        paint(&tree),
        [
            Draw::BeginLayer { alpha: 0.5 },
            Draw::Color { alpha: 0x80 },
            Draw::Color { alpha: 255 },
            Draw::EndLayer,
        ]
    );
}

#[test]
fn opaque_tree_has_no_layers() {
    for style in ["", r#","opacity":1"#] {
        let tree = parent_child(style, style);
        let mut scene = Scene::new();
        tree.paint(&mut scene, 1.0);
        assert_eq!(scene.encoding().n_clips, 0, "style {style:?}");
        assert_eq!(draws(&scene).len(), 2);
    }
}

#[test]
fn zero_opacity_skips_the_subtree() {
    let tree = parent_child(r#","opacity":0"#, "");
    assert_eq!(paint(&tree), []);
    // Still laid out and hittable, as Suspense hiding relies on.
    assert!(tree.layout_rect(2).is_some());
    assert_eq!(tree.hit_path(50.0, 50.0).last(), Some(&2));
}

#[test]
fn out_of_range_opacity_is_clamped() {
    let draws = paint(&parent_child(r#","opacity":1.5"#, ""));
    assert_eq!(layer_counts(&draws), (0, 0));
    assert_eq!(draws.len(), 2);

    assert_eq!(paint(&parent_child(r#","opacity":-1"#, "")), []);
}

#[test]
fn layers_balance_when_the_tree_ends_in_translucent_nodes() {
    // #1 translucent and zero-size, with an overflowing translucent child #2 that holds
    // translucent #3; all of them are the last nodes in paint order.
    let tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":0,"height":0,"opacity":0.5}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":50,"height":50,"flexShrink":0,"opacity":0.5,"backgroundColor":"#ff0000"}}},
        {"op":"createNode","id":3,"kind":"box","props":{"style":{"width":10,"height":10,"opacity":0.25,"backgroundColor":"#0000ff"}}},
        {"op":"appendChild","parent":2,"child":3},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    let draws = paint(&tree);
    assert_eq!(layer_counts(&draws), (3, 3), "{draws:?}");
    assert_eq!(draws.last(), Some(&Draw::EndLayer));
    // The zero-size node draws nothing itself but still fades its overflowing child.
    assert_eq!(draws.first(), Some(&Draw::BeginLayer { alpha: 0.5 }));
    assert_eq!(
        draws
            .iter()
            .filter(|d| matches!(d, Draw::Color { .. }))
            .count(),
        2
    );
}
