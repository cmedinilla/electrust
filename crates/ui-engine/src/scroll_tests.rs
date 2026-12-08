//! Scroll containers: ranges, offsets, `scrollTo`, wheel chaining, paint and hit-testing.

use core_protocol::{NodeId, ROOT_NODE_ID, UiBatch};
use vello::Scene;
use vello::kurbo::{Affine, Rect, RoundedRect};
use vello::peniko::{Color as VColor, Fill};

use crate::layout::Viewport;
use crate::paint_tests::{node, same_encoding, tree};
use crate::{EngineError, SceneTree, ScrollChange};

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
};

/// Ids of the ten 50px rows of [`list`].
const ROWS: std::ops::Range<NodeId> = 10..20;

fn apply(tree: &mut SceneTree, json: &str) -> Vec<EngineError> {
    let batch: UiBatch = serde_json::from_str(json).unwrap();
    let errors = tree.apply_batch(&batch);
    tree.compute_layout(VIEWPORT).unwrap();
    errors
}

fn ok(tree: &mut SceneTree, json: &str) {
    let errors = apply(tree, json);
    assert!(errors.is_empty(), "{errors:?}");
}

fn scroll_to(tree: &mut SceneTree, id: NodeId, y: f32) {
    ok(tree, &format!(r#"[{{"op":"scrollTo","id":{id},"y":{y}}}]"#));
}

/// Box #1: a 100x100 scroll container with `extra_style`, holding ten 50px rows
/// (#10..#19) with listeners and a background.
fn list(extra_style: &str) -> SceneTree {
    let mut json = format!(
        r##"[{{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"width":100,"height":100,"overflow":"scroll"{extra_style}}}}}}}"##
    );
    for id in ROWS {
        json.push_str(&format!(
            r##",{{"op":"createNode","id":{id},"kind":"box","props":{{"style":{{"height":50,"backgroundColor":"#ff0000"}},"listeners":["click"]}}}},{{"op":"appendChild","parent":1,"child":{id}}}"##
        ));
    }
    json.push_str(r#",{"op":"appendChild","parent":0,"child":1}]"#);
    tree(&json)
}

#[test]
fn scroll_range_and_clamped_request() {
    let mut tree = list("");
    assert_eq!(tree.scroll_offset(1), Some((0.0, 0.0)));
    // Ten rows are 500px tall in a 100px box: range (0, 400). Both axes clamp.
    ok(&mut tree, r#"[{"op":"scrollTo","id":1,"x":50,"y":1000}]"#);
    assert_eq!(tree.scroll_offset(1), Some((0.0, 400.0)));
    ok(&mut tree, r#"[{"op":"scrollTo","id":1,"y":-20}]"#);
    assert_eq!(tree.scroll_offset(1), Some((0.0, 0.0)));
}

#[test]
fn scroll_range_is_content_beyond_the_padding_box() {
    let mut tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"height":100,"overflow":"scroll"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"height":400}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    scroll_to(&mut tree, 1, 10_000.0);
    assert_eq!(tree.scroll_offset(1), Some((0.0, 300.0)));
}

#[test]
fn scrolled_child_is_shifted_but_its_container_is_not() {
    let mut tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"margin":10,"overflow":"scroll"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"height":200}}},
        {"op":"createNode","id":3,"kind":"box","props":{"style":{"height":50}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":1,"child":3},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    assert_eq!(tree.layout_rect(3).map(|r| (r.x, r.y)), Some((10.0, 210.0)));
    let generation = tree.generation();
    scroll_to(&mut tree, 1, 150.0);
    assert_eq!(tree.layout_rect(1).map(|r| (r.x, r.y)), Some((10.0, 10.0)));
    assert_eq!(tree.layout_rect(3).map(|r| (r.x, r.y)), Some((10.0, 60.0)));
    assert!(tree.generation() > generation);
}

#[test]
fn offset_is_clamped_when_content_shrinks() {
    let mut tree = list("");
    scroll_to(&mut tree, 1, 300.0);
    tree.take_scroll_changes();
    // Keep three rows: 150px of content in a 100px box, so the range becomes 50.
    let removals: Vec<String> = (13..20)
        .map(|id| format!(r#"{{"op":"removeChild","parent":1,"child":{id}}}"#))
        .collect();
    ok(&mut tree, &format!("[{}]", removals.join(",")));
    assert_eq!(tree.scroll_offset(1), Some((0.0, 50.0)));
    assert_eq!(
        tree.take_scroll_changes(),
        vec![ScrollChange {
            id: 1,
            x: 0.0,
            y: 50.0
        }]
    );
}

#[test]
fn scroll_to_reaches_content_added_in_the_same_batch() {
    let mut tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"height":100,"overflow":"scroll"}}},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    ok(
        &mut tree,
        r#"[
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"height":400}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"scrollTo","id":1,"y":250}
    ]"#,
    );
    assert_eq!(tree.scroll_offset(1), Some((0.0, 250.0)));
}

#[test]
fn scroll_to_keeps_the_missing_axis() {
    // Wide and tall content: both axes can scroll.
    let mut tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"overflow":"scroll"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":300,"height":300}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    scroll_to(&mut tree, 1, 120.0);
    ok(&mut tree, r#"[{"op":"scrollTo","id":1,"x":30}]"#);
    assert_eq!(tree.scroll_offset(1), Some((30.0, 120.0)));
}

#[test]
fn scroll_to_ignores_other_nodes_and_reports_unknown_ones() {
    let mut tree = list("");
    ok(
        &mut tree,
        r#"[{"op":"scrollTo","id":10,"y":20},{"op":"scrollTo","id":0,"y":20}]"#,
    );
    assert_eq!(tree.scroll_offset(10), None);
    assert_eq!(tree.scroll_offset(ROOT_NODE_ID), None);
    let errors = apply(&mut tree, r#"[{"op":"scrollTo","id":99,"y":20}]"#);
    assert!(
        matches!(errors[..], [EngineError::UnknownNode(99)]),
        "{errors:?}"
    );
}

#[test]
fn a_node_that_stops_scrolling_or_is_removed_loses_its_offset() {
    let mut tree = list("");
    scroll_to(&mut tree, 1, 100.0);
    ok(
        &mut tree,
        r#"[{"op":"updateProps","id":1,"props":{"style":{"width":100,"height":100,"overflow":"hidden"}}}]"#,
    );
    assert_eq!(tree.scroll_offset(1), None);
    assert_eq!(tree.layout_rect(10).map(|r| r.y), Some(0.0));

    // Scrolling again starts from the top.
    ok(
        &mut tree,
        r#"[{"op":"updateProps","id":1,"props":{"style":{"width":100,"height":100,"overflow":"scroll"}}}]"#,
    );
    assert_eq!(tree.scroll_offset(1), Some((0.0, 0.0)));
    scroll_to(&mut tree, 1, 100.0);
    ok(&mut tree, r#"[{"op":"removeChild","parent":0,"child":1}]"#);
    assert_eq!(tree.scroll_offset(1), None);
    assert!(tree.take_scroll_changes().is_empty());
}

#[test]
fn changes_are_reported_once_and_only_when_the_offset_moves() {
    let mut tree = list("");
    assert!(tree.take_scroll_changes().is_empty());
    ok(
        &mut tree,
        r#"[{"op":"scrollTo","id":1,"y":40},{"op":"scrollTo","id":1,"y":80}]"#,
    );
    assert_eq!(
        tree.take_scroll_changes(),
        vec![ScrollChange {
            id: 1,
            x: 0.0,
            y: 80.0
        }]
    );
    scroll_to(&mut tree, 1, 80.0);
    assert!(tree.take_scroll_changes().is_empty());
}

/// Outer #1 (100px tall) holds inner #2 (100px tall, 200px of content in #3) followed by
/// 200px of content (#4): the inner range is 100 and the outer range is 200.
fn nested() -> SceneTree {
    tree(
        r#"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"overflow":"scroll"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"height":100,"overflow":"scroll"}}},
        {"op":"createNode","id":3,"kind":"box","props":{"style":{"height":200}}},
        {"op":"createNode","id":4,"kind":"box","props":{"style":{"height":200}}},
        {"op":"appendChild","parent":2,"child":3},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":1,"child":4},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    )
}

#[test]
fn wheel_scrolls_the_deepest_container_that_can_move() {
    let mut tree = nested();
    assert_eq!(tree.scroll_by(50.0, 50.0, 0.0, 40.0), Some(2));
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(tree.scroll_offset(2), Some((0.0, 40.0)));
    assert_eq!(tree.scroll_offset(1), Some((0.0, 0.0)));
    assert_eq!(tree.layout_rect(3).map(|r| r.y), Some(-40.0));
}

#[test]
fn wheel_chains_to_the_outer_container_at_the_inner_edge() {
    let mut tree = nested();
    scroll_to(&mut tree, 2, 100.0);
    tree.take_scroll_changes();
    assert_eq!(tree.scroll_by(50.0, 50.0, 0.0, 40.0), Some(1));
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(tree.scroll_offset(1), Some((0.0, 40.0)));
    assert_eq!(tree.scroll_offset(2), Some((0.0, 100.0)));
    assert_eq!(
        tree.take_scroll_changes(),
        vec![ScrollChange {
            id: 1,
            x: 0.0,
            y: 40.0
        }]
    );
}

#[test]
fn wheel_at_the_top_changes_nothing() {
    let mut tree = nested();
    let generation = tree.generation();
    assert_eq!(tree.scroll_by(50.0, 50.0, 0.0, -40.0), None);
    assert!(!tree.compute_layout(VIEWPORT).unwrap());
    assert_eq!(tree.generation(), generation);
    assert!(tree.take_scroll_changes().is_empty());
    // Outside every scroll container.
    assert_eq!(tree.scroll_by(300.0, 250.0, 0.0, 40.0), None);
}

#[test]
fn scrolled_list_draws_its_rows_shifted_inside_its_clip() {
    let mut tree = list("");
    scroll_to(&mut tree, 1, 150.0);
    let mut actual = Scene::new();
    tree.paint(&mut actual, 1.0);

    let mut expected = Scene::new();
    expected.push_clip_layer(
        Fill::NonZero,
        Affine::IDENTITY,
        &RoundedRect::from_rect(Rect::new(0.0, 0.0, 100.0, 100.0), 0.0),
    );
    for row in 0..10 {
        // Each row's fragment is the same; only where it is appended moves.
        let y = f64::from(row) * 50.0 - 150.0;
        node(&mut expected, (0.0, y), |s| {
            s.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                VColor::from_rgba8(255, 0, 0, 255),
                None,
                &RoundedRect::from_rect(Rect::new(0.0, 0.0, 100.0, 50.0), 0.0),
            );
        });
    }
    expected.pop_layer();
    // Only rows 3 to 5 overlap the clip (content y 150..250).
    assert!(same_encoding(&actual, &expected));
}

#[test]
fn clicking_a_scrolled_row_hits_the_row_drawn_there() {
    let mut tree = list("");
    scroll_to(&mut tree, 1, 150.0);
    // Content y = 90 + 150 = 240: row index 4 (#14), not row 1 (#11).
    assert_eq!(tree.hit_path(50.0, 90.0), vec![ROOT_NODE_ID, 1, 14]);
}

#[test]
fn rows_scrolled_out_of_the_container_are_not_hit() {
    let mut tree = list(r#","margin":{"top":100,"right":0,"bottom":0,"left":0}"#);
    scroll_to(&mut tree, 1, 150.0);
    // Row 1 (#11) is drawn at y 0..50, above the container (y 100..200).
    assert_eq!(tree.layout_rect(11).map(|r| r.y), Some(0.0));
    assert_eq!(tree.hit_path(50.0, 25.0), vec![ROOT_NODE_ID]);
}
