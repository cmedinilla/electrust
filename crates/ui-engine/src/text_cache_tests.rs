//! Paragraph layout cache tests: the shared shaping cache and the per-paragraph
//! line-break memo. They use the Inter fixture with no system fonts, so metrics are the
//! same on every OS.

use core_protocol::{FontFace, UiBatch};
use taffy::{AvailableSpace, Size};
use vello::Scene;
use vello::low_level::vello_encoding::DrawTag;

use crate::layout::Viewport;
use crate::text::{FontSource, ParagraphSource, ShapeKey, SpanStyle};
use crate::{FontData, SceneTree};

const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
};

const REGULAR: &[u8] = include_bytes!("../testdata/fonts/InterSubset-Regular.ttf");

fn with_inter(mut tree: SceneTree) -> SceneTree {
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

fn new_tree() -> SceneTree {
    with_inter(SceneTree::with_font_source(FontSource::Empty))
}

fn apply(tree: &mut SceneTree, json: &str) {
    let batch: UiBatch = serde_json::from_str(json).unwrap();
    let errors = tree.apply_batch(&batch);
    assert!(errors.is_empty(), "{errors:?}");
}

/// Commands creating paragraph `id` (a `text` with run `id + 1`) under `parent`.
fn paragraph_json(parent: u32, id: u32, style: &str, content: &str) -> String {
    let content = serde_json::to_string(content).unwrap();
    format!(
        r#"{{"op":"createNode","id":{id},"kind":"text","props":{{"style":{{"fontFamily":"Inter"{style}}}}}}},
        {{"op":"createNode","id":{run},"kind":"rawText"}},
        {{"op":"setText","id":{run},"text":{content}}},
        {{"op":"appendChild","parent":{id},"child":{run}}},
        {{"op":"appendChild","parent":{parent},"child":{id}}}"#,
        run = id + 1
    )
}

/// A column box #1 (400 px wide) attached to the root.
fn column(tree: &mut SceneTree) {
    apply(
        tree,
        r#"[{"op":"createNode","id":1,"kind":"box","props":{"style":{"width":400,"alignItems":"flex-start"}}},
            {"op":"appendChild","parent":0,"child":1}]"#,
    );
}

fn add_paragraph(tree: &mut SceneTree, id: u32, style: &str, content: &str) {
    apply(
        tree,
        &format!("[{}]", paragraph_json(1, id, style, content)),
    );
}

fn layout(tree: &mut SceneTree) {
    tree.compute_layout(VIEWPORT).unwrap();
}

// ---- 1. line-break memo ----

#[test]
fn repeated_measurement_breaks_lines_once() {
    let mut tree = new_tree();
    column(&mut tree);
    add_paragraph(&mut tree, 10, "", "hello world, hello again");
    layout(&mut tree);

    let breaks = tree.text_line_breaks();
    let engine = tree.text_engine_mut();
    let available = Size {
        width: AvailableSpace::Definite(60.0),
        height: AvailableSpace::MaxContent,
    };
    let first = engine.measure(10, Size::NONE, available);
    let second = engine.measure(10, Size::NONE, available);
    assert_eq!(first, second);
    assert!(first.height > 0.0);
    assert_eq!(
        tree.text_line_breaks(),
        breaks + 1,
        "one break for two measurements"
    );
}

#[test]
fn unrelated_layout_change_skips_shaping_and_line_breaking() {
    let mut tree = new_tree();
    column(&mut tree);
    add_paragraph(&mut tree, 10, r#","textAlign":"center""#, "hello world");
    apply(
        &mut tree,
        r#"[{"op":"createNode","id":20,"kind":"box","props":{"style":{"height":10}}},
            {"op":"appendChild","parent":1,"child":20}]"#,
    );
    layout(&mut tree);
    let (builds, breaks) = (tree.text_builds(), tree.text_line_breaks());

    apply(
        &mut tree,
        r#"[{"op":"updateProps","id":20,"props":{"style":{"height":10,"padding":8}}}]"#,
    );
    assert!(tree.compute_layout(VIEWPORT).unwrap(), "layout must run");
    assert_eq!(tree.text_builds(), builds);
    assert_eq!(tree.text_line_breaks(), breaks);
}

#[test]
fn alignment_change_breaks_again() {
    let mut tree = new_tree();
    column(&mut tree);
    add_paragraph(&mut tree, 10, r#","width":300"#, "hi");
    layout(&mut tree);
    let x_start = first_glyph_offset(&tree);
    let breaks = tree.text_line_breaks();

    apply(
        &mut tree,
        r#"[{"op":"updateProps","id":10,"props":{"style":{"fontFamily":"Inter","width":300,"textAlign":"end"}}}]"#,
    );
    layout(&mut tree);
    assert!(tree.text_line_breaks() > breaks);
    assert!(
        first_glyph_offset(&tree) > x_start,
        "the line moved to the end"
    );
}

fn first_glyph_offset(tree: &SceneTree) -> f32 {
    let paragraph = tree.paragraph(10).unwrap();
    let line = paragraph.layout.lines().next().unwrap();
    line.metrics().offset
}

// ---- 2. shaping cache ----

fn source(
    text: &str,
    root: SpanStyle,
    spans: Vec<(std::ops::Range<usize>, SpanStyle)>,
) -> ParagraphSource {
    ParagraphSource {
        text: text.to_owned(),
        root_style: root,
        spans,
        span_nodes: Vec::new(),
        ..ParagraphSource::default()
    }
}

#[test]
fn every_shaping_field_is_part_of_the_key() {
    let base = SpanStyle::default();
    let key = |root: SpanStyle| ShapeKey::new(&source("hello", root, Vec::new()));
    let reference = key(base.clone());
    assert_eq!(reference, key(base.clone()));

    let variants = [
        SpanStyle {
            font_size: 17.0,
            ..base.clone()
        },
        SpanStyle {
            font_family: "serif".into(),
            ..base.clone()
        },
        SpanStyle {
            font_weight: 700,
            ..base.clone()
        },
        SpanStyle {
            italic: true,
            ..base.clone()
        },
        SpanStyle {
            line_height: Some(20.0),
            ..base.clone()
        },
        SpanStyle {
            letter_spacing: 0.5,
            ..base.clone()
        },
        SpanStyle {
            lang: Some("ja".into()),
            ..base.clone()
        },
    ];
    for variant in variants {
        assert_ne!(reference, key(variant.clone()), "{variant:?}");
    }
    assert_ne!(
        reference,
        ShapeKey::new(&source("hello!", base.clone(), Vec::new())),
        "text"
    );
    let rtl = ParagraphSource {
        direction: core_protocol::Direction::Rtl,
        ..source("hello", base.clone(), Vec::new())
    };
    assert_ne!(reference, ShapeKey::new(&rtl), "direction");

    let bold = SpanStyle {
        font_weight: 700,
        ..base.clone()
    };
    let span = |range| ShapeKey::new(&source("hello", base.clone(), vec![(range, bold.clone())]));
    assert_ne!(span(0..2), span(0..3), "span range");
    // Span node ids (and with them colors and opacity) are not part of the key.
    let mut with_nodes = source("hello", base.clone(), vec![(0..2, bold.clone())]);
    with_nodes.span_nodes = vec![7, 8];
    assert_eq!(span(0..2), ShapeKey::new(&with_nodes));
}

#[test]
fn repeated_list_rows_are_shaped_once() {
    let mut tree = new_tree();
    column(&mut tree);
    let builds = tree.text_builds();
    let rows: Vec<String> = (0..100)
        .map(|i| paragraph_json(1, 100 + 2 * i, "", "Untitled"))
        .collect();
    apply(&mut tree, &format!("[{}]", rows.join(",")));
    layout(&mut tree);

    assert_eq!(tree.text_builds(), builds + 1);
    let widths: Vec<f32> = (0..100)
        .map(|i| {
            tree.layout_rect(100 + 2 * i)
                .expect("every row is laid out")
                .width
        })
        .collect();
    assert!(widths[0] > 0.0);
    assert!(widths.iter().all(|w| *w == widths[0]));
    let mut scene = Scene::new();
    tree.paint(&mut scene, 1.0);
    assert_eq!(glyph_colors(&scene).len(), 100, "every row is painted");
}

/// Packed premultiplied RGBA of every solid-color draw, in order.
fn glyph_colors(scene: &Scene) -> Vec<u32> {
    let encoding = scene.encoding();
    let mut data = encoding.draw_data.iter();
    let mut colors = Vec::new();
    for tag in &encoding.draw_tags {
        let words = (tag.0 >> 2) & 0x7;
        for word in 0..words {
            let value = *data.next().expect("draw data matches tags");
            if *tag == DrawTag::COLOR && word == 0 {
                colors.push(value);
            }
        }
    }
    colors
}

#[test]
fn same_label_in_two_colors_shares_shaping_but_not_color() {
    let mut tree = new_tree();
    column(&mut tree);
    let builds = tree.text_builds();
    apply(
        &mut tree,
        &format!(
            "[{},{}]",
            paragraph_json(1, 10, r##","color":"#ffffff""##, "Save"),
            paragraph_json(1, 20, r##","color":"#000000""##, "Save"),
        ),
    );
    layout(&mut tree);
    assert_eq!(tree.text_builds(), builds + 1);

    let mut scene = Scene::new();
    tree.paint(&mut scene, 1.0);
    let colors = glyph_colors(&scene);
    assert_eq!(colors.len(), 2);
    assert_ne!(colors[0], colors[1], "each paragraph keeps its own color");
    assert!(
        colors.contains(&0xffff_ffff) && colors.contains(&0xff00_0000),
        "{colors:x?}"
    );
}

#[test]
fn different_span_boundaries_are_shaped_separately() {
    let mut tree = new_tree();
    column(&mut tree);
    let builds = tree.text_builds();
    apply(
        &mut tree,
        &format!(
            r#"[{},
            {{"op":"createNode","id":30,"kind":"text","props":{{"style":{{"fontWeight":"bold"}}}}}},
            {{"op":"createNode","id":31,"kind":"rawText"}},
            {{"op":"setText","id":31,"text":"world"}},
            {{"op":"appendChild","parent":30,"child":31}},
            {{"op":"appendChild","parent":10,"child":30}},
            {}]"#,
            paragraph_json(1, 10, "", "Hello "),
            paragraph_json(1, 20, "", "Hello world"),
        ),
    );
    layout(&mut tree);
    assert_eq!(tree.paragraph(10).unwrap().text(), "Hello world");
    assert_eq!(tree.text_builds(), builds + 2);
}

#[test]
fn remounted_paragraph_reuses_its_shaping() {
    let mut tree = new_tree();
    column(&mut tree);
    add_paragraph(&mut tree, 10, "", "Clicks: 3");
    layout(&mut tree);
    let width = tree.layout_rect(10).unwrap().width;
    let builds = tree.text_builds();

    apply(&mut tree, r#"[{"op":"removeChild","parent":1,"child":10}]"#);
    add_paragraph(&mut tree, 20, "", "Clicks: 3");
    layout(&mut tree);
    assert_eq!(
        tree.text_builds(),
        builds,
        "no shaping pass for the remount"
    );
    assert_eq!(tree.layout_rect(20).unwrap().width, width);
}

#[test]
fn cache_never_exceeds_its_capacity() {
    let mut tree = with_inter(SceneTree::with_shape_cache_capacity(FontSource::Empty, 2));
    column(&mut tree);
    let rows: Vec<String> = (0..5)
        .map(|i| paragraph_json(1, 100 + 2 * i, "", &format!("row {i}")))
        .collect();
    apply(&mut tree, &format!("[{}]", rows.join(",")));
    layout(&mut tree);

    assert!(tree.shape_cache_len() <= 2, "{}", tree.shape_cache_len());
    for i in 0..5 {
        let id = 100 + 2 * i;
        assert_eq!(tree.paragraph(id).unwrap().text(), format!("row {i}"));
        assert!(tree.layout_rect(id).unwrap().width > 0.0);
    }
}

#[test]
fn evicted_entry_is_shaped_again_like_a_fresh_paragraph() {
    let mut tree = with_inter(SceneTree::with_shape_cache_capacity(FontSource::Empty, 1));
    column(&mut tree);
    let text = "alpha beta gamma delta";
    add_paragraph(&mut tree, 10, r#","width":60"#, text);
    layout(&mut tree);
    add_paragraph(&mut tree, 20, "", "something else");
    layout(&mut tree); // evicts `text`
    apply(&mut tree, r#"[{"op":"removeChild","parent":1,"child":10}]"#);
    let builds = tree.text_builds();
    add_paragraph(&mut tree, 30, r#","width":60"#, text);
    layout(&mut tree);
    assert_eq!(
        tree.text_builds(),
        builds + 1,
        "shaped again after eviction"
    );

    let mut fresh = new_tree();
    column(&mut fresh);
    add_paragraph(&mut fresh, 30, r#","width":60"#, text);
    layout(&mut fresh);
    let (a, b) = (tree.paragraph(30).unwrap(), fresh.paragraph(30).unwrap());
    assert_eq!(
        (a.width(), a.height(), a.line_count()),
        (b.width(), b.height(), b.line_count())
    );
    assert!(a.line_count() > 1);
}

#[test]
fn registering_a_font_clears_the_shaping_cache() {
    let mut tree = new_tree();
    column(&mut tree);
    add_paragraph(&mut tree, 10, "", "Hello");
    layout(&mut tree);
    assert_eq!(tree.shape_cache_len(), 1);
    let tree = with_inter(tree);
    assert_eq!(tree.shape_cache_len(), 0);
}
