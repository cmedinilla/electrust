//! CSS Grid layout: tracks, auto-placement, explicit placement and per-axis gaps.

use core_protocol::{NodeId, UiBatch};

use crate::SceneTree;
use crate::layout::{LayoutRect, Viewport};
use crate::paint_tests::tree;

/// Box #1 with `container_style`, holding one box per entry of `items` (ids 10, 11, ...)
/// with that entry as its style.
fn grid(container_style: &str, items: &[&str]) -> SceneTree {
    let mut json = format!(
        r#"[{{"op":"createNode","id":1,"kind":"box","props":{{"style":{{{container_style}}}}}}}"#
    );
    for (i, style) in items.iter().enumerate() {
        let id = 10 + i;
        json.push_str(&format!(
            r#",{{"op":"createNode","id":{id},"kind":"box","props":{{"style":{{{style}}}}}}},{{"op":"appendChild","parent":1,"child":{id}}}"#
        ));
    }
    json.push_str(r#",{"op":"appendChild","parent":0,"child":1}]"#);
    tree(&json)
}

fn rect(tree: &SceneTree, id: NodeId) -> LayoutRect {
    tree.layout_rect(id).expect("laid out")
}

fn origin(tree: &SceneTree, id: NodeId) -> (f32, f32) {
    let r = rect(tree, id);
    (r.x, r.y)
}

#[test]
fn grid_container_places_items_in_columns_and_wraps_rows() {
    let tree = grid(
        r#""display":"grid","gridTemplateColumns":[50,50]"#,
        &[r#""height":20"#; 3],
    );
    assert_eq!(origin(&tree, 10), (0.0, 0.0));
    assert_eq!(origin(&tree, 11), (50.0, 0.0));
    assert_eq!(origin(&tree, 12), (0.0, 20.0));
}

#[test]
fn fixed_and_flexible_columns() {
    let tree = grid(
        r#""display":"grid","width":420,"gridTemplateColumns":[100,"1fr","2fr"],"columnGap":10"#,
        &[r#""height":20"#; 3],
    );
    let columns: Vec<(f32, f32)> = (10..13)
        .map(|id| {
            let r = rect(&tree, id);
            (r.x, r.width)
        })
        .collect();
    assert_eq!(columns, vec![(0.0, 100.0), (110.0, 100.0), (220.0, 200.0)]);
}

#[test]
fn percent_and_minmax_tracks() {
    let tree = grid(
        r#""display":"grid","width":400,"gridTemplateColumns":["25%",{"min":50,"max":"1fr"}]"#,
        &[r#""height":20"#; 2],
    );
    assert_eq!(rect(&tree, 10).width, 100.0);
    assert_eq!((rect(&tree, 11).x, rect(&tree, 11).width), (100.0, 300.0));
}

#[test]
fn implicit_rows_use_grid_auto_rows() {
    let tree = grid(
        r#""display":"grid","gridTemplateColumns":[50,50],"gridAutoRows":[40]"#,
        &[""; 5],
    );
    let rows: Vec<(f32, f32)> = (10..15)
        .map(|id| {
            let r = rect(&tree, id);
            (r.y, r.height)
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            (0.0, 40.0),
            (0.0, 40.0),
            (40.0, 40.0),
            (40.0, 40.0),
            (80.0, 40.0)
        ]
    );
}

#[test]
fn spanning_header_takes_the_first_row() {
    let tree = grid(
        r#""display":"grid","gridTemplateColumns":[50,50,50]"#,
        &[
            r#""height":20,"gridColumn":{"start":1,"span":3}"#,
            r#""height":20"#,
        ],
    );
    assert_eq!(
        rect(&tree, 10),
        LayoutRect {
            x: 0.0,
            y: 0.0,
            width: 150.0,
            height: 20.0
        }
    );
    assert_eq!(origin(&tree, 11), (0.0, 20.0));
}

#[test]
fn line_placements_and_negative_lines() {
    let tree = grid(
        r#""display":"grid","gridTemplateColumns":[50,50,50],"gridTemplateRows":[20,20]"#,
        &[
            // Last column, second row.
            r#""gridColumn":3,"gridRow":2"#,
            // From the first to the last explicit line.
            r#""gridColumn":{"start":1,"end":-1},"gridRow":1"#,
            // Spanning backwards from line 3.
            r#""gridColumn":{"end":3,"span":2},"gridRow":2"#,
        ],
    );
    assert_eq!(origin(&tree, 10), (100.0, 20.0));
    assert_eq!((rect(&tree, 11).x, rect(&tree, 11).width), (0.0, 150.0));
    assert_eq!((rect(&tree, 12).x, rect(&tree, 12).width), (0.0, 100.0));
}

#[test]
fn row_gap_overrides_gap_in_flex() {
    let tree = grid(r#""gap":10,"rowGap":4"#, &[r#""height":20"#; 2]);
    assert_eq!(origin(&tree, 11), (0.0, 24.0));

    // A row only uses the column gap, which falls back to `gap`.
    let tree = grid(
        r#""flexDirection":"row","gap":10,"rowGap":4"#,
        &[r#""width":20"#; 2],
    );
    assert_eq!(origin(&tree, 11), (30.0, 0.0));
}

#[test]
fn per_axis_gaps_in_grid() {
    let tree = grid(
        r#""display":"grid","gridTemplateColumns":[50,50],"gap":10,"columnGap":2"#,
        &[r#""height":20"#; 3],
    );
    assert_eq!(origin(&tree, 11), (52.0, 0.0));
    assert_eq!(origin(&tree, 12), (0.0, 30.0));
}

#[test]
fn switching_between_flex_and_grid_relays_out() {
    let mut tree = grid(
        r#""flexDirection":"row""#,
        &[r#""width":50,"height":20"#; 2],
    );
    assert_eq!(origin(&tree, 11), (50.0, 0.0));

    let batch: UiBatch = serde_json::from_str(
        r#"[{"op":"updateProps","id":1,"props":{"style":{"display":"grid","gridTemplateColumns":[50]}}}]"#,
    )
    .unwrap();
    assert!(tree.apply_batch(&batch).is_empty());
    tree.compute_layout(Viewport {
        width: 400.0,
        height: 300.0,
    })
    .unwrap();
    assert_eq!(origin(&tree, 11), (0.0, 20.0));
}

#[test]
fn hidden_grid_items_leave_their_cell() {
    let tree = grid(
        r#""display":"grid","gridTemplateColumns":[50,50]"#,
        &[r#""height":20,"display":"none""#, r#""height":20"#],
    );
    assert!(tree.layout_rect(10).is_none());
    assert_eq!(origin(&tree, 11), (0.0, 0.0));
}

#[test]
fn grid_on_a_text_node_is_ignored() {
    let tree = tree(
        r#"[
        {"op":"createNode","id":1,"kind":"text","props":{"style":{"display":"grid","gridTemplateColumns":[10,10],"width":100,"height":20}}},
        {"op":"createNode","id":2,"kind":"rawText"},
        {"op":"setText","id":2,"text":"hello"},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    // Still one paragraph leaf with its own size.
    assert_eq!(rect(&tree, 1).width, 100.0);
    assert!(tree.paragraph(1).is_some());
}
