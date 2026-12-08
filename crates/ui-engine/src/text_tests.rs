//! Paragraph model and parley text engine tests.
//!
//! Tests that depend on real glyph metrics skip themselves when no system font
//! resolves (for example on a bare CI image), as the design allows.

use core_protocol::{UiBatch, UiCommand};
use vello::Scene;

use crate::SceneTree;
use crate::layout::Viewport;
use crate::paint_tests::{Draw, paint};
use crate::text::{DEFAULT_FONT_FAMILY, DEFAULT_FONT_SIZE, DEFAULT_FONT_WEIGHT, FontSource};

const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
};

fn batch(json: &str) -> UiBatch {
    serde_json::from_str(json).unwrap()
}

fn apply(tree: &mut SceneTree, json: &str) {
    let errors = tree.apply_batch(&batch(json));
    assert!(errors.is_empty(), "{errors:?}");
}

/// A `box` (id 1, row, `box_style`) holding `<text text_style>content</text>` as
/// text #2 with run #3, laid out in the default viewport.
fn paragraph_tree(
    source: FontSource,
    box_style: &str,
    text_style: &str,
    content: &str,
) -> SceneTree {
    let mut tree = SceneTree::with_font_source(source);
    let content = serde_json::to_string(content).unwrap();
    let box_style = if box_style.is_empty() {
        String::new()
    } else {
        format!(",{box_style}")
    };
    apply(
        &mut tree,
        &format!(
            r#"[
            {{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"flexDirection":"row","alignItems":"flex-start"{box_style}}}}}}},
            {{"op":"createNode","id":2,"kind":"text","props":{{"style":{{{text_style}}}}}}},
            {{"op":"createNode","id":3,"kind":"rawText"}},
            {{"op":"setText","id":3,"text":{content}}},
            {{"op":"appendChild","parent":2,"child":3}},
            {{"op":"appendChild","parent":1,"child":2}},
            {{"op":"appendChild","parent":0,"child":1}}
        ]"#
        ),
    );
    tree.compute_layout(VIEWPORT).unwrap();
    tree
}

fn text_tree(text_style: &str, content: &str) -> SceneTree {
    paragraph_tree(FontSource::System, r#""width":800"#, text_style, content)
}

/// True when the system has a font that actually produced glyph advances.
fn fonts_available() -> bool {
    let tree = text_tree("", "x");
    let ok = tree.paragraph(2).is_some_and(|p| p.width() > 0.0);
    if !ok {
        eprintln!("no system font resolved: skipping metric assertions");
    }
    ok
}

fn width_of(tree: &SceneTree) -> f32 {
    tree.layout_rect(2).unwrap().width
}

// ---- 3.1 paragraph structure ----

#[test]
fn text_with_two_runs_is_one_taffy_leaf() {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    apply(
        &mut tree,
        r#"[
        {"op":"createNode","id":1,"kind":"text"},
        {"op":"createNode","id":2,"kind":"rawText"},
        {"op":"createNode","id":3,"kind":"rawText"},
        {"op":"setText","id":2,"text":"Clicks: "},
        {"op":"setText","id":3,"text":"3"},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":1,"child":3},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(tree.layout_child_count(1), 0);
    assert!(tree.is_paragraph_root(1));
    assert!(!tree.is_paragraph_root(2) && !tree.is_paragraph_root(3));
    assert_eq!(tree.paragraph(1).unwrap().text(), "Clicks: 3");
    assert!(tree.layout_rect(2).is_none() && tree.layout_rect(3).is_none());
}

#[test]
fn moving_a_text_into_a_text_leaves_taffy() {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    apply(
        &mut tree,
        r#"[
        {"op":"createNode","id":1,"kind":"text"},
        {"op":"createNode","id":2,"kind":"text"},
        {"op":"appendChild","parent":0,"child":1},
        {"op":"appendChild","parent":0,"child":2}
    ]"#,
    );
    assert_eq!(tree.layout_child_count(0), 2);
    apply(&mut tree, r#"[{"op":"appendChild","parent":1,"child":2}]"#);
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(tree.layout_child_count(0), 1);
    assert!(!tree.is_paragraph_root(2));
    assert!(tree.layout_rect(2).is_none());
    assert!(
        tree.paragraph(2).is_none(),
        "nested text keeps no paragraph"
    );
}

#[test]
fn bare_raw_text_in_a_box_is_its_own_paragraph() {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    apply(
        &mut tree,
        r#"[
        {"op":"createNode","id":1,"kind":"box"},
        {"op":"createNode","id":2,"kind":"rawText"},
        {"op":"setText","id":2,"text":"bare"},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    tree.compute_layout(VIEWPORT).unwrap();
    assert!(tree.is_paragraph_root(2));
    assert_eq!(tree.layout_child_count(1), 1);
    assert!(tree.layout_rect(2).is_some());
    assert_eq!(tree.paragraph(2).unwrap().text(), "bare");
}

// ---- 3.2 dirty paragraph tracking ----

/// box#1 > text#2 > [raw#3 "a", text#4 > raw#5 "b"], laid out and clean.
fn clean_nested_tree() -> SceneTree {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    apply(
        &mut tree,
        r#"[
        {"op":"createNode","id":1,"kind":"box"},
        {"op":"createNode","id":2,"kind":"text"},
        {"op":"createNode","id":3,"kind":"rawText"},
        {"op":"setText","id":3,"text":"a"},
        {"op":"createNode","id":4,"kind":"text"},
        {"op":"createNode","id":5,"kind":"rawText"},
        {"op":"setText","id":5,"text":"b"},
        {"op":"appendChild","parent":4,"child":5},
        {"op":"appendChild","parent":2,"child":3},
        {"op":"appendChild","parent":2,"child":4},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    tree.compute_layout(VIEWPORT).unwrap();
    assert!(tree.dirty_paragraphs().is_empty());
    tree
}

fn dirty_after(json: &str) -> Vec<u32> {
    let mut tree = clean_nested_tree();
    apply(&mut tree, json);
    let mut dirty: Vec<u32> = tree.dirty_paragraphs().iter().copied().collect();
    dirty.sort_unstable();
    dirty
}

#[test]
fn set_text_marks_its_paragraph() {
    assert_eq!(dirty_after(r#"[{"op":"setText","id":5,"text":"c"}]"#), [2]);
}

#[test]
fn insert_inside_marks_its_paragraph() {
    assert_eq!(
        dirty_after(
            r#"[{"op":"createNode","id":9,"kind":"rawText"},
                {"op":"insertBefore","parent":2,"child":9,"before":4}]"#
        ),
        [2]
    );
}

#[test]
fn move_inside_marks_its_paragraph() {
    assert_eq!(
        dirty_after(r#"[{"op":"insertBefore","parent":2,"child":4,"before":3}]"#),
        [2]
    );
}

#[test]
fn remove_inside_marks_its_paragraph() {
    assert_eq!(
        dirty_after(r#"[{"op":"removeChild","parent":4,"child":5}]"#),
        [2]
    );
}

#[test]
fn shaping_update_on_root_inside_and_ancestor_marks_it() {
    for id in [2, 4, 1] {
        assert_eq!(
            dirty_after(&format!(
                r#"[{{"op":"updateProps","id":{id},"props":{{"style":{{"fontSize":20}}}}}}]"#
            )),
            [2],
            "fontSize on #{id}"
        );
    }
}

#[test]
fn paint_only_updates_do_not_reshape() {
    let json = r##"[
        {"op":"updateProps","id":2,"props":{"style":{"color":"#ff0000","textAlign":"center","opacity":0.5}}},
        {"op":"updateProps","id":1,"props":{"style":{"color":"#00ff00"}}}
    ]"##;
    let mut tree = clean_nested_tree();
    let builds = tree.text_builds();
    apply(&mut tree, json);
    assert!(tree.dirty_paragraphs().is_empty());
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(tree.text_builds(), builds);
}

// ---- 4.1 building paragraphs ----

#[test]
fn builds_nested_spans_with_resolved_styles() {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    apply(
        &mut tree,
        r#"[
        {"op":"createNode","id":1,"kind":"text"},
        {"op":"createNode","id":2,"kind":"rawText"},
        {"op":"setText","id":2,"text":"Hello "},
        {"op":"createNode","id":3,"kind":"text","props":{"style":{"fontWeight":"bold"}}},
        {"op":"createNode","id":4,"kind":"rawText"},
        {"op":"setText","id":4,"text":"world"},
        {"op":"createNode","id":5,"kind":"rawText"},
        {"op":"setText","id":5,"text":"!"},
        {"op":"appendChild","parent":3,"child":4},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":1,"child":3},
        {"op":"appendChild","parent":1,"child":5},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    let source = tree.paragraph_source(1);
    assert_eq!(source.text, "Hello world!");
    assert_eq!(source.span_nodes, [1, 3], "root span + the bold span");
    assert_eq!(source.spans.len(), 1);
    assert_eq!(source.spans[0].0, 6..11);
    assert_eq!(source.spans[0].1.font_weight, 700);
    let root = &source.root_style;
    assert_eq!(root.font_size, DEFAULT_FONT_SIZE);
    assert_eq!(root.font_weight, DEFAULT_FONT_WEIGHT);
    assert_eq!(root.font_family, DEFAULT_FONT_FAMILY);
    assert_eq!(
        (root.font_size, root.font_weight, root.font_family.as_str()),
        (16.0, 400, "system-ui")
    );

    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(tree.paragraph(1).unwrap().text(), "Hello world!");
}

#[test]
fn destroying_the_root_drops_its_paragraph() {
    let mut tree = paragraph_tree(FontSource::Empty, "", "", "gone");
    assert!(tree.paragraph(2).is_some());
    apply(&mut tree, r#"[{"op":"removeChild","parent":1,"child":2}]"#);
    assert!(tree.paragraph(2).is_none());
}

// ---- 4.2 measurement ----

#[test]
fn longer_text_measures_wider() {
    if !fonts_available() {
        return;
    }
    let short = width_of(&text_tree("", "Clicks"));
    let long = width_of(&text_tree("", "Clicks: 12345"));
    assert!(long > short && short > 0.0, "{short} vs {long}");
}

#[test]
fn narrow_container_wraps_into_two_lines() {
    if !fonts_available() {
        return;
    }
    let word = width_of(&text_tree("", "hello"));
    let tree = paragraph_tree(
        FontSource::System,
        &format!(r#""width":{}"#, (word * 1.5).ceil()),
        r#""flexShrink":1"#,
        "hello world",
    );
    assert_eq!(tree.paragraph(2).unwrap().line_count(), 2);
}

#[test]
fn newline_forces_a_line_break() {
    if !fonts_available() {
        return;
    }
    assert_eq!(
        text_tree("", "one\ntwo").paragraph(2).unwrap().line_count(),
        2
    );
}

#[test]
fn padding_adds_to_both_dimensions() {
    if !fonts_available() {
        return;
    }
    let plain = text_tree("", "pad").layout_rect(2).unwrap();
    let padded = text_tree(r#""padding":8"#, "pad").layout_rect(2).unwrap();
    assert!(
        (padded.width - plain.width - 16.0).abs() < 1.0,
        "{plain:?} {padded:?}"
    );
    assert!(
        (padded.height - plain.height - 16.0).abs() < 1.0,
        "{plain:?} {padded:?}"
    );
}

#[test]
fn resize_rebreaks_without_reshaping() {
    if !fonts_available() {
        return;
    }
    let mut tree = paragraph_tree(
        FontSource::System,
        r#""flexShrink":1"#,
        r#""flexShrink":1"#,
        "the quick brown fox jumps over the lazy dog",
    );
    let builds = tree.text_builds();
    assert_eq!(tree.paragraph(2).unwrap().line_count(), 1);
    tree.compute_layout(Viewport {
        width: 80.0,
        height: 600.0,
    })
    .unwrap();
    assert!(tree.paragraph(2).unwrap().line_count() > 1);
    assert_eq!(tree.text_builds(), builds);
}

// ---- 4.3 style mapping ----

#[test]
fn line_height_sets_single_line_height() {
    if !fonts_available() {
        return;
    }
    let tree = text_tree(r#""lineHeight":30"#, "tall");
    assert_eq!(tree.layout_rect(2).unwrap().height, 30.0);
}

#[test]
fn letter_spacing_widens_text() {
    if !fonts_available() {
        return;
    }
    let plain = width_of(&text_tree("", "abcde"));
    let spaced = width_of(&text_tree(r#""letterSpacing":2"#, "abcde"));
    let delta = spaced - plain;
    assert!((8.0..=12.0).contains(&delta), "delta {delta}");
}

#[test]
fn center_alignment_centers_a_short_line() {
    if !fonts_available() {
        return;
    }
    let tree = paragraph_tree(
        FontSource::System,
        r#""width":400"#,
        r#""flexGrow":1,"textAlign":"center""#,
        "hi",
    );
    let paragraph = tree.paragraph(2).unwrap();
    let line = paragraph.layout.lines().next().unwrap();
    let offset = line.metrics().offset;
    let expected = (400.0 - line.metrics().advance) / 2.0;
    assert!(
        (offset - expected).abs() < 1.0,
        "offset {offset}, expected {expected}"
    );
}

#[test]
fn unknown_family_falls_back_to_generic() {
    let tree = text_tree(r#""fontFamily":"NotInstalled, monospace""#, "code");
    assert!(tree.paragraph(2).is_some());
}

// ---- 4.4 no fonts / 5.1 painting ----

#[test]
fn layout_and_paint_without_fonts() {
    let mut tree = paragraph_tree(FontSource::Empty, "", r#""padding":4"#, "no fonts here");
    let rect = tree.layout_rect(2).unwrap();
    assert!(rect.height >= 8.0, "{rect:?}");
    let mut scene = Scene::new();
    tree.paint(&mut scene, 2.0);
}

#[test]
fn paint_encodes_glyphs() {
    if !fonts_available() {
        return;
    }
    let mut tree = text_tree(r##""color":"#112233""##, "Electrust");
    let mut scene = Scene::new();
    tree.paint(&mut scene, 1.0);
    // Glyph outlines are resolved at render time, so runs live in the resources.
    assert!(
        !scene.encoding().resources.glyph_runs.is_empty(),
        "expected at least one glyph run"
    );
}

/// Box #1 (`box_style`) > paragraph #2 > ["Hello " #3, span #4 (`span_style`) > "world" #5].
fn span_tree(source: FontSource, box_style: &str, span_style: &str) -> SceneTree {
    let mut tree = SceneTree::with_font_source(source);
    apply(
        &mut tree,
        &format!(
            r##"[
            {{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"flexDirection":"row","alignItems":"flex-start"{box_style}}}}}}},
            {{"op":"createNode","id":2,"kind":"text","props":{{"style":{{"color":"#112233"}}}}}},
            {{"op":"createNode","id":3,"kind":"rawText"}},
            {{"op":"setText","id":3,"text":"Hello "}},
            {{"op":"createNode","id":4,"kind":"text","props":{{"style":{{{span_style}}}}}}},
            {{"op":"createNode","id":5,"kind":"rawText"}},
            {{"op":"setText","id":5,"text":"world"}},
            {{"op":"appendChild","parent":4,"child":5}},
            {{"op":"appendChild","parent":2,"child":3}},
            {{"op":"appendChild","parent":2,"child":4}},
            {{"op":"appendChild","parent":1,"child":2}},
            {{"op":"appendChild","parent":0,"child":1}}
        ]"##
        ),
    );
    tree.compute_layout(VIEWPORT).unwrap();
    tree
}

#[test]
fn inline_opacity_stops_at_the_paragraph_root() {
    let tree = span_tree(FontSource::Empty, r#","opacity":0.5"#, r#""opacity":0.5"#);
    // The box (#1) and the root (#2) are faded by layers, not by glyph color.
    assert_eq!(tree.inline_opacity(2, 2), 1.0);
    assert_eq!(tree.inline_opacity(4, 2), 0.5);
}

#[test]
fn paragraph_under_translucent_box_draws_full_alpha_glyphs_in_a_layer() {
    if !fonts_available() {
        return;
    }
    let draws = paint(&mut span_tree(FontSource::System, r#","opacity":0.5"#, ""));
    assert_eq!(draws.first(), Some(&Draw::BeginLayer { alpha: 0.5 }));
    assert_eq!(draws.last(), Some(&Draw::EndLayer));
    let glyph_alphas: Vec<u8> = draws
        .iter()
        .filter_map(|d| match d {
            Draw::Color { alpha } => Some(*alpha),
            _ => None,
        })
        .collect();
    assert!(!glyph_alphas.is_empty());
    assert!(glyph_alphas.iter().all(|a| *a == 255), "{glyph_alphas:?}");
}

#[test]
fn translucent_inline_span_fades_only_its_glyphs() {
    if !fonts_available() {
        return;
    }
    let draws = paint(&mut span_tree(FontSource::System, "", r#""opacity":0.5"#));
    assert!(
        !draws.iter().any(|d| matches!(d, Draw::BeginLayer { .. })),
        "inline spans never open layers: {draws:?}"
    );
    let alphas: Vec<u8> = draws
        .iter()
        .filter_map(|d| match d {
            Draw::Color { alpha } => Some(*alpha),
            _ => None,
        })
        .collect();
    // "Hello " at full alpha, then "world" at half.
    assert_eq!(alphas.first(), Some(&255), "{alphas:?}");
    assert_eq!(alphas.last(), Some(&128), "{alphas:?}");
}

#[test]
fn set_text_on_inline_run_updates_paragraph() {
    let mut tree = paragraph_tree(FontSource::Empty, "", "", "Clicks: 0");
    let cmd = UiCommand::SetText {
        id: 3,
        text: "Clicks: 3".into(),
    };
    tree.apply_batch(&[cmd]);
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(tree.paragraph(2).unwrap().text(), "Clicks: 3");
}

#[test]
fn clipping_paragraph_draws_its_glyphs_inside_a_clip() {
    if !fonts_available() {
        return;
    }
    // A long word overflows the 20px-wide paragraph.
    let mut tree = paragraph_tree(
        FontSource::System,
        "",
        r#""width":20,"overflow":"hidden""#,
        "Supercalifragilistic",
    );
    let draws = paint(&mut tree);
    assert_eq!(draws.first(), Some(&Draw::BeginClip), "{draws:?}");
    assert_eq!(draws.last(), Some(&Draw::EndLayer), "{draws:?}");
    assert!(
        draws[1..draws.len() - 1]
            .iter()
            .all(|d| matches!(d, Draw::Color { .. })),
        "glyph runs sit inside the clip: {draws:?}"
    );
}

#[test]
fn hidden_nested_text_drops_its_runs() {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    apply(
        &mut tree,
        r#"[
        {"op":"createNode","id":1,"kind":"text"},
        {"op":"createNode","id":2,"kind":"rawText"},
        {"op":"setText","id":2,"text":"Hello "},
        {"op":"createNode","id":3,"kind":"text","props":{"style":{"display":"none"}}},
        {"op":"createNode","id":4,"kind":"rawText"},
        {"op":"setText","id":4,"text":"cruel "},
        {"op":"createNode","id":5,"kind":"rawText"},
        {"op":"setText","id":5,"text":"world"},
        {"op":"appendChild","parent":3,"child":4},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":1,"child":3},
        {"op":"appendChild","parent":1,"child":5},
        {"op":"appendChild","parent":0,"child":1}
    ]"#,
    );
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(tree.paragraph(1).unwrap().text(), "Hello world");

    // Showing the span again rebuilds the paragraph with its runs.
    apply(
        &mut tree,
        r#"[{"op":"updateProps","id":3,"props":{"style":{}}}]"#,
    );
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(tree.paragraph(1).unwrap().text(), "Hello cruel world");
}

// ---- layout matches measurement (Phase 3 exit criterion) ----

/// Text #2 (run #3) in a column #1 of `width` px, measured with the Inter fixture so
/// the metrics are the same on every OS.
fn inter_tree(width: f32, content: &str) -> SceneTree {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    let face = core_protocol::FontFace {
        family: "Inter".to_owned(),
        src: "fonts/test.ttf".to_owned(),
        weight: None,
        style: None,
    };
    let font = include_bytes!("../testdata/fonts/InterSubset-Regular.ttf");
    tree.register_font(&crate::FontData::new(font.to_vec()), &face)
        .unwrap();
    let content = serde_json::to_string(content).unwrap();
    apply(
        &mut tree,
        &format!(
            r#"[
            {{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"width":{width},"alignItems":"flex-start"}}}}}},
            {{"op":"createNode","id":2,"kind":"text","props":{{"style":{{"fontFamily":"Inter","fontSize":16}}}}}},
            {{"op":"createNode","id":3,"kind":"rawText"}},
            {{"op":"setText","id":3,"text":{content}}},
            {{"op":"appendChild","parent":2,"child":3}},
            {{"op":"appendChild","parent":1,"child":2}},
            {{"op":"appendChild","parent":0,"child":1}}
        ]"#
        ),
    );
    tree.compute_layout(VIEWPORT).unwrap();
    tree
}

/// The box Taffy gives the paragraph is the size parley measured, rounded up to whole
/// logical px (so breaking again at the box width keeps the same lines), and every
/// line parley broke fits inside it.
fn assert_layout_matches_measurement(tree: &SceneTree) {
    let paragraph = tree.paragraph(2).unwrap();
    let rect = tree.content_rect(2).unwrap();
    assert!(paragraph.width() > 0.0, "the fixture produced no glyphs");
    assert_eq!(
        rect.width,
        paragraph.width().ceil(),
        "box width {} vs measured {}",
        rect.width,
        paragraph.width()
    );
    assert_eq!(
        rect.height,
        paragraph.height().ceil(),
        "box height {} vs measured {}",
        rect.height,
        paragraph.height()
    );
    for line in paragraph.layout.lines() {
        let metrics = line.metrics();
        // Trailing whitespace hangs past the line end, as in CSS; it draws nothing.
        let inked = metrics.advance - metrics.hanging_advance;
        assert!(
            metrics.offset + inked <= rect.width + 0.01,
            "a line ({} + {inked}) overflows the box ({})",
            metrics.offset,
            rect.width
        );
        assert!(metrics.block_max_coord <= rect.height + 0.01);
    }
}

#[test]
fn counter_label_box_matches_its_measurement() {
    for clicks in ["Clicks: 0", "Clicks: 7", "Clicks: 12345"] {
        let tree = inter_tree(400.0, clicks);
        assert_eq!(tree.paragraph(2).unwrap().line_count(), 1, "{clicks}");
        assert_layout_matches_measurement(&tree);
    }
}

#[test]
fn wrapped_paragraph_box_matches_its_measurement() {
    let tree = inter_tree(120.0, "Clicks: 12345 and some more words to wrap");
    assert!(tree.paragraph(2).unwrap().line_count() > 1);
    assert!(tree.content_rect(2).unwrap().width <= 120.0);
    assert_layout_matches_measurement(&tree);
}
