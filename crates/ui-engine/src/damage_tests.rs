//! Damage tracking: which nodes `paint` re-encodes, and that composing cached drawings
//! gives exactly the scene a full repaint would.

use core_protocol::{NodeId, UiBatch};
use vello::Scene;
use vello::kurbo::{Affine, Rect, RoundedRect};
use vello::peniko::{Color as VColor, Fill};

use crate::SceneTree;
use crate::layout::Viewport;
use crate::paint_tests::{node, same_encoding};
use crate::text::FontSource;

const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
};

fn apply(tree: &mut SceneTree, json: &str) {
    let batch: UiBatch = serde_json::from_str(json).unwrap();
    let errors = tree.apply_batch(&batch);
    assert!(errors.is_empty(), "{errors:?}");
}

/// Applies `json` and lays the tree out again at the default viewport.
fn update(tree: &mut SceneTree, json: &str) {
    apply(tree, json);
    tree.compute_layout(VIEWPORT).unwrap();
}

fn built(source: FontSource, json: &str, viewport: Viewport) -> SceneTree {
    let mut tree = SceneTree::with_font_source(source);
    apply(&mut tree, json);
    tree.compute_layout(viewport).unwrap();
    tree
}

fn paint_at(tree: &mut SceneTree, scale: f64) -> Scene {
    let mut scene = Scene::new();
    tree.paint(&mut scene, scale);
    scene
}

/// How many nodes the next paint encodes, and the scene it gives.
fn encodes(tree: &mut SceneTree, scale: f64) -> (u64, Scene) {
    let before = tree.paint_encodes();
    let scene = paint_at(tree, scale);
    (tree.paint_encodes() - before, scene)
}

/// `same_encoding`, plus the resources it leaves out: gradient stops, positioned glyphs
/// and glyph runs (whose transforms place text).
fn same_scene(actual: &Scene, expected: &Scene) -> bool {
    let (a, e) = (actual.encoding(), expected.encoding());
    let (ra, re) = (&a.resources, &e.resources);
    let runs = |r: &vello::low_level::vello_encoding::Resources| -> Vec<String> {
        r.glyph_runs
            .iter()
            .map(|run| {
                format!(
                    "{:?} {:?} {} {:?} {:?} {:?}",
                    run.transform,
                    run.glyph_transform,
                    run.font_size,
                    run.glyphs,
                    run.normalized_coords,
                    run.stream_offsets
                )
            })
            .collect()
    };
    same_encoding(actual, expected)
        && ra.color_stops == re.color_stops
        && format!("{:?}", ra.glyphs) == format!("{:?}", re.glyphs)
        && runs(ra) == runs(re)
        && ra.patches.len() == re.patches.len()
}

fn create_box(id: NodeId, style: &str) -> String {
    format!(r#"{{"op":"createNode","id":{id},"kind":"box","props":{{"style":{{{style}}}}}}}"#)
}

fn append(parent: NodeId, child: NodeId) -> String {
    format!(r#"{{"op":"appendChild","parent":{parent},"child":{child}}}"#)
}

fn props(id: NodeId, style: &str) -> String {
    format!(r#"{{"op":"updateProps","id":{id},"props":{{"style":{{{style}}}}}}}"#)
}

fn batch(commands: &[String]) -> String {
    format!("[{}]", commands.join(","))
}

/// Box #1 holding `count` boxes #10.. of 10x2 px, each with a background.
fn boxes(count: NodeId) -> SceneTree {
    let mut commands = vec![create_box(1, r#""width":10"#)];
    for id in 10..10 + count {
        commands.push(create_box(
            id,
            r##""width":10,"height":2,"backgroundColor":"#336699""##,
        ));
        commands.push(append(1, id));
    }
    commands.push(append(0, 1));
    built(FontSource::Empty, &batch(&commands), VIEWPORT)
}

// ---- Incremental scene encoding ----

#[test]
fn nothing_changed_encodes_nothing() {
    let mut tree = boxes(10);
    let (first, scene) = encodes(&mut tree, 1.0);
    assert!(first > 0);
    let (second, again) = encodes(&mut tree, 1.0);
    assert_eq!(second, 0);
    assert!(same_scene(&again, &scene));
}

#[test]
fn one_box_changes_color_among_100() {
    let mut tree = boxes(100);
    paint_at(&mut tree, 1.0);
    update(
        &mut tree,
        &batch(&[props(
            60,
            r##""width":10,"height":2,"backgroundColor":"#ff0000""##,
        )]),
    );
    let (count, _) = encodes(&mut tree, 1.0);
    assert_eq!(count, 1);
}

/// Box #1 (fixed size, with a background and `box_style`) holding paragraph #2 > raw
/// text #3 ("Hello"), and a sibling box #4 with a background.
fn card(box_style: &str) -> SceneTree {
    built(
        FontSource::Empty,
        &batch(&[
            create_box(
                1,
                &format!(r##""width":200,"height":60,"backgroundColor":"#ffffff"{box_style}"##),
            ),
            r#"{"op":"createNode","id":2,"kind":"text"}"#.into(),
            r#"{"op":"createNode","id":3,"kind":"rawText"}"#.into(),
            r#"{"op":"setText","id":3,"text":"Hello"}"#.into(),
            append(2, 3),
            append(1, 2),
            create_box(4, r##""width":50,"height":50,"backgroundColor":"#000000""##),
            append(0, 1),
            append(0, 4),
        ]),
        VIEWPORT,
    )
}

#[test]
fn text_change_encodes_only_the_paragraph() {
    let mut tree = card("");
    paint_at(&mut tree, 1.0);
    update(&mut tree, r#"[{"op":"setText","id":3,"text":"Hi"}]"#);
    assert!(tree.paint_dirty.contains(&2));
    let (count, _) = encodes(&mut tree, 1.0);
    assert_eq!(count, 1);
    assert!(tree.paint_dirty.is_empty());
}

#[test]
fn inherited_color_change_encodes_the_paragraph() {
    let mut tree = card(r##","color":"#000000""##);
    paint_at(&mut tree, 1.0);
    update(
        &mut tree,
        &batch(&[props(
            1,
            r##""width":200,"height":60,"backgroundColor":"#ffffff","color":"#ff0000""##,
        )]),
    );
    // The box whose props changed, and the paragraph inheriting its color; the raw
    // text is inline, drawn by the paragraph.
    assert_eq!(
        tree.paint_dirty
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        [1, 2].into()
    );
    let (count, _) = encodes(&mut tree, 1.0);
    assert_eq!(count, 2);
}

#[test]
fn inline_span_change_marks_its_paragraph() {
    let mut tree = card("");
    update(
        &mut tree,
        &batch(&[
            r#"{"op":"createNode","id":5,"kind":"text"}"#.into(),
            r#"{"op":"createNode","id":6,"kind":"rawText"}"#.into(),
            r#"{"op":"setText","id":6,"text":"!"}"#.into(),
            append(5, 6),
            append(2, 5),
        ]),
    );
    paint_at(&mut tree, 1.0);
    update(&mut tree, &batch(&[props(5, r##""color":"#00ff00""##)]));
    assert_eq!(tree.paint_dirty.iter().copied().collect::<Vec<_>>(), [2]);
    let (count, _) = encodes(&mut tree, 1.0);
    assert_eq!(count, 1);
}

// ---- Removed nodes release their drawing ----

#[test]
fn removing_a_list_releases_its_drawings() {
    let mut tree = boxes(20);
    paint_at(&mut tree, 1.0);
    let before = tree.cached_paint_len();
    assert!((10..30).all(|id| tree.paint_cache.contains_key(&id)));
    update(&mut tree, r#"[{"op":"removeChild","parent":0,"child":1}]"#);
    paint_at(&mut tree, 1.0);
    assert_eq!(tree.cached_paint_len(), before - 21);
    assert!(!tree.paint_cache.contains_key(&1));
    assert!((10..30).all(|id| !tree.paint_cache.contains_key(&id)));
}

// ---- Moves do not re-encode ----

/// Box #1: a 100x100 scroll container holding 50 rows (#10..#59) of 50 px.
fn long_list() -> SceneTree {
    let mut commands = vec![create_box(
        1,
        r#""width":100,"height":100,"overflow":"scroll""#,
    )];
    for id in 10..60 {
        commands.push(create_box(
            id,
            r##""height":50,"flexShrink":0,"backgroundColor":"#ff0000""##,
        ));
        commands.push(append(1, id));
    }
    commands.push(append(0, 1));
    built(FontSource::Empty, &batch(&commands), VIEWPORT)
}

#[test]
fn scrolling_a_list_encodes_nothing() {
    let mut tree = long_list();
    paint_at(&mut tree, 1.0);
    assert_eq!(tree.scroll_by(50.0, 50.0, 0.0, 120.0), Some(1));
    tree.compute_layout(VIEWPORT).unwrap();
    let (count, scene) = encodes(&mut tree, 1.0);
    assert_eq!(count, 0);

    // The same red fragment, appended at each row's scrolled position.
    let mut expected = Scene::new();
    expected.push_clip_layer(
        Fill::NonZero,
        Affine::IDENTITY,
        &RoundedRect::from_rect(Rect::new(0.0, 0.0, 100.0, 100.0), 0.0),
    );
    for row in 0..50 {
        let y = f64::from(row) * 50.0 - 120.0;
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
    assert!(same_scene(&scene, &expected));
}

#[test]
fn sibling_pushed_down_is_not_encoded() {
    let json = |height: u32| {
        batch(&[
            create_box(
                1,
                &format!(r##""width":100,"height":{height},"backgroundColor":"#ff0000""##),
            ),
            create_box(
                2,
                r##""width":100,"height":20,"backgroundColor":"#0000ff""##,
            ),
            append(0, 1),
            append(0, 2),
        ])
    };
    let mut tree = built(FontSource::Empty, &json(20), VIEWPORT);
    paint_at(&mut tree, 1.0);
    update(
        &mut tree,
        &batch(&[props(
            1,
            r##""width":100,"height":40,"backgroundColor":"#ff0000""##,
        )]),
    );
    assert_eq!(tree.layout_rect(2).map(|r| r.y), Some(40.0));
    let (count, scene) = encodes(&mut tree, 1.0);
    assert_eq!(count, 1);
    let mut fresh = built(FontSource::Empty, &json(40), VIEWPORT);
    assert!(same_scene(&scene, &paint_at(&mut fresh, 1.0)));
}

#[test]
fn moving_to_a_hidpi_display_encodes_nothing() {
    let mut tree = card(r##","boxShadow":"0 2px 4px #000","borderRadius":8"##);
    paint_at(&mut tree, 1.0);
    let (count, scene) = encodes(&mut tree, 2.0);
    assert_eq!(count, 0);
    let mut fresh = card(r##","boxShadow":"0 2px 4px #000","borderRadius":8"##);
    assert!(same_scene(&scene, &paint_at(&mut fresh, 2.0)));
    // Every fragment is scaled by 2 when appended.
    let transforms = &scene.encoding().transforms;
    assert!(!transforms.is_empty());
    assert!(
        transforms
            .iter()
            .all(|t| t.matrix[0] == 2.0 && t.matrix[3] == 2.0)
    );
}

// ---- Incremental output matches a full repaint ----

/// One step of the scripted sequence.
enum Step {
    Batch(String),
    /// Wheel-scrolls the list (#5) by this many px.
    Scroll(f32),
    Resize(Viewport),
    /// Drags a selection across the whole of paragraph #2.
    SelectAll,
    ClearSelection,
}

/// A tree driven by the script, laid out at the latest viewport.
struct Scripted {
    tree: SceneTree,
    viewport: Viewport,
}

impl Scripted {
    fn new() -> Self {
        Self {
            tree: built(FontSource::System, &initial(), VIEWPORT),
            viewport: VIEWPORT,
        }
    }

    fn run(&mut self, step: &Step) {
        match step {
            Step::Batch(json) => apply(&mut self.tree, json),
            Step::Scroll(dy) => {
                let list = self.tree.layout_rect(5).expect("the list is laid out");
                let hit = self.tree.scroll_by(list.x + 10.0, list.y + 10.0, 0.0, *dy);
                assert_eq!(hit, Some(5));
            }
            Step::Resize(viewport) => self.viewport = *viewport,
            Step::SelectAll => {
                let content = self
                    .tree
                    .content_rect(2)
                    .expect("the paragraph is laid out");
                let y = content.y + content.height / 2.0;
                assert!(self.tree.select_at(2, content.x + 1.0, y));
                assert!(
                    self.tree
                        .extend_selection_to(content.x + content.width + 30.0, y)
                );
            }
            Step::ClearSelection => self.tree.clear_selection(),
        }
        self.tree.compute_layout(self.viewport).unwrap();
    }
}

/// The card's style; only `color` and `background` vary, so no size changes with it.
fn card_style(background: &str, color: &str) -> String {
    format!(
        r##""width":200,"padding":8,"borderWidth":2,"borderColor":"#000000","boxShadow":"0 2px 4px","backgroundColor":"{background}","color":"{color}""##
    )
}

const ROW: &str = r#""width":100,"height":60,"flexShrink":0"#;

/// The state the script starts from: card #1 (paragraph #2 > "Hello" #3, row #8 with
/// a color-less shadow), scroll list #5 (rows #6, #7), badge #9, hidden #11, and #12.
fn initial() -> String {
    batch(&[
        create_box(1, &card_style("#eeeeee", "#ff0000")),
        r#"{"op":"createNode","id":2,"kind":"text"}"#.into(),
        r#"{"op":"createNode","id":3,"kind":"rawText"}"#.into(),
        r#"{"op":"setText","id":3,"text":"Hello"}"#.into(),
        append(2, 3),
        append(1, 2),
        create_box(8, &format!(r#"{ROW},"boxShadow":"0 0 0 2px""#)),
        append(1, 8),
        create_box(5, r#""width":150,"height":100,"overflow":"scroll""#),
        create_box(6, &format!(r##"{ROW},"backgroundColor":"#0000aa""##)),
        create_box(7, &format!(r##"{ROW},"backgroundColor":"#00aa00""##)),
        append(5, 6),
        append(5, 7),
        create_box(9, r##""width":20,"height":20,"backgroundColor":"#0000ff""##),
        create_box(
            11,
            r##""width":30,"height":10,"backgroundColor":"#123456","display":"none""##,
        ),
        create_box(
            12,
            r##""width":40,"height":40,"backgroundColor":"#654321""##,
        ),
        append(0, 1),
        append(0, 5),
        append(0, 9),
        append(0, 11),
        append(0, 12),
    ])
}

/// Steps with the scale each is painted at. Most change one input without changing any
/// size, so only an invalidation mark can make the cache redraw what they change.
fn steps() -> Vec<(Step, f64)> {
    let wide = Viewport {
        width: 500.0,
        height: 400.0,
    };
    let b = |commands: &[String]| Step::Batch(batch(commands));
    vec![
        // A paint-only prop change.
        (
            b(&[props(6, &format!(r##"{ROW},"backgroundColor":"#4444ff""##))]),
            1.0,
        ),
        // `color` inherited by the paragraph's glyphs and row #8's shadow.
        (b(&[props(1, &card_style("#ffffff", "#0000ff"))]), 1.0),
        // Same line count and width, so the paragraph keeps its size.
        (
            Step::Batch(r#"[{"op":"setText","id":3,"text":"World"}]"#.into()),
            1.0,
        ),
        // A new inline span, then a change to its own style only.
        (
            b(&[
                r#"{"op":"createNode","id":4,"kind":"text"}"#.into(),
                r#"{"op":"createNode","id":10,"kind":"rawText"}"#.into(),
                r#"{"op":"setText","id":10,"text":"!"}"#.into(),
                append(4, 10),
                append(2, 4),
            ]),
            1.0,
        ),
        (b(&[props(4, r#""opacity":0.5"#)]), 2.0),
        // Row #8 moves to the list, which inherits the default color instead.
        (b(&[append(5, 8)]), 1.0),
        (
            b(&[props(
                7,
                &format!(r##"{ROW},"backgroundColor":"#00aa00","zIndex":1"##),
            )]),
            1.0,
        ),
        // Changed while hidden, then shown again.
        (
            b(&[props(
                9,
                r##""width":20,"height":20,"backgroundColor":"#ff00ff","opacity":0"##,
            )]),
            1.0,
        ),
        (
            b(&[props(
                9,
                r##""width":20,"height":20,"backgroundColor":"#ff00ff""##,
            )]),
            1.0,
        ),
        (
            b(&[props(
                11,
                r##""width":30,"height":10,"backgroundColor":"#123456""##,
            )]),
            1.0,
        ),
        (
            b(&[props(
                11,
                r##""width":30,"height":10,"backgroundColor":"#abcdef","display":"none""##,
            )]),
            1.0,
        ),
        (
            b(&[props(
                11,
                r##""width":30,"height":10,"backgroundColor":"#abcdef""##,
            )]),
            1.0,
        ),
        // Selection: the highlight is part of the paragraph root's drawing.
        (b(&[props(2, r#""userSelect":"text""#)]), 1.0),
        (Step::SelectAll, 1.0),
        // `selectionColor` inherited from the card by the selected paragraph.
        (
            b(&[props(
                1,
                &format!(
                    r##"{},"selectionColor":"#ffcc0080""##,
                    card_style("#ffffff", "#0000ff")
                ),
            )]),
            1.0,
        ),
        (Step::ClearSelection, 1.0),
        (Step::SelectAll, 2.0),
        (
            Step::Batch(r#"[{"op":"removeChild","parent":0,"child":12}]"#.into()),
            1.0,
        ),
        (Step::Scroll(30.0), 1.0),
        (Step::Resize(wide), 2.0),
    ]
}

/// The nodes created straight in the state the script ends in.
fn final_state() -> String {
    batch(&[
        create_box(
            1,
            &format!(
                r##"{},"selectionColor":"#ffcc0080""##,
                card_style("#ffffff", "#0000ff")
            ),
        ),
        r#"{"op":"createNode","id":2,"kind":"text","props":{"style":{"userSelect":"text"}}}"#
            .into(),
        r#"{"op":"createNode","id":3,"kind":"rawText"}"#.into(),
        r#"{"op":"setText","id":3,"text":"World"}"#.into(),
        r#"{"op":"createNode","id":4,"kind":"text","props":{"style":{"opacity":0.5}}}"#.into(),
        r#"{"op":"createNode","id":10,"kind":"rawText"}"#.into(),
        r#"{"op":"setText","id":10,"text":"!"}"#.into(),
        append(4, 10),
        append(2, 3),
        append(2, 4),
        append(1, 2),
        create_box(5, r#""width":150,"height":100,"overflow":"scroll""#),
        create_box(6, &format!(r##"{ROW},"backgroundColor":"#4444ff""##)),
        create_box(
            7,
            &format!(r##"{ROW},"backgroundColor":"#00aa00","zIndex":1"##),
        ),
        create_box(8, &format!(r#"{ROW},"boxShadow":"0 0 0 2px""#)),
        append(5, 6),
        append(5, 7),
        append(5, 8),
        create_box(9, r##""width":20,"height":20,"backgroundColor":"#ff00ff""##),
        create_box(
            11,
            r##""width":30,"height":10,"backgroundColor":"#abcdef""##,
        ),
        append(0, 1),
        append(0, 5),
        append(0, 9),
        append(0, 11),
        // The selection `SelectAll` made: "World!" from its start to its end.
        r#"{"op":"setSelection","id":2,"start":0,"end":6}"#.into(),
    ])
}

#[test]
fn incremental_output_matches_a_full_repaint() {
    let steps = steps();
    let mut incremental = Scripted::new();
    paint_at(&mut incremental.tree, 1.0);
    for (done, (step, scale)) in steps.iter().enumerate() {
        incremental.run(step);
        let actual = paint_at(&mut incremental.tree, *scale);
        // The same steps with no paint in between: its first paint encodes every node.
        let mut replayed = Scripted::new();
        for (step, _) in &steps[..=done] {
            replayed.run(step);
        }
        let full = paint_at(&mut replayed.tree, *scale);
        assert!(same_scene(&actual, &full), "differs after step {done}");
    }
    // Nothing that changed is left undrawn, except where it is not painted.
    assert!(
        incremental.tree.paint_dirty.is_empty(),
        "{:?}",
        incremental.tree.paint_dirty
    );

    let mut fresh = built(FontSource::System, &final_state(), incremental.viewport);
    let list = fresh.layout_rect(5).expect("the list is laid out");
    assert_eq!(
        fresh.scroll_by(list.x + 10.0, list.y + 10.0, 0.0, 30.0),
        Some(5)
    );
    fresh.compute_layout(incremental.viewport).unwrap();
    assert_eq!(fresh.scroll_offset(5), incremental.tree.scroll_offset(5));
    assert_eq!(fresh.selection(), incremental.tree.selection());
    assert_eq!(fresh.selection(), Some((2, 0, 6)));
    let last = paint_at(&mut incremental.tree, 2.0);
    assert!(same_scene(&last, &paint_at(&mut fresh, 2.0)));
}
