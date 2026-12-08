//! Paint tests: inspect the encoded `vello::Scene` (no GPU needed).

use core_protocol::UiBatch;
use vello::Scene;
use vello::kurbo::{Affine, Rect, RoundedRect, Stroke};
use vello::low_level::vello_encoding::{DrawBeginClip, DrawTag};
use vello::peniko::{Color as VColor, Fill, Mix};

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
    Color { alpha: u8 },
    /// An opacity layer was pushed with this group alpha.
    BeginLayer { alpha: f32 },
    /// A clip-only layer was pushed (`push_clip_layer`).
    BeginClip,
    /// Closes either kind of layer.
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
                let blend = take();
                let alpha = f32::from_bits(take());
                out.push(if blend == DrawBeginClip::CLIP_BLEND_MODE {
                    Draw::BeginClip
                } else {
                    Draw::BeginLayer { alpha }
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

/// True if both scenes encode the same paths, transforms, styles and draws, so tests can
/// check exact clip shapes against a scene encoded by hand.
pub(crate) fn same_encoding(actual: &Scene, expected: &Scene) -> bool {
    let (a, e) = (actual.encoding(), expected.encoding());
    a.path_tags == e.path_tags
        && a.path_data == e.path_data
        && a.transforms == e.transforms
        && a.styles == e.styles
        && a.draw_tags == e.draw_tags
        && a.draw_data == e.draw_data
}

pub(crate) fn paint(tree: &mut SceneTree) -> Vec<Draw> {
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
        .filter(|d| matches!(d, Draw::BeginLayer { .. } | Draw::BeginClip))
        .count();
    let ends = draws.iter().filter(|d| **d == Draw::EndLayer).count();
    (begins, ends)
}

#[test]
fn translucent_parent_wraps_its_subtree_in_one_layer() {
    let draws = paint(&mut parent_child(r#","opacity":0.5"#, ""));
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
    let draws = paint(&mut parent_child(r#","opacity":0.5"#, r#","opacity":0.5"#));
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
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":10,"height":10,"opacity":0.5,"backgroundColor":"#ff000080","borderWidth":1,"borderColor":"#00ff00"}}},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    assert_eq!(
        paint(&mut tree),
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
        let mut tree = parent_child(style, style);
        let mut scene = Scene::new();
        tree.paint(&mut scene, 1.0);
        assert_eq!(scene.encoding().n_clips, 0, "style {style:?}");
        assert_eq!(draws(&scene).len(), 2);
    }
}

#[test]
fn zero_opacity_skips_the_subtree() {
    let mut tree = parent_child(r#","opacity":0"#, "");
    assert_eq!(paint(&mut tree), []);
    // Still laid out and hittable, as Suspense hiding relies on.
    assert!(tree.layout_rect(2).is_some());
    assert_eq!(tree.hit_path(50.0, 50.0).last(), Some(&2));
}

#[test]
fn out_of_range_opacity_is_clamped() {
    let draws = paint(&mut parent_child(r#","opacity":1.5"#, ""));
    assert_eq!(layer_counts(&draws), (0, 0));
    assert_eq!(draws.len(), 2);

    assert_eq!(paint(&mut parent_child(r#","opacity":-1"#, "")), []);
}

#[test]
fn layers_balance_when_the_tree_ends_in_translucent_nodes() {
    // #1 translucent and zero-size, with an overflowing translucent child #2 that holds
    // translucent #3; all of them are the last nodes in paint order.
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":0,"height":0,"opacity":0.5}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":50,"height":50,"flexShrink":0,"opacity":0.5,"backgroundColor":"#ff0000"}}},
        {"op":"createNode","id":3,"kind":"box","props":{"style":{"width":10,"height":10,"opacity":0.25,"backgroundColor":"#0000ff"}}},
        {"op":"appendChild","parent":2,"child":3},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    let draws = paint(&mut tree);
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

/// A 100px-wide row (#1) holding a shrinkable item (#2, `item_style`) whose only child
/// (#3) is 300px wide.
fn overflowing_row(item_style: &str) -> SceneTree {
    tree(&format!(
        r#"[
        {{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"width":100,"height":50,"flexDirection":"row"}}}}}},
        {{"op":"createNode","id":2,"kind":"box","props":{{"style":{{"flexShrink":1{item_style}}}}}}},
        {{"op":"createNode","id":3,"kind":"box","props":{{"style":{{"width":300,"height":20}}}}}},
        {{"op":"appendChild","parent":2,"child":3}},
        {{"op":"appendChild","parent":1,"child":2}},
        {{"op":"appendChild","parent":0,"child":1}}
    ]"#
    ))
}

#[test]
fn hidden_overflow_lets_a_flex_item_shrink_below_its_content() {
    let hidden = overflowing_row(r#","overflow":"hidden""#);
    assert_eq!(hidden.layout_rect(2).unwrap().width, 100.0);
    let visible = overflowing_row("");
    assert!(visible.layout_rect(2).unwrap().width >= 300.0);
}

// ---- overflow: hidden ----

pub(crate) fn paint_at_1x(tree: &mut SceneTree) -> Scene {
    let mut scene = Scene::new();
    tree.paint(&mut scene, 1.0);
    scene
}

/// Appends a node's own drawing the way `paint` composes it: `draw` encodes it in
/// coordinates local to the node's border box, and the fragment is appended at `origin`
/// (window coordinates, scale 1).
pub(crate) fn node(scene: &mut Scene, origin: (f64, f64), draw: impl FnOnce(&mut Scene)) {
    let mut fragment = Scene::new();
    draw(&mut fragment);
    scene.append(
        &fragment,
        Some(Affine::scale(1.0) * Affine::translate(origin)),
    );
}

pub(crate) fn rounded(x0: f64, y0: f64, x1: f64, y1: f64, radius: f64) -> RoundedRect {
    RoundedRect::from_rect(Rect::new(x0, y0, x1, y1), radius)
}

pub(crate) fn fill(scene: &mut Scene, rgba: [u8; 4], shape: &RoundedRect) {
    let [r, g, b, a] = rgba;
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        VColor::from_rgba8(r, g, b, a),
        None,
        shape,
    );
}

pub(crate) const WHITE: [u8; 4] = [255, 255, 255, 255];
pub(crate) const RED: [u8; 4] = [255, 0, 0, 255];

#[test]
fn child_larger_than_its_parent_is_clipped_to_the_parent() {
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"overflow":"hidden","backgroundColor":"#ffffff"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":300,"height":300,"backgroundColor":"#ff0000"}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    let mut expected = Scene::new();
    node(&mut expected, (0.0, 0.0), |s| {
        fill(s, WHITE, &rounded(0.0, 0.0, 100.0, 100.0, 0.0));
    });
    expected.push_clip_layer(
        Fill::NonZero,
        Affine::IDENTITY,
        &rounded(0.0, 0.0, 100.0, 100.0, 0.0),
    );
    node(&mut expected, (0.0, 0.0), |s| {
        fill(s, RED, &rounded(0.0, 0.0, 300.0, 300.0, 0.0));
    });
    expected.pop_layer();
    assert!(same_encoding(&paint_at_1x(&mut tree), &expected));
}

#[test]
fn border_stays_outside_the_rounded_inner_clip() {
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"overflow":"hidden","borderWidth":2,"borderRadius":8,"borderColor":"#ffffff"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":100,"height":100,"backgroundColor":"#ff0000"}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    let mut expected = Scene::new();
    node(&mut expected, (0.0, 0.0), |s| {
        s.stroke(
            &Stroke::new(2.0),
            Affine::IDENTITY,
            VColor::from_rgba8(255, 255, 255, 255),
            None,
            &rounded(1.0, 1.0, 99.0, 99.0, 7.0),
        );
    });
    // Padding box (inset by the border) with radius 8 - 2 = 6.
    expected.push_clip_layer(
        Fill::NonZero,
        Affine::IDENTITY,
        &rounded(2.0, 2.0, 98.0, 98.0, 6.0),
    );
    // The child sits at the padding box's origin.
    node(&mut expected, (2.0, 2.0), |s| {
        fill(s, RED, &rounded(0.0, 0.0, 100.0, 100.0, 0.0));
    });
    expected.pop_layer();
    assert!(same_encoding(&paint_at_1x(&mut tree), &expected));
}

#[test]
fn nested_clips_nest_layers() {
    // #2 clips and sticks out of clipping #1; #3 is inside both.
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"overflow":"hidden"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":80,"height":80,"margin":{"left":50},"overflow":"hidden"}}},
        {"op":"createNode","id":3,"kind":"box","props":{"style":{"width":200,"height":200,"backgroundColor":"#ff0000"}}},
        {"op":"appendChild","parent":2,"child":3},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    assert_eq!(
        paint(&mut tree),
        [
            Draw::BeginClip,
            Draw::BeginClip,
            Draw::Color { alpha: 255 },
            Draw::EndLayer,
            Draw::EndLayer,
        ]
    );
}

#[test]
fn visible_overflow_adds_no_clip() {
    for style in ["", r#","overflow":"visible""#] {
        let draws = paint(&mut parent_child(style, ""));
        assert_eq!(layer_counts(&draws), (0, 0), "style {style:?}");
        assert_eq!(draws.len(), 2);
    }
}

#[test]
fn clipping_node_with_no_room_inside_hides_its_subtree() {
    // A border that fills the box leaves an empty padding box; a zero-size box has none.
    for (box_style, own_draws) in [
        (
            r##""width":10,"height":10,"borderWidth":5,"backgroundColor":"#ffffff""##,
            1,
        ),
        (r#""width":0,"height":0"#, 0),
    ] {
        let mut tree = tree(&format!(
            r##"[
            {{"op":"createNode","id":1,"kind":"box","props":{{"style":{{{box_style},"overflow":"hidden","opacity":0.5}}}}}},
            {{"op":"createNode","id":2,"kind":"box","props":{{"style":{{"width":50,"height":50,"flexShrink":0,"backgroundColor":"#ff0000"}}}}}},
            {{"op":"appendChild","parent":1,"child":2}},
            {{"op":"appendChild","parent":0,"child":1}}
        ]"##
        ));
        let draws = paint(&mut tree);
        assert!(!draws.contains(&Draw::BeginClip), "{draws:?}");
        let colors = draws
            .iter()
            .filter(|d| matches!(d, Draw::Color { .. }))
            .count();
        assert_eq!(colors, own_draws, "{draws:?}");
        let (begins, ends) = layer_counts(&draws);
        assert_eq!(begins, ends, "{draws:?}");
    }
}

#[test]
fn translucent_clipping_box_fades_as_one_tight_group() {
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"borderRadius":10,"overflow":"hidden","opacity":0.5,"backgroundColor":"#ffffff"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":300,"height":300,"backgroundColor":"#ff0000"}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    let border_box = rounded(0.0, 0.0, 100.0, 100.0, 10.0);
    let mut expected = Scene::new();
    // The group is the border box, not the viewport, and holds the background too.
    expected.push_layer(
        Fill::NonZero,
        Mix::Normal,
        0.5,
        Affine::IDENTITY,
        &border_box,
    );
    node(&mut expected, (0.0, 0.0), |s| fill(s, WHITE, &border_box));
    expected.push_clip_layer(Fill::NonZero, Affine::IDENTITY, &border_box);
    node(&mut expected, (0.0, 0.0), |s| {
        fill(s, RED, &rounded(0.0, 0.0, 300.0, 300.0, 0.0));
    });
    expected.pop_layer();
    expected.pop_layer();
    assert!(same_encoding(&paint_at_1x(&mut tree), &expected));
}

#[test]
fn hidden_node_and_its_subtree_draw_nothing() {
    let draws = paint(&mut parent_child(
        r##","display":"none","borderWidth":2,"borderColor":"#000000""##,
        "",
    ));
    assert!(draws.is_empty(), "{draws:?}");
    // Hiding only the child still draws the parent.
    let draws = paint(&mut parent_child("", r#","display":"none""#));
    assert_eq!(draws, [Draw::Color { alpha: 255 }]);
}
