//! Bundled (registered) font tests. They use the Inter subsets in `testdata/fonts`, so
//! most of them need no system fonts and run the same on every OS.

use core_protocol::{FontFace, FontStyle, FontWeight};
use vello::Scene;

use crate::layout::Viewport;
use crate::text::FontSource;
use crate::{EngineError, FontData, SceneTree};

const VIEWPORT: Viewport = Viewport {
    width: 800.0,
    height: 600.0,
};

const REGULAR: &[u8] = include_bytes!("../testdata/fonts/InterSubset-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../testdata/fonts/InterSubset-Bold.ttf");

fn face(family: &str, weight: Option<u16>) -> FontFace {
    FontFace {
        family: family.to_owned(),
        src: "fonts/test.ttf".to_owned(),
        weight: weight.and_then(FontWeight::new),
        style: None,
    }
}

fn register(tree: &mut SceneTree, bytes: &[u8], face: &FontFace) {
    tree.register_font(&FontData::new(bytes.to_vec()), face)
        .unwrap();
}

/// Box #1 (row) > text #2 (`text_style`) > run #3 (`content`), not laid out yet.
fn add_paragraph(tree: &mut SceneTree, text_style: &str, content: &str) {
    let content = serde_json::to_string(content).unwrap();
    let batch = serde_json::from_str::<core_protocol::UiBatch>(&format!(
        r#"[
        {{"op":"createNode","id":1,"kind":"box","props":{{"style":{{"flexDirection":"row","alignItems":"flex-start"}}}}}},
        {{"op":"createNode","id":2,"kind":"text","props":{{"style":{{{text_style}}}}}}},
        {{"op":"createNode","id":3,"kind":"rawText"}},
        {{"op":"setText","id":3,"text":{content}}},
        {{"op":"appendChild","parent":2,"child":3}},
        {{"op":"appendChild","parent":1,"child":2}},
        {{"op":"appendChild","parent":0,"child":1}}
    ]"#
    ))
    .unwrap();
    let errors = tree.apply_batch(&batch);
    assert!(errors.is_empty(), "{errors:?}");
}

fn width(tree: &SceneTree) -> f32 {
    tree.paragraph(2).unwrap().width()
}

/// Width of `content` in a no-system-fonts tree where only `bytes` is registered as
/// `Inter`, with the given text style.
fn width_with_only(bytes: &[u8], text_style: &str, content: &str) -> f32 {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    register(&mut tree, bytes, &face("Inter", None));
    add_paragraph(&mut tree, text_style, content);
    tree.compute_layout(VIEWPORT).unwrap();
    width(&tree)
}

#[test]
fn registered_font_works_without_system_fonts() {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    register(&mut tree, REGULAR, &face("Inter", None));
    add_paragraph(&mut tree, r#""fontFamily":"Inter""#, "Electrust");
    tree.compute_layout(VIEWPORT).unwrap();

    assert!(width(&tree) > 0.0, "real glyph advances expected");
    let mut scene = Scene::new();
    tree.paint(&mut scene, 1.0);
    assert!(
        !scene.encoding().resources.glyph_runs.is_empty(),
        "expected glyph runs from the registered font"
    );
}

#[test]
fn closest_registered_face_is_used() {
    let content = "Hello world";
    let regular_only = width_with_only(REGULAR, r#""fontFamily":"Inter""#, content);
    let bold_only = width_with_only(BOLD, r#""fontFamily":"Inter""#, content);
    assert!(bold_only > regular_only, "the fixture's bold face is wider");

    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    register(&mut tree, REGULAR, &face("Inter", Some(400)));
    register(&mut tree, BOLD, &face("Inter", Some(700)));
    add_paragraph(
        &mut tree,
        r#""fontFamily":"Inter","fontWeight":"bold""#,
        content,
    );
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(width(&tree), bold_only);

    let errors = tree.apply_batch(
        &serde_json::from_str::<core_protocol::UiBatch>(
            r#"[{"op":"updateProps","id":2,"props":{"style":{"fontFamily":"Inter"}}}]"#,
        )
        .unwrap(),
    );
    assert!(errors.is_empty(), "{errors:?}");
    tree.compute_layout(VIEWPORT).unwrap();
    assert_eq!(width(&tree), regular_only);
}

#[test]
fn style_override_is_applied() {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    let italic = FontFace {
        style: Some(FontStyle::Italic),
        ..face("Inter", Some(400))
    };
    register(&mut tree, REGULAR, &italic);
    add_paragraph(
        &mut tree,
        r#""fontFamily":"Inter","fontStyle":"italic""#,
        "Hi",
    );
    tree.compute_layout(VIEWPORT).unwrap();
    assert!(width(&tree) > 0.0);
}

#[test]
fn registering_after_the_first_frame_reshapes() {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    add_paragraph(
        &mut tree,
        r#""fontFamily":"Inter, sans-serif""#,
        "Hello world",
    );
    tree.compute_layout(VIEWPORT).unwrap();
    let before = width(&tree);
    let builds = tree.text_builds();

    register(&mut tree, REGULAR, &face("Inter", None));
    assert!(
        tree.compute_layout(VIEWPORT).unwrap(),
        "registration must trigger a layout"
    );
    assert_eq!(tree.text_builds(), builds + 1, "the paragraph is re-shaped");
    assert!(width(&tree) > before, "now measured with Inter's glyphs");
    assert_eq!(
        tree.layout_rect(2).unwrap().width,
        width(&tree).ceil(),
        "its box is re-measured"
    );
}

#[test]
fn invalid_font_data_is_an_error() {
    let mut tree = SceneTree::with_font_source(FontSource::Empty);
    let err = tree
        .register_font(&FontData::new(b"not a font".to_vec()), &face("Brand", None))
        .unwrap_err();
    assert!(matches!(err, EngineError::InvalidFont { ref family } if family == "Brand"));
    assert!(err.to_string().contains("Brand"));
}

#[test]
fn registered_family_wins_over_a_same_named_system_family() {
    let mut tree = SceneTree::new();
    let Some(system_family) = tree.first_system_family() else {
        eprintln!("no system fonts: skipping the same-name precedence test");
        return;
    };
    let style = format!(
        r#""fontFamily":{}"#,
        serde_json::to_string(&system_family).unwrap()
    );
    register(&mut tree, REGULAR, &face(&system_family, None));
    add_paragraph(&mut tree, &style, "Hello world");
    tree.compute_layout(VIEWPORT).unwrap();

    let inter = width_with_only(REGULAR, r#""fontFamily":"Inter""#, "Hello world");
    assert_eq!(
        width(&tree),
        inter,
        "{system_family:?} must resolve to the registered file"
    );
}
