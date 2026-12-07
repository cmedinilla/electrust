//! Positioning: absolute and relative offsets, `zIndex` paint order and hit-testing.

use std::borrow::Cow;

use core_protocol::{NodeId, ROOT_NODE_ID};
use vello::Scene;
use vello::kurbo::{Affine, Rect, RoundedRect};
use vello::peniko::{Color as VColor, Fill};

use crate::SceneTree;
use crate::layout::LayoutRect;
use crate::paint_tests::{node, same_encoding, tree};

fn rect(tree: &SceneTree, id: NodeId) -> LayoutRect {
    tree.layout_rect(id).expect("laid out")
}

fn origin(tree: &SceneTree, id: NodeId) -> (f32, f32) {
    let r = rect(tree, id);
    (r.x, r.y)
}

/// A 100x50 box (#1) at (30, 40) with `padding: 10`, holding a 16x16 absolute badge (#2)
/// pinned to the top-right corner and a 10px-tall flow child (#3). `extra` is appended
/// to the box's style.
fn badge(extra: &str) -> SceneTree {
    tree(&format!(
        r#"[
        {{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"width":100,"height":50,"padding":10,"margin":{{"left":30,"top":40}}{extra}}}}}}},
        {{"op":"createNode","id":2,"kind":"box","props":{{"style":{{"position":"absolute","top":-8,"right":-8,"width":16,"height":16}},"listeners":["click"]}}}},
        {{"op":"createNode","id":3,"kind":"box","props":{{"style":{{"height":10}}}}}},
        {{"op":"appendChild","parent":1,"child":2}},
        {{"op":"appendChild","parent":1,"child":3}},
        {{"op":"appendChild","parent":0,"child":1}}
    ]"#
    ))
}

#[test]
fn badge_in_a_corner() {
    let tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":50,"padding":10,"margin":{"left":30,"top":40}}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"position":"absolute","top":0,"right":0,"width":16,"height":16}}},
        {"op":"createNode","id":3,"kind":"box","props":{"style":{"height":10}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":1,"child":3},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    // The top-right corner of the box's padding box: (30 + 100 - 16, 40).
    assert_eq!(origin(&tree, 2), (114.0, 40.0));
    // The flow child is laid out as if the badge were not there.
    assert_eq!(origin(&tree, 3), (40.0, 50.0));
}

#[test]
fn overlay_fills_its_parent() {
    let tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":200,"height":100}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"position":"absolute","inset":0}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    assert_eq!(
        rect(&tree, 2),
        LayoutRect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 100.0
        }
    );
}

#[test]
fn percentage_offset_uses_the_padding_box() {
    let tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":200,"height":100}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"position":"absolute","left":"50%","width":10,"height":10}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    assert_eq!(rect(&tree, 2).x, 100.0);
}

#[test]
fn edge_overrides_the_inset_shorthand() {
    let tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":200,"height":100}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"position":"absolute","inset":0,"left":20}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    assert_eq!(
        rect(&tree, 2),
        LayoutRect {
            x: 20.0,
            y: 0.0,
            width: 180.0,
            height: 100.0
        }
    );
}

#[test]
fn nudged_item_does_not_move_its_siblings() {
    let tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"height":20,"top":5}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"height":20}}},
        {"op":"appendChild","parent":0,"child":1},
        {"op":"appendChild","parent":0,"child":2}
    ]"#,
    );
    assert_eq!(rect(&tree, 1).y, 5.0);
    assert_eq!(rect(&tree, 2).y, 20.0);
}

/// Two overlapping 100x100 siblings at the origin: A (#1, red, `a_style`) then
/// B (#2, blue, `b_style`), both listening for clicks.
fn siblings(a_style: &str, b_style: &str) -> SceneTree {
    tree(&format!(
        r##"[
        {{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"position":"absolute","width":100,"height":100,"backgroundColor":"#ff0000"{a_style}}},"listeners":["click"]}}}},
        {{"op":"createNode","id":2,"kind":"box","props":{{"style":{{"position":"absolute","width":100,"height":100,"backgroundColor":"#0000ff"{b_style}}},"listeners":["click"]}}}},
        {{"op":"appendChild","parent":0,"child":1}},
        {{"op":"appendChild","parent":0,"child":2}}
    ]"##
    ))
}

fn fill(scene: &mut Scene, rgba: [u8; 4], rect: Rect) {
    let [r, g, b, a] = rgba;
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        VColor::from_rgba8(r, g, b, a),
        None,
        &RoundedRect::from_rect(rect, 0.0),
    );
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const SQUARE: Rect = Rect::new(0.0, 0.0, 100.0, 100.0);

fn paint_at_1x(tree: &mut SceneTree) -> Scene {
    let mut scene = Scene::new();
    tree.paint(&mut scene, 1.0);
    scene
}

#[test]
fn siblings_paint_in_tree_order_without_z_index() {
    let mut tree = siblings("", "");
    let mut expected = Scene::new();
    node(&mut expected, (0.0, 0.0), |s| fill(s, RED, SQUARE));
    node(&mut expected, (0.0, 0.0), |s| fill(s, BLUE, SQUARE));
    assert!(same_encoding(&paint_at_1x(&mut tree), &expected));
    assert!(matches!(
        tree.children_in_paint_order(ROOT_NODE_ID),
        Cow::Borrowed(_)
    ));
}

#[test]
fn raised_sibling_is_painted_last() {
    let mut tree = siblings(r#","zIndex":1"#, "");
    let mut expected = Scene::new();
    node(&mut expected, (0.0, 0.0), |s| fill(s, BLUE, SQUARE));
    node(&mut expected, (0.0, 0.0), |s| fill(s, RED, SQUARE));
    assert!(same_encoding(&paint_at_1x(&mut tree), &expected));
    assert_eq!(&*tree.children_in_paint_order(ROOT_NODE_ID), &[2, 1]);
}

#[test]
fn equal_z_index_keeps_tree_order_and_negative_goes_first() {
    let tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"zIndex":2}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"zIndex":-1}}},
        {"op":"createNode","id":3,"kind":"box","props":{"style":{"zIndex":2}}},
        {"op":"createNode","id":4,"kind":"box"},
        {"op":"appendChild","parent":0,"child":1},
        {"op":"appendChild","parent":0,"child":2},
        {"op":"appendChild","parent":0,"child":3},
        {"op":"appendChild","parent":0,"child":4}
    ]"#,
    );
    assert_eq!(&*tree.children_in_paint_order(ROOT_NODE_ID), &[2, 4, 1, 3]);
}

#[test]
fn z_index_does_not_escape_the_parent() {
    // P (#1) holds a green child (#3) with zIndex 100; P's later sibling Q (#2, blue)
    // overlaps it and is still drawn over it.
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"position":"absolute","width":100,"height":100}}},
        {"op":"createNode","id":3,"kind":"box","props":{"style":{"width":100,"height":100,"zIndex":100,"backgroundColor":"#00ff00"},"listeners":["click"]}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"position":"absolute","width":100,"height":100,"backgroundColor":"#0000ff"},"listeners":["click"]}},
        {"op":"appendChild","parent":1,"child":3},
        {"op":"appendChild","parent":0,"child":1},
        {"op":"appendChild","parent":0,"child":2}
    ]"##,
    );
    let mut expected = Scene::new();
    node(&mut expected, (0.0, 0.0), |s| fill(s, GREEN, SQUARE));
    node(&mut expected, (0.0, 0.0), |s| fill(s, BLUE, SQUARE));
    assert!(same_encoding(&paint_at_1x(&mut tree), &expected));
    assert_eq!(tree.hit_path(50.0, 50.0), vec![ROOT_NODE_ID, 2]);
}

#[test]
fn overlapping_siblings_hit_the_later_one() {
    let tree = siblings("", "");
    assert_eq!(tree.hit_path(50.0, 50.0), vec![ROOT_NODE_ID, 2]);
}

#[test]
fn raised_sibling_is_hit_first() {
    let tree = siblings(r#","zIndex":1"#, "");
    assert_eq!(tree.hit_path(50.0, 50.0), vec![ROOT_NODE_ID, 1]);
}

#[test]
fn points_outside_the_window_have_no_path() {
    let tree = siblings("", "");
    assert!(tree.hit_path(-1.0, 50.0).is_empty());
    assert!(tree.hit_path(50.0, 300.0).is_empty());
}

#[test]
fn child_outside_its_parent_is_hit() {
    let tree = badge("");
    // The badge spans x 122..138, y 32..48; the box starts at (30, 40).
    assert_eq!(origin(&tree, 2), (122.0, 32.0));
    // Above the box: only the badge is there.
    assert_eq!(tree.hit_path(130.0, 35.0), vec![ROOT_NODE_ID, 1, 2]);
    // Right of the box.
    assert_eq!(tree.hit_path(135.0, 45.0), vec![ROOT_NODE_ID, 1, 2]);
}

#[test]
fn clipped_child_is_not_hit_outside_the_clip() {
    let tree = badge(r#","overflow":"hidden""#);
    assert_eq!(tree.hit_path(130.0, 35.0), vec![ROOT_NODE_ID]);
    // The visible part, inside the box, is still hit.
    assert_eq!(tree.hit_path(125.0, 45.0), vec![ROOT_NODE_ID, 1, 2]);
}

#[test]
fn scroll_container_clips_hits_too() {
    let tree = badge(r#","overflow":"scroll""#);
    assert_eq!(tree.hit_path(130.0, 35.0), vec![ROOT_NODE_ID]);
    assert_eq!(tree.hit_path(125.0, 45.0), vec![ROOT_NODE_ID, 1, 2]);
}

#[test]
fn clip_excludes_the_border() {
    let tree = badge(r##","overflow":"hidden","borderWidth":4,"borderColor":"#000000""##);
    // x = 127 is inside the box (30..130) but within its 4px right border.
    assert_eq!(tree.hit_path(127.0, 45.0), vec![ROOT_NODE_ID, 1]);
    assert_eq!(tree.hit_path(125.0, 45.0), vec![ROOT_NODE_ID, 1, 2]);
}
