//! International text: base direction, bidi reordering, `lang`, emoji and script
//! fallback, CJK line breaking.
//!
//! Direction and bidi tests use the Inter fixture with no system fonts: bidi analysis
//! does not need glyph coverage. Tests about fallback need system fonts (emoji, Arabic,
//! CJK); they check that a covering font is installed first and skip with a message
//! when it is not.

use core_protocol::{FontFace, UiBatch};
use parley::{Layout, PositionedLayoutItem};
use vello::low_level::vello_encoding::DrawTag;

use crate::layout::Viewport;
use crate::text::FontSource;
use crate::{FontData, SceneTree};

const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
};

const REGULAR: &[u8] = include_bytes!("../testdata/fonts/InterSubset-Regular.ttf");

fn inter_tree() -> SceneTree {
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

fn system_tree() -> SceneTree {
    SceneTree::with_font_source(FontSource::System)
}

/// System fonts plus the Inter fixture, which has no emoji: an emoji in an `Inter` span
/// always falls back. The default family cannot be used for that, because some system
/// text fonts (DejaVu Sans on Linux) have monochrome outlines for emoji and, being
/// listed first, keep them.
fn system_tree_with_inter() -> SceneTree {
    let mut tree = system_tree();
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

/// The installed emoji font (the `emoji` generic family) and the glyphs it shapes
/// `text` with.
fn emoji_font_for(text: &str) -> (FontKey, Vec<u32>) {
    let mut tree = system_tree();
    paragraph(&mut tree, "", r#","fontFamily":"emoji""#, text);
    let (font, glyphs, _) = cluster_at(layout(&tree), 0).expect("emoji cluster");
    (font, glyphs)
}

fn apply(tree: &mut SceneTree, json: &str) {
    let batch: UiBatch = serde_json::from_str(json).unwrap();
    let errors = tree.apply_batch(&batch);
    assert!(errors.is_empty(), "{errors:?}");
}

/// Box #1 (`box_style`, 300 px wide) on the root, holding paragraph #2 (`text_style`)
/// with run #3, plus `extra` commands.
fn paragraph(tree: &mut SceneTree, box_style: &str, text_style: &str, content: &str) {
    let content = serde_json::to_string(content).unwrap();
    apply(
        tree,
        &format!(
            r#"[{{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"width":300,"alignItems":"stretch"{box_style}}}}}}},
                {{"op":"createNode","id":2,"kind":"text","props":{{"style":{{"fontSize":16{text_style}}}}}}},
                {{"op":"createNode","id":3,"kind":"rawText"}},
                {{"op":"setText","id":3,"text":{content}}},
                {{"op":"appendChild","parent":2,"child":3}},
                {{"op":"appendChild","parent":1,"child":2}},
                {{"op":"appendChild","parent":0,"child":1}}]"#
        ),
    );
    tree.compute_layout(VIEWPORT).unwrap();
}

fn layout(tree: &SceneTree) -> &Layout<u32> {
    &tree.paragraph(2).expect("paragraph #2").layout
}

/// Text of each run of line `index`, in visual (left-to-right) order, with its direction.
fn visual_runs<'a>(tree: &'a SceneTree, text: &'a str, index: usize) -> Vec<(&'a str, bool)> {
    let line = layout(tree).get(index).expect("line");
    line.runs()
        .map(|run| (text[run.text_range()].trim(), run.is_rtl()))
        .filter(|(t, _)| !t.is_empty())
        .collect()
}

/// (left edge, right edge) of the glyphs of line `index`, relative to the content box.
fn line_extent(tree: &SceneTree, index: usize) -> (f32, f32) {
    let line = layout(tree).get(index).expect("line");
    let mut left = f32::MAX;
    let mut right = f32::MIN;
    for item in line.items() {
        if let PositionedLayoutItem::GlyphRun(run) = item {
            left = left.min(run.offset());
            right = right.max(run.offset() + run.advance());
        }
    }
    (left, right)
}

// ---- base direction ----

#[test]
fn auto_with_hebrew_first() {
    let mut tree = inter_tree();
    paragraph(&mut tree, "", r#","fontFamily":"Inter""#, "שלום world");
    assert!(layout(&tree).is_rtl());
}

#[test]
fn auto_without_strong_characters_is_left_to_right() {
    let mut tree = inter_tree();
    paragraph(&mut tree, "", r#","fontFamily":"Inter""#, "123 ...");
    assert!(!layout(&tree).is_rtl());
}

#[test]
fn explicit_direction_wins() {
    let mut tree = inter_tree();
    paragraph(
        &mut tree,
        "",
        r#","fontFamily":"Inter","direction":"ltr""#,
        "שלום world",
    );
    assert!(!layout(&tree).is_rtl());
}

#[test]
fn direction_from_a_container() {
    let mut tree = inter_tree();
    paragraph(
        &mut tree,
        r#","direction":"rtl""#,
        r#","fontFamily":"Inter""#,
        "hello",
    );
    assert!(layout(&tree).is_rtl());
}

#[test]
fn direction_change_on_an_ancestor_reshapes() {
    let mut tree = inter_tree();
    paragraph(&mut tree, "", r#","fontFamily":"Inter""#, "hello");
    assert!(!layout(&tree).is_rtl());
    apply(
        &mut tree,
        r#"[{"op":"updateProps","id":1,"props":{"style":{"width":300,"alignItems":"stretch","direction":"rtl"},"listeners":[]}}]"#,
    );
    assert!(tree.dirty_paragraphs().contains(&2));
    tree.compute_layout(VIEWPORT).unwrap();
    assert!(layout(&tree).is_rtl());
}

// ---- alignment follows the base direction ----

#[test]
fn start_in_a_right_to_left_paragraph() {
    let mut tree = inter_tree();
    paragraph(
        &mut tree,
        "",
        r#","fontFamily":"Inter","direction":"rtl","textAlign":"start""#,
        "Hello",
    );
    let (left, right) = line_extent(&tree, 0);
    assert!(left > 100.0, "line starts at {left}");
    assert!((right - 300.0).abs() < 0.5, "line ends at {right}");
}

#[test]
fn left_stays_left() {
    let mut tree = inter_tree();
    paragraph(
        &mut tree,
        "",
        r#","fontFamily":"Inter","direction":"rtl","textAlign":"left""#,
        "Hello",
    );
    let (left, _) = line_extent(&tree, 0);
    assert!(left.abs() < 0.5, "line starts at {left}");
}

#[test]
fn end_in_a_left_to_right_paragraph_is_right() {
    let mut tree = inter_tree();
    paragraph(
        &mut tree,
        "",
        r#","fontFamily":"Inter","textAlign":"end""#,
        "Hello",
    );
    let (_, right) = line_extent(&tree, 0);
    assert!((right - 300.0).abs() < 0.5, "line ends at {right}");
}

// ---- bidi reordering ----

#[test]
fn hebrew_word_in_an_english_sentence() {
    let mut tree = inter_tree();
    let text = "say שלום now";
    paragraph(&mut tree, "", r#","fontFamily":"Inter""#, text);
    assert!(!layout(&tree).is_rtl());
    assert_eq!(
        visual_runs(&tree, text, 0),
        [("say", false), ("שלום", true), ("now", false)]
    );
}

#[test]
fn numbers_in_arabic_text() {
    let mut tree = inter_tree();
    let text = "مرحبا 123 عالم";
    paragraph(
        &mut tree,
        "",
        r#","fontFamily":"Inter","direction":"rtl""#,
        text,
    );
    // Right-to-left line: the last logical word is leftmost; the digits stay a
    // left-to-right run between the two words.
    assert_eq!(
        visual_runs(&tree, text, 0),
        [("عالم", true), ("123", false), ("مرحبا", true)]
    );
}

// ---- lang ----

#[test]
fn language_on_a_span() {
    let mut tree = inter_tree();
    apply(
        &mut tree,
        r#"[{"op":"createNode","id":1,"kind":"text","props":{"style":{"fontFamily":"Inter"}}},
            {"op":"createNode","id":2,"kind":"rawText"},
            {"op":"setText","id":2,"text":"Hi "},
            {"op":"createNode","id":3,"kind":"text","props":{"style":{"lang":"ja"}}},
            {"op":"createNode","id":4,"kind":"rawText"},
            {"op":"setText","id":4,"text":"日本"},
            {"op":"appendChild","parent":3,"child":4},
            {"op":"appendChild","parent":1,"child":2},
            {"op":"appendChild","parent":1,"child":3},
            {"op":"appendChild","parent":0,"child":1}]"#,
    );
    let source = tree.paragraph_source(1);
    assert_eq!(source.root_style.lang, None);
    assert_eq!(source.spans.len(), 1);
    let (range, style) = &source.spans[0];
    assert_eq!(&source.text[range.clone()], "日本");
    assert_eq!(style.lang.as_deref(), Some("ja"));
}

#[test]
fn language_is_inherited() {
    let mut tree = inter_tree();
    paragraph(
        &mut tree,
        r#","lang":"ar""#,
        r#","fontFamily":"Inter""#,
        "x",
    );
    assert_eq!(
        tree.paragraph_source(2).root_style.lang.as_deref(),
        Some("ar")
    );
}

#[test]
fn language_change_reshapes() {
    let mut tree = inter_tree();
    paragraph(&mut tree, "", r#","fontFamily":"Inter""#, "hello");
    let builds = tree.text_builds();
    apply(
        &mut tree,
        r#"[{"op":"updateProps","id":2,"props":{"style":{"fontSize":16,"fontFamily":"Inter","lang":"de"},"listeners":[]}}]"#,
    );
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(tree.text_builds(), builds + 1);
}

#[test]
fn tags_parley_cannot_keep_are_ignored() {
    // Structurally valid, but parley's language type has no room for the variant: the
    // paragraph is still shaped, with the language prefix.
    let mut tree = inter_tree();
    paragraph(
        &mut tree,
        "",
        r#","fontFamily":"Inter","lang":"sl-rozaj-biske-1994""#,
        "hello",
    );
    assert_eq!(layout(&tree).len(), 1);
}

// ---- fallback (system fonts) ----

/// Identifies a font face across trees (blob ids are per load): file length, face index
/// and a hash of the file's first bytes.
type FontKey = (usize, u32, u64);

/// The font and glyph ids of the cluster that starts at byte `at`, and its length.
fn cluster_at(layout: &Layout<u32>, at: usize) -> Option<(FontKey, Vec<u32>, usize)> {
    for line in layout.lines() {
        for run in line.runs() {
            for cluster in run.clusters() {
                if cluster.text_range().start == at {
                    let glyphs = cluster.glyphs().map(|g| g.id).collect();
                    return Some((font_key(run.font()), glyphs, cluster.text_range().len()));
                }
            }
        }
    }
    None
}

fn font_key(font: &vello::peniko::FontData) -> FontKey {
    use std::hash::{Hash, Hasher};
    let bytes = font.data.data();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes[..bytes.len().min(4096)].hash(&mut hasher);
    (bytes.len(), font.index, hasher.finish())
}

/// Shapes `text` alone with system fonts and returns whether the system has a font that
/// covers its first character. Prints a skip message when it does not.
fn covered(text: &str, style: &str, what: &str) -> bool {
    let mut tree = system_tree();
    paragraph(&mut tree, "", style, text);
    let ok =
        cluster_at(layout(&tree), 0).is_some_and(|(_, glyphs, _)| glyphs.iter().all(|&g| g != 0));
    if !ok {
        eprintln!("skipped: no installed font covers {what}");
    }
    ok
}

#[test]
fn family_emoji() {
    let family = "👩\u{200d}👩\u{200d}👧";
    if !covered(family, r#","fontFamily":"emoji""#, "emoji") {
        return;
    }
    // Some emoji fonts (older Segoe UI Emoji on Windows Server) lack this sequence.
    let (emoji_font, emoji_glyphs) = emoji_font_for(family);
    if emoji_glyphs.len() != 1 {
        eprintln!("skipped: the installed emoji font does not join {family}");
        return;
    }
    let mut tree = system_tree();
    let text = format!("a{family}b");
    paragraph(&mut tree, "", "", &text);
    let (_, glyphs, len) = cluster_at(layout(&tree), 1).expect("emoji cluster");
    assert_eq!(len, family.len(), "the whole sequence is one cluster");
    assert_eq!(glyphs.len(), 1, "{glyphs:?}");
    assert_ne!(glyphs[0], 0);
    let (font, ..) = cluster_at(layout(&tree), 1).unwrap();
    assert_eq!(font, emoji_font, "shaped with the emoji font");
}

#[test]
fn emoji_as_a_named_family() {
    if !covered("😀", "", "emoji") {
        return;
    }
    // Fallback from a family without emoji reaches the same font as naming `emoji`.
    let mut fallback = system_tree_with_inter();
    paragraph(&mut fallback, "", r#","fontFamily":"Inter""#, "😀");
    let (font, ..) = cluster_at(layout(&fallback), 0).unwrap();
    assert_eq!(font, emoji_font_for("😀").0);
}

#[test]
fn emoji_in_a_latin_family() {
    if !covered("👍🏽", "", "emoji") {
        return;
    }
    // Inter from the fixture, system fonts for fallback.
    let mut tree = system_tree_with_inter();
    let text = "ok 👍🏽";
    paragraph(&mut tree, "", r#","fontFamily":"Inter""#, text);
    let (inter, ..) = cluster_at(layout(&tree), 0).unwrap();
    let (emoji_font, glyphs, len) = cluster_at(layout(&tree), 3).unwrap();
    assert_eq!(len, "👍🏽".len());
    assert_ne!(emoji_font, inter);
    assert!(glyphs.iter().all(|&g| g != 0), "{glyphs:?}");
}

#[test]
fn arabic_in_a_latin_family() {
    let style = r#","fontFamily":"monospace""#;
    if !covered("س", style, "Arabic") {
        return;
    }
    let mut tree = system_tree();
    paragraph(&mut tree, "", style, "a سلام");
    let (_, joined, _) = cluster_at(layout(&tree), 2).unwrap();
    assert!(joined.iter().all(|&g| g != 0), "{joined:?}");
    // `س` alone takes its isolated form; at the start of a word, its initial form.
    let mut alone = system_tree();
    paragraph(&mut alone, "", style, "س");
    let (_, isolated, _) = cluster_at(layout(&alone), 0).unwrap();
    assert_ne!(joined, isolated, "contextual forms are applied");
}

#[test]
fn japanese_and_chinese_forms() {
    // U+76F4 has different preferred forms in Japanese and Chinese fonts.
    let han = "直";
    let font = |lang: &str| {
        let mut tree = system_tree();
        paragraph(&mut tree, "", &format!(r#","lang":"{lang}""#), han);
        cluster_at(layout(&tree), 0).filter(|(_, glyphs, _)| glyphs.iter().all(|&g| g != 0))
    };
    let (Some((ja, ..)), Some((zh, ..))) = (font("ja"), font("zh-Hans")) else {
        eprintln!("skipped: no installed font covers Han ideographs");
        return;
    };
    // macOS always ships separate Japanese and Chinese fonts (Hiragino, PingFang); other
    // systems may have a single CJK font for both.
    if ja == zh && !cfg!(target_os = "macos") {
        eprintln!("skipped: the system has one font for both Japanese and Chinese");
        return;
    }
    assert_ne!(ja, zh);
}

#[test]
fn arrow_in_a_latin_family_stays_in_that_family() {
    if !covered("😀", "", "emoji") {
        return;
    }
    let (emoji_font, _) = emoji_font_for("😀");
    let mut tree = system_tree();
    paragraph(&mut tree, "", "", "a→b");
    let (latin, ..) = cluster_at(layout(&tree), 0).unwrap();
    let (arrow, glyphs, _) = cluster_at(layout(&tree), 1).unwrap();
    assert!(!glyphs.contains(&0), "{glyphs:?}");
    // `→` has text presentation: the implicit `emoji` family must not take it over.
    assert_ne!(arrow, emoji_font);
    assert_eq!(arrow, latin);
}

// ---- CJK line breaking ----

#[test]
fn japanese_sentence_in_a_narrow_box() {
    let text = "これは日本語の文章です。「例」と書きます。改行は文字の間で起きます。";
    if !covered("こ", "", "Japanese") {
        return;
    }
    let mut tree = system_tree();
    paragraph(&mut tree, "", "", text);
    let max = tree.paragraph(2).unwrap().content_widths().1;
    assert!(max > 120.0, "max-content width {max}");
    apply(
        &mut tree,
        r#"[{"op":"updateProps","id":1,"props":{"style":{"width":120,"alignItems":"stretch"},"listeners":[]}}]"#,
    );
    tree.compute_layout(VIEWPORT).unwrap();
    let layout = layout(&tree);
    assert!(layout.len() > 2, "{} lines", layout.len());
    for line in layout.lines() {
        let first = text[line.text_range()].chars().next().unwrap();
        assert!(
            !matches!(first, '。' | '」'),
            "a line starts with {first:?}"
        );
    }
}

// ---- color glyphs (paint) ----

/// A white paragraph #2 reading `before`, then span #4 (`span_style`) reading `inner`.
fn paragraph_with_span(tree: &mut SceneTree, span_style: &str, before: &str, inner: &str) {
    let before = serde_json::to_string(before).unwrap();
    let inner = serde_json::to_string(inner).unwrap();
    apply(
        tree,
        &format!(
            r##"[{{"op":"createNode","id":2,"kind":"text","props":{{"style":{{"color":"#ffffff"}}}}}},
                {{"op":"createNode","id":3,"kind":"rawText"}},
                {{"op":"setText","id":3,"text":{before}}},
                {{"op":"createNode","id":4,"kind":"text","props":{{"style":{{{span_style}}}}}}},
                {{"op":"createNode","id":5,"kind":"rawText"}},
                {{"op":"setText","id":5,"text":{inner}}},
                {{"op":"appendChild","parent":4,"child":5}},
                {{"op":"appendChild","parent":2,"child":3}},
                {{"op":"appendChild","parent":2,"child":4}},
                {{"op":"appendChild","parent":0,"child":2}}]"##
        ),
    );
    tree.compute_layout(VIEWPORT).unwrap();
}

fn painted(tree: &mut SceneTree) -> vello::Scene {
    let mut scene = vello::Scene::new();
    tree.paint(&mut scene, 1.0);
    scene
}

/// (draw tag, first data word) of every draw in the scene.
fn draws(scene: &vello::Scene) -> Vec<(DrawTag, Option<u32>)> {
    let encoding = scene.encoding();
    let mut data = encoding.draw_data.iter();
    encoding
        .draw_tags
        .iter()
        .map(|tag| {
            let words = (tag.0 >> 2) & 0x7;
            let words: Vec<u32> = (0..words)
                .map(|_| *data.next().expect("draw data"))
                .collect();
            (*tag, words.first().copied())
        })
        .collect()
}

fn begin_clips(scene: &vello::Scene) -> usize {
    scene
        .encoding()
        .draw_tags
        .iter()
        .filter(|tag| **tag == DrawTag::BEGIN_CLIP)
        .count()
}

const WHITE: u32 = 0xffff_ffff;

#[test]
fn emoji_next_to_colored_text() {
    if !covered("✅", "", "emoji") {
        return;
    }
    let mut tree = system_tree();
    paragraph_with_span(&mut tree, "", "Done ", "✅");
    let scene = painted(&mut tree);
    // `Done` is an outline glyph run with the white brush.
    assert!(!scene.encoding().resources.glyph_runs.is_empty());
    // The check mark is drawn in the emoji font's own colors: images (bitmap emoji) or
    // fills that are not the paragraph's white.
    let own_colors = draws(&scene).iter().any(|(tag, first)| match *tag {
        DrawTag::IMAGE | DrawTag::LINEAR_GRADIENT | DrawTag::RADIAL_GRADIENT => true,
        DrawTag::SWEEP_GRADIENT => true,
        DrawTag::COLOR => *first != Some(WHITE),
        _ => false,
    });
    let tags: Vec<u32> = draws(&scene).iter().map(|(tag, _)| tag.0).collect();
    assert!(own_colors, "draw tags {tags:x?}");
}

#[test]
fn faded_emoji_span() {
    if !covered("😀", "", "emoji") {
        return;
    }
    // In an `Inter` span the emoji falls back to the color emoji font.
    let clips = |span_style: &str| {
        let mut tree = system_tree_with_inter();
        let span_style = format!(r#""fontFamily":"Inter"{span_style}"#);
        paragraph_with_span(&mut tree, &span_style, "a ", "😀");
        begin_clips(&painted(&mut tree))
    };
    assert_eq!(
        clips(r#","opacity":0.5"#),
        clips("") + 1,
        "one layer for the faded run"
    );
}

#[test]
fn faded_outline_span_uses_brush_alpha() {
    let mut tree = inter_tree();
    apply(
        &mut tree,
        r#"[{"op":"updateProps","id":0,"props":{"style":{"fontFamily":"Inter"},"listeners":[]}}]"#,
    );
    paragraph_with_span(&mut tree, r#""opacity":0.5"#, "a ", "b");
    let scene = painted(&mut tree);
    assert_eq!(begin_clips(&scene), 0, "no layer for outline glyphs");
}
