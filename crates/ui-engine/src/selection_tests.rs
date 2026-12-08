//! Text selection: what can be selected, pointer selection, offsets, how a selection
//! follows content changes, change records, painting and repaint marks.
//!
//! Uses the Inter fixture with no system fonts, so positions are the same on every OS.

use core_protocol::{FontFace, NodeId, UiBatch};
use parley::Affinity;
use parley::editing::Cursor;
use vello::Scene;
use vello::low_level::vello_encoding::DrawTag;
use vello::peniko::Color as VColor;

use crate::layout::Viewport;
use crate::text::FontSource;
use crate::{FontData, SceneTree, SelectionChange};

const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
};

const REGULAR: &[u8] = include_bytes!("../testdata/fonts/InterSubset-Regular.ttf");

fn new_tree() -> SceneTree {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    let face = FontFace {
        family: "Inter".to_owned(),
        src: "fonts/test.ttf".to_owned(),
        weight: None,
        style: None,
    };
    tree.register_font(&FontData::new(REGULAR.to_vec()), &face)
        .unwrap();
    tree
}

fn apply(tree: &mut SceneTree, json: &str) {
    let batch: UiBatch = serde_json::from_str(json).unwrap();
    let errors = tree.apply_batch(&batch);
    assert!(errors.is_empty(), "{errors:?}");
}

fn update(tree: &mut SceneTree, json: &str) {
    apply(tree, json);
    tree.compute_layout(VIEWPORT).unwrap();
}

/// Commands for paragraph `id` (run `id + 1`) with `style`, appended to `parent`.
fn paragraph_json(parent: NodeId, id: NodeId, style: &str, content: &str) -> String {
    let content = serde_json::to_string(content).unwrap();
    format!(
        r#"{{"op":"createNode","id":{id},"kind":"text","props":{{"style":{{"fontFamily":"Inter","fontSize":20{style}}}}}}},
        {{"op":"createNode","id":{run},"kind":"rawText"}},
        {{"op":"setText","id":{run},"text":{content}}},
        {{"op":"appendChild","parent":{id},"child":{run}}},
        {{"op":"appendChild","parent":{parent},"child":{id}}}"#,
        run = id + 1
    )
}

/// Column #1 (`box_style`, 300 px wide) on the root, with paragraph #2 (`style`).
fn tree_with(box_style: &str, style: &str, content: &str) -> SceneTree {
    let mut tree = new_tree();
    update(
        &mut tree,
        &format!(
            r#"[{{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"width":300,"alignItems":"flex-start"{box_style}}}}}}},
                {{"op":"appendChild","parent":0,"child":1}},
                {}]"#,
            paragraph_json(1, 2, style, content)
        ),
    );
    tree
}

/// A selectable `hello world` paragraph #2.
fn hello() -> SceneTree {
    tree_with("", r#","userSelect":"text""#, "hello world")
}

/// Window position of the caret before byte `byte` of paragraph `root` (mid-line).
fn at(tree: &SceneTree, root: NodeId, byte: usize) -> (f32, f32) {
    let layout = &tree.paragraph(root).unwrap().layout;
    let content = tree.content_rect(root).unwrap();
    let caret = Cursor::from_byte_index(layout, byte, Affinity::Downstream).geometry(layout, 1.0);
    (
        content.x + caret.x0 as f32,
        content.y + ((caret.y0 + caret.y1) / 2.0) as f32,
    )
}

fn press(tree: &mut SceneTree, (x, y): (f32, f32)) -> bool {
    match tree.selectable_paragraph_at(x, y) {
        Some(root) => tree.select_at(root, x, y),
        None => {
            tree.clear_selection();
            false
        }
    }
}

fn drag(tree: &mut SceneTree, (x, y): (f32, f32)) {
    assert!(tree.extend_selection_to(x, y));
}

/// Presses before byte `byte` of paragraph `root`.
fn press_at(tree: &mut SceneTree, root: NodeId, byte: usize) -> bool {
    let point = at(tree, root, byte);
    press(tree, point)
}

/// Drags to before byte `byte` of paragraph `root`.
fn drag_at(tree: &mut SceneTree, root: NodeId, byte: usize) {
    let point = at(tree, root, byte);
    drag(tree, point);
}

fn change(root: NodeId, selection: Option<(u32, u32)>) -> SelectionChange {
    SelectionChange { root, selection }
}

// ---- selectable paragraphs ----

#[test]
fn default_label() {
    let mut tree = tree_with("", "", "hello world");
    let point = at(&tree, 2, 2);
    assert_eq!(tree.selectable_paragraph_at(point.0, point.1), None);
    assert!(!tree.select_at(2, point.0, point.1));
    assert!(!tree.extend_selection_to(point.0 + 30.0, point.1));
    assert_eq!(tree.selection(), None);
    assert!(tree.take_selection_changes().is_empty());
}

#[test]
fn selectable_container() {
    let tree = tree_with(r#","userSelect":"text""#, "", "hello world");
    let (x, y) = at(&tree, 2, 2);
    assert_eq!(tree.selectable_paragraph_at(x, y), Some(2));
}

#[test]
fn nested_span_keeps_the_paragraph_selectable() {
    // The topmost hit node is the paragraph root: spans have no rect of their own.
    let mut tree = hello();
    update(
        &mut tree,
        r#"[{"op":"createNode","id":10,"kind":"text","props":{"style":{"userSelect":"none"}}},
            {"op":"createNode","id":11,"kind":"rawText"},
            {"op":"setText","id":11,"text":"!"},
            {"op":"appendChild","parent":10,"child":11},
            {"op":"appendChild","parent":2,"child":10}]"#,
    );
    let (x, y) = at(&tree, 2, 2);
    assert_eq!(tree.selectable_paragraph_at(x, y), Some(2));
}

// ---- offsets ----

#[test]
fn emoji_boundary() {
    let mut tree = tree_with("", r#","userSelect":"text""#, "👍a");
    update(
        &mut tree,
        r#"[{"op":"setSelection","id":2,"start":1,"end":3}]"#,
    );
    let (root, start, end) = tree.selection().expect("selected");
    assert_eq!(root, 2);
    assert!(
        start == 0 || start == 2,
        "start {start} inside the surrogate pair"
    );
    assert_eq!(end, 3);
}

#[test]
fn backward_drag() {
    let mut tree = hello();
    assert!(press_at(&mut tree, 2, 11));
    drag_at(&mut tree, 2, 6);
    assert_eq!(tree.selection(), Some((2, 11, 6)));
}

// ---- pointer selection ----

#[test]
fn press_places_a_collapsed_selection() {
    let mut tree = hello();
    assert!(press_at(&mut tree, 2, 6));
    assert_eq!(tree.selection(), Some((2, 6, 6)));
}

#[test]
fn drag_across_a_word() {
    let mut tree = hello();
    press_at(&mut tree, 2, 6);
    drag_at(&mut tree, 2, 11);
    assert_eq!(tree.selection(), Some((2, 6, 11)));
}

#[test]
fn drag_past_the_edge() {
    // Two lines at 300 px.
    let text = "hello world hello world hello world";
    let mut tree = tree_with("", r#","userSelect":"text""#, text);
    assert_eq!(tree.paragraph(2).unwrap().line_count(), 2);
    press_at(&mut tree, 2, 0);
    let last_line_start = tree
        .paragraph(2)
        .unwrap()
        .layout
        .get(1)
        .unwrap()
        .text_range()
        .start;
    let (x, _) = at(&tree, 2, last_line_start + 3);
    let below = tree.layout_rect(2).unwrap();
    drag(&mut tree, (x, below.y + below.height + 50.0));
    let (_, _, focus) = tree.selection().unwrap();
    assert_eq!(focus as usize, last_line_start + 3);
    // Far right of the window: the end of the line the pointer is level with.
    let (_, y0) = at(&tree, 2, 2);
    drag(&mut tree, (790.0, y0));
    let first_line_end = tree
        .paragraph(2)
        .unwrap()
        .layout
        .get(0)
        .unwrap()
        .text_range()
        .end;
    let (_, _, focus) = tree.selection().unwrap();
    assert!(
        (focus as usize).abs_diff(first_line_end) <= 1,
        "focus {focus}, line ends at {first_line_end}"
    );
}

#[test]
fn double_click() {
    let mut tree = hello();
    let (x, y) = at(&tree, 2, 8);
    assert!(tree.select_word_at(2, x, y));
    assert_eq!(tree.selection(), Some((2, 6, 11)));
}

#[test]
fn shift_click() {
    let mut tree = hello();
    press_at(&mut tree, 2, 0);
    drag_at(&mut tree, 2, 5);
    // The shell extends a selection in the pressed paragraph instead of replacing it.
    drag_at(&mut tree, 2, 11);
    assert_eq!(tree.selection(), Some((2, 0, 11)));
}

#[test]
fn selecting_a_second_paragraph() {
    let mut tree = hello();
    update(
        &mut tree,
        &format!(
            "[{}]",
            paragraph_json(1, 4, r#","userSelect":"text""#, "second")
        ),
    );
    let (x, y) = at(&tree, 2, 8);
    tree.select_word_at(2, x, y);
    tree.take_selection_changes();
    assert!(press_at(&mut tree, 4, 2));
    assert_eq!(tree.selection(), Some((4, 2, 2)));
    assert_eq!(
        tree.take_selection_changes(),
        [change(2, None), change(4, Some((2, 2)))]
    );
}

#[test]
fn click_on_empty_space() {
    let mut tree = hello();
    let (x, y) = at(&tree, 2, 8);
    tree.select_word_at(2, x, y);
    tree.take_selection_changes();
    // Below the paragraph, inside column #1, which is not selectable.
    let column = tree.layout_rect(1).unwrap();
    assert!(!press(&mut tree, (column.x + 290.0, y)));
    assert_eq!(tree.selection(), None);
    assert_eq!(tree.take_selection_changes(), [change(2, None)]);
}

// ---- notifications ----

#[test]
fn dragging_records_the_latest_offsets_once_per_take() {
    let mut tree = hello();
    press_at(&mut tree, 2, 0);
    assert_eq!(tree.take_selection_changes(), [change(2, Some((0, 0)))]);
    drag_at(&mut tree, 2, 1);
    assert_eq!(tree.take_selection_changes(), [change(2, Some((0, 1)))]);
    // A move that changes nothing records nothing.
    drag_at(&mut tree, 2, 1);
    assert!(tree.take_selection_changes().is_empty());
    drag_at(&mut tree, 2, 2);
    drag_at(&mut tree, 2, 3);
    assert_eq!(tree.take_selection_changes(), [change(2, Some((0, 3)))]);
}

#[test]
fn programmatic_change() {
    let mut tree = hello();
    update(
        &mut tree,
        r#"[{"op":"setSelection","id":2,"start":0,"end":5}]"#,
    );
    assert_eq!(tree.selection(), Some((2, 0, 5)));
    assert!(tree.take_selection_changes().is_empty());
    update(&mut tree, r#"[{"op":"setSelection","id":2}]"#);
    assert_eq!(tree.selection(), None);
    assert!(tree.take_selection_changes().is_empty());
}

#[test]
fn set_selection_in_the_batch_that_creates_the_paragraph() {
    let mut tree = new_tree();
    update(
        &mut tree,
        &format!(
            r#"[{},{{"op":"setSelection","id":2,"start":0,"end":3}}]"#,
            paragraph_json(0, 2, r#","userSelect":"text""#, "hello")
        ),
    );
    assert_eq!(tree.selection(), Some((2, 0, 3)));
}

#[test]
fn set_selection_on_a_label_is_ignored() {
    let mut tree = tree_with("", "", "hello");
    update(
        &mut tree,
        r#"[{"op":"setSelection","id":2,"start":0,"end":3}]"#,
    );
    assert_eq!(tree.selection(), None);
}

#[test]
fn set_selection_on_an_unknown_node_is_an_error() {
    let mut tree = hello();
    let batch: UiBatch =
        serde_json::from_str(r#"[{"op":"setSelection","id":99,"start":0,"end":3}]"#).unwrap();
    assert_eq!(tree.apply_batch(&batch).len(), 1);
}

// ---- selection follows content changes ----

#[test]
fn shorter_text() {
    let mut tree = tree_with("", r#","userSelect":"text""#, "Clicks: 12");
    update(
        &mut tree,
        r#"[{"op":"setSelection","id":2,"start":8,"end":10}]"#,
    );
    update(&mut tree, r#"[{"op":"setText","id":3,"text":"Clicks: 3"}]"#);
    assert_eq!(tree.selection(), Some((2, 8, 9)));
    assert_eq!(tree.take_selection_changes(), [change(2, Some((8, 9)))]);
}

#[test]
fn unchanged_offsets_after_a_text_change_record_nothing() {
    let mut tree = tree_with("", r#","userSelect":"text""#, "Clicks: 12");
    update(
        &mut tree,
        r#"[{"op":"setSelection","id":2,"start":0,"end":6}]"#,
    );
    update(
        &mut tree,
        r#"[{"op":"setText","id":3,"text":"Clicks: 13"}]"#,
    );
    assert_eq!(tree.selection(), Some((2, 0, 6)));
    assert!(tree.take_selection_changes().is_empty());
}

#[test]
fn selectable_turned_off() {
    let mut tree = hello();
    press_at(&mut tree, 2, 3);
    tree.take_selection_changes();
    update(
        &mut tree,
        r#"[{"op":"updateProps","id":2,"props":{"style":{"fontFamily":"Inter","fontSize":20,"userSelect":"none"},"listeners":[]}}]"#,
    );
    assert_eq!(tree.selection(), None);
    assert_eq!(tree.take_selection_changes(), [change(2, None)]);
}

#[test]
fn selectable_turned_off_on_an_ancestor() {
    let mut tree = tree_with(r#","userSelect":"text""#, "", "hello");
    press_at(&mut tree, 2, 3);
    update(
        &mut tree,
        r#"[{"op":"updateProps","id":1,"props":{"style":{"width":300},"listeners":[]}}]"#,
    );
    assert_eq!(tree.selection(), None);
}

#[test]
fn hidden_or_removed_paragraphs_lose_the_selection() {
    let mut tree = hello();
    press_at(&mut tree, 2, 3);
    update(
        &mut tree,
        r#"[{"op":"updateProps","id":1,"props":{"style":{"width":300,"display":"none"},"listeners":[]}}]"#,
    );
    assert_eq!(tree.selection(), None);

    let mut tree = hello();
    press_at(&mut tree, 2, 3);
    tree.take_selection_changes();
    update(&mut tree, r#"[{"op":"removeChild","parent":1,"child":2}]"#);
    assert_eq!(tree.selection(), None);
    assert_eq!(tree.take_selection_changes(), [change(2, None)]);
}

// ---- painting ----

/// Packed premultiplied RGBA of every solid-color draw.
fn fill_colors(scene: &Scene) -> Vec<u32> {
    let encoding = scene.encoding();
    let mut data = encoding.draw_data.iter();
    let mut colors = Vec::new();
    for tag in &encoding.draw_tags {
        let words: Vec<u32> = (0..(tag.0 >> 2) & 0x7)
            .map(|_| *data.next().expect("draw data matches tags"))
            .collect();
        if *tag == DrawTag::COLOR {
            colors.push(words[0]);
        }
    }
    colors
}

fn packed(r: u8, g: u8, b: u8, a: u8) -> u32 {
    VColor::from_rgba8(r, g, b, a)
        .premultiply()
        .to_rgba8()
        .to_u32()
}

fn painted(tree: &mut SceneTree) -> Scene {
    let mut scene = Scene::new();
    tree.paint(&mut scene, 1.0);
    scene
}

fn count(colors: &[u32], color: u32) -> usize {
    colors.iter().filter(|c| **c == color).count()
}

const DEFAULT_HIGHLIGHT: (u8, u8, u8, u8) = (0x33, 0x90, 0xff, 0x66);

fn default_highlight() -> u32 {
    let (r, g, b, a) = DEFAULT_HIGHLIGHT;
    packed(r, g, b, a)
}

#[test]
fn two_line_selection() {
    let text = "hello world hello world hello world";
    let mut tree = tree_with("", r#","userSelect":"text""#, text);
    let second = tree
        .paragraph(2)
        .unwrap()
        .layout
        .get(1)
        .unwrap()
        .text_range()
        .start;
    update(
        &mut tree,
        &format!(
            r#"[{{"op":"setSelection","id":2,"start":3,"end":{}}}]"#,
            second + 3
        ),
    );
    let colors = fill_colors(&painted(&mut tree));
    assert_eq!(count(&colors, default_highlight()), 2, "one rect per line");
    // Under the glyphs: the highlight comes before the glyph run's color.
    let first_highlight = colors
        .iter()
        .position(|c| *c == default_highlight())
        .unwrap();
    let glyphs = colors
        .iter()
        .position(|c| *c == packed(0, 0, 0, 255))
        .unwrap();
    assert!(first_highlight < glyphs);
}

#[test]
fn custom_color() {
    let mut tree = tree_with(
        r##","selectionColor":"#ffcc0080""##,
        r#","userSelect":"text""#,
        "hello world",
    );
    update(
        &mut tree,
        r#"[{"op":"setSelection","id":2,"start":0,"end":5}]"#,
    );
    let colors = fill_colors(&painted(&mut tree));
    assert_eq!(count(&colors, packed(0xff, 0xcc, 0, 0x80)), 1);
    assert_eq!(count(&colors, default_highlight()), 0);
}

#[test]
fn selection_across_a_direction_change() {
    let mut tree = tree_with("", r#","userSelect":"text""#, "say שלום now");
    update(
        &mut tree,
        r#"[{"op":"setSelection","id":2,"start":2,"end":6}]"#,
    );
    let colors = fill_colors(&painted(&mut tree));
    assert_eq!(
        count(&colors, default_highlight()),
        2,
        "`y ` on the left and two Hebrew letters at the right end of the Hebrew word"
    );
}

#[test]
fn caret_after_a_click() {
    let mut tree = tree_with(
        "",
        r##","userSelect":"text","caretColor":"#ff0000""##,
        "hello",
    );
    press_at(&mut tree, 2, 2);
    let colors = fill_colors(&painted(&mut tree));
    assert_eq!(count(&colors, packed(255, 0, 0, 255)), 1, "one caret bar");
    assert_eq!(
        count(&colors, default_highlight()),
        0,
        "nothing highlighted"
    );
}

#[test]
fn read_only_label() {
    let mut tree = hello();
    press_at(&mut tree, 2, 2);
    let with_caret = fill_colors(&painted(&mut tree));
    let mut plain = hello();
    let without = fill_colors(&painted(&mut plain));
    assert_eq!(with_caret, without, "a collapsed selection paints nothing");
}

// ---- repaint marks ----

/// Column #1 with 100 boxes (#100..#199) and selectable paragraph #2.
fn crowded() -> SceneTree {
    let mut tree = hello();
    let boxes: Vec<String> = (100..200)
        .map(|id| {
            format!(
                r##"{{"op":"createNode","id":{id},"kind":"box","props":{{"style":{{"width":10,"height":2,"backgroundColor":"#888888"}}}}}},
                {{"op":"appendChild","parent":1,"child":{id}}}"##
            )
        })
        .collect();
    update(&mut tree, &format!("[{}]", boxes.join(",")));
    painted(&mut tree);
    tree
}

fn encodes(tree: &mut SceneTree) -> u64 {
    let before = tree.paint_encodes();
    painted(tree);
    tree.paint_encodes() - before
}

#[test]
fn selection_moves() {
    let mut tree = crowded();
    press_at(&mut tree, 2, 0);
    assert_eq!(encodes(&mut tree), 1);
    drag_at(&mut tree, 2, 4);
    assert_eq!(encodes(&mut tree), 1, "only the paragraph root");
    drag_at(&mut tree, 2, 4);
    assert_eq!(encodes(&mut tree), 0, "nothing moved");
    tree.clear_selection();
    assert_eq!(encodes(&mut tree), 1);
}

#[test]
fn inherited_selection_color_changes() {
    let mut tree = crowded();
    update(
        &mut tree,
        r#"[{"op":"setSelection","id":2,"start":0,"end":5}]"#,
    );
    assert_eq!(encodes(&mut tree), 1);
    update(
        &mut tree,
        r##"[{"op":"updateProps","id":1,"props":{"style":{"width":300,"alignItems":"flex-start","selectionColor":"#ffcc0080"},"listeners":[]}}]"##,
    );
    let encoded = encodes(&mut tree);
    // The column itself (its props changed) and the paragraph that reads the color.
    assert_eq!(encoded, 2);
    let colors = fill_colors(&painted(&mut tree));
    assert_eq!(count(&colors, packed(0xff, 0xcc, 0, 0x80)), 1);
}
