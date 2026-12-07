//! Paint tests for per-corner radii, gradients and box shadows: each one compares the
//! encoded scene with one built by hand. A single node at the origin encodes the same
//! whether its drawing is appended as a fragment or drawn directly, so only scenes with
//! several nodes wrap each node's drawing in `node`.

use vello::Scene;
use vello::kurbo::{Affine, BezPath, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke};
use vello::peniko::{Color as VColor, Fill, Mix};

use crate::gradient::{GradientBrush, gradient_brush};
use crate::paint_tests::{RED, WHITE, fill, node, paint_at_1x, rounded, same_encoding, tree};

const T: Affine = Affine::IDENTITY;

fn one_box(style: &str) -> crate::SceneTree {
    tree(&format!(
        r#"[
        {{"op":"createNode","id":1,"kind":"box","props":{{"style":{{{style}}}}}}},
        {{"op":"appendChild","parent":0,"child":1}}
    ]"#
    ))
}

fn radii_rect(rect: Rect, tl: f64, tr: f64, br: f64, bl: f64) -> RoundedRect {
    RoundedRect::from_rect(rect, RoundedRectRadii::new(tl, tr, br, bl))
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> VColor {
    VColor::from_rgba8(r, g, b, a)
}

/// `outer` minus `hole`, as the painter builds it for even-odd fills and clips.
fn ring(outer: &impl Shape, hole: &impl Shape) -> BezPath {
    let mut path = outer.to_path(0.1);
    path.extend(hole.path_elements(0.1));
    path
}

fn assert_scene(actual: &Scene, expected: &Scene) {
    assert!(
        same_encoding(actual, expected),
        "draw tags: {:x?}\nexpected:  {:x?}",
        actual
            .encoding()
            .draw_tags
            .iter()
            .map(|t| t.0)
            .collect::<Vec<_>>(),
        expected
            .encoding()
            .draw_tags
            .iter()
            .map(|t| t.0)
            .collect::<Vec<_>>()
    );
}

// ---- Radii ----

#[test]
fn per_corner_radii() {
    let mut tree = one_box(
        r##""width":100,"height":40,"backgroundColor":"#ffffff","borderRadius":{"topLeft":12,"topRight":12}"##,
    );
    let mut expected = Scene::new();
    fill(
        &mut expected,
        WHITE,
        &radii_rect(Rect::new(0.0, 0.0, 100.0, 40.0), 12.0, 12.0, 0.0, 0.0),
    );
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn longhand_overrides_the_shorthand_when_painting() {
    let mut tree = one_box(
        r##""width":100,"height":40,"backgroundColor":"#ffffff","borderRadius":8,"borderBottomLeftRadius":0"##,
    );
    let mut expected = Scene::new();
    fill(
        &mut expected,
        WHITE,
        &radii_rect(Rect::new(0.0, 0.0, 100.0, 40.0), 8.0, 8.0, 8.0, 0.0),
    );
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn pill_shape() {
    let mut tree =
        one_box(r##""width":100,"height":40,"backgroundColor":"#ffffff","borderRadius":30"##);
    let mut expected = Scene::new();
    fill(&mut expected, WHITE, &rounded(0.0, 0.0, 100.0, 40.0, 20.0));
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn unequal_radii_keep_their_proportion() {
    let mut tree = one_box(
        r##""width":100,"height":100,"backgroundColor":"#ffffff","borderRadius":{"topLeft":150,"topRight":50}"##,
    );
    let mut expected = Scene::new();
    fill(
        &mut expected,
        WHITE,
        &radii_rect(Rect::new(0.0, 0.0, 100.0, 100.0), 75.0, 25.0, 0.0, 0.0),
    );
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn per_corner_clip_and_border() {
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"overflow":"hidden","borderRadius":{"topLeft":16},"borderWidth":2,"borderColor":"#ffffff"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":100,"height":100,"backgroundColor":"#ff0000"}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    let mut expected = Scene::new();
    node(&mut expected, (0.0, 0.0), |s| {
        s.stroke(
            &Stroke::new(2.0),
            T,
            rgba(255, 255, 255, 255),
            None,
            &radii_rect(Rect::new(1.0, 1.0, 99.0, 99.0), 15.0, 0.0, 0.0, 0.0),
        );
    });
    // Only the top-left corner of the padding box is rounded (16 - 2).
    expected.push_clip_layer(
        Fill::NonZero,
        T,
        &radii_rect(Rect::new(2.0, 2.0, 98.0, 98.0), 14.0, 0.0, 0.0, 0.0),
    );
    node(&mut expected, (2.0, 2.0), |s| {
        fill(s, RED, &rounded(0.0, 0.0, 100.0, 100.0, 0.0));
    });
    expected.pop_layer();
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

// ---- Gradients ----

#[test]
fn gradient_over_a_color() {
    let mut tree = one_box(
        r##""width":100,"height":50,"borderRadius":4,"backgroundColor":"#ffffff","backgroundImage":"linear-gradient(#0000, #000)""##,
    );
    let rect = Rect::new(0.0, 0.0, 100.0, 50.0);
    let shape = rounded(0.0, 0.0, 100.0, 50.0, 4.0);
    let gradient = serde_json::from_str(r##""linear-gradient(#0000, #000)""##).unwrap();
    let GradientBrush { brush, transform } = gradient_brush(&gradient, rect);
    let mut expected = Scene::new();
    fill(&mut expected, WHITE, &shape);
    expected.fill(Fill::NonZero, T, &brush, transform, &shape);
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn radial_background_uses_its_brush_transform() {
    let style =
        r##""width":100,"height":60,"backgroundImage":{"type":"radial","stops":["#fff","#000"]}"##;
    let mut tree = one_box(style);
    let rect = Rect::new(0.0, 0.0, 100.0, 60.0);
    let gradient = serde_json::from_str(r##"{"type":"radial","stops":["#fff","#000"]}"##).unwrap();
    let GradientBrush { brush, transform } = gradient_brush(&gradient, rect);
    assert!(transform.is_some());
    let mut expected = Scene::new();
    expected.fill(
        Fill::NonZero,
        T,
        &brush,
        transform,
        &rounded(0.0, 0.0, 100.0, 60.0, 0.0),
    );
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn gradient_border() {
    let mut tree = one_box(
        r##""width":100,"height":50,"borderWidth":2,"borderColor":"linear-gradient(90deg, #f00, #00f)""##,
    );
    let gradient = serde_json::from_str(r##""linear-gradient(90deg, #f00, #00f)""##).unwrap();
    let GradientBrush { brush, transform } =
        gradient_brush(&gradient, Rect::new(0.0, 0.0, 100.0, 50.0));
    let mut expected = Scene::new();
    expected.stroke(
        &Stroke::new(2.0),
        T,
        &brush,
        transform,
        &rounded(1.0, 1.0, 99.0, 49.0, 0.0),
    );
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

// ---- Outer shadows ----

#[test]
fn card_shadow() {
    let mut tree = one_box(
        r##""width":200,"height":100,"backgroundColor":"#ffffff","boxShadow":"0 4px 12px #00000040""##,
    );
    let rect = Rect::new(0.0, 0.0, 200.0, 100.0);
    let shape = rounded(0.0, 0.0, 200.0, 100.0, 0.0);
    // Reach: 12 * 1.25 (blur) + 4 (offset) + 1.
    let mut expected = Scene::new();
    expected.push_clip_layer(Fill::EvenOdd, T, &ring(&rect.inflate(20.0, 20.0), &shape));
    expected.draw_blurred_rounded_rect(
        T,
        Rect::new(0.0, 4.0, 200.0, 104.0),
        rgba(0, 0, 0, 0x40),
        0.0,
        6.0,
    );
    expected.pop_layer();
    fill(&mut expected, WHITE, &shape);
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn blurred_shadow_with_uniform_radius_keeps_it() {
    let mut tree =
        one_box(r##""width":100,"height":100,"borderRadius":12,"boxShadow":"0 0 8px #000""##);
    let shape = rounded(0.0, 0.0, 100.0, 100.0, 12.0);
    let mut expected = Scene::new();
    expected.push_clip_layer(
        Fill::EvenOdd,
        T,
        &ring(
            &Rect::new(0.0, 0.0, 100.0, 100.0).inflate(11.0, 11.0),
            &shape,
        ),
    );
    expected.draw_blurred_rounded_rect(
        T,
        Rect::new(0.0, 0.0, 100.0, 100.0),
        rgba(0, 0, 0, 255),
        12.0,
        4.0,
    );
    expected.pop_layer();
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn shadow_under_a_translucent_background() {
    let mut tree = one_box(
        r##""width":100,"height":100,"backgroundColor":"#ffffff80","boxShadow":"0 0 0 8px #000""##,
    );
    let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
    let shape = rounded(0.0, 0.0, 100.0, 100.0, 0.0);
    let mut expected = Scene::new();
    // The ring is drawn only outside the box, so none of it shows through the background.
    expected.push_clip_layer(Fill::EvenOdd, T, &ring(&rect.inflate(9.0, 9.0), &shape));
    fill(
        &mut expected,
        [0, 0, 0, 255],
        &rounded(-8.0, -8.0, 108.0, 108.0, 0.0),
    );
    expected.pop_layer();
    fill(&mut expected, [255, 255, 255, 0x80], &shape);
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn shadow_without_color_uses_the_text_color() {
    let mut tree = one_box(r##""width":100,"height":100,"color":"#ff0000","boxShadow":"0 2px""##);
    let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
    let shape = rounded(0.0, 0.0, 100.0, 100.0, 0.0);
    let mut expected = Scene::new();
    expected.push_clip_layer(Fill::EvenOdd, T, &ring(&rect.inflate(3.0, 3.0), &shape));
    fill(&mut expected, RED, &rounded(0.0, 2.0, 100.0, 102.0, 0.0));
    expected.pop_layer();
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn shadow_layering() {
    let mut tree =
        one_box(r##""width":100,"height":100,"boxShadow":["0 0 0 4px #f00","0 0 0 8px #00f"]"##);
    let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
    let shape = rounded(0.0, 0.0, 100.0, 100.0, 0.0);
    let mut expected = Scene::new();
    expected.push_clip_layer(Fill::EvenOdd, T, &ring(&rect.inflate(9.0, 9.0), &shape));
    // The first shadow in the list is drawn last, on top.
    fill(
        &mut expected,
        [0, 0, 255, 255],
        &rounded(-8.0, -8.0, 108.0, 108.0, 0.0),
    );
    fill(&mut expected, RED, &rounded(-4.0, -4.0, 104.0, 104.0, 0.0));
    expected.pop_layer();
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn shadow_clipped_by_an_ancestor() {
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"overflow":"hidden"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":100,"height":100,"boxShadow":"0 0 0 8px #000"}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
    let shape = rounded(0.0, 0.0, 100.0, 100.0, 0.0);
    let mut expected = Scene::new();
    // The parent's clip is open while the child's shadow is drawn.
    expected.push_clip_layer(Fill::NonZero, T, &shape);
    node(&mut expected, (0.0, 0.0), |s| {
        s.push_clip_layer(Fill::EvenOdd, T, &ring(&rect.inflate(9.0, 9.0), &shape));
        fill(s, [0, 0, 0, 255], &rounded(-8.0, -8.0, 108.0, 108.0, 0.0));
        s.pop_layer();
    });
    expected.pop_layer();
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn negative_spread_larger_than_the_box_draws_no_shadow() {
    let mut tree = one_box(r##""width":10,"height":10,"boxShadow":"0 0 0 -6px #000""##);
    let shape = rounded(0.0, 0.0, 10.0, 10.0, 0.0);
    let mut expected = Scene::new();
    expected.push_clip_layer(
        Fill::EvenOdd,
        T,
        &ring(&Rect::new(0.0, 0.0, 10.0, 10.0).inflate(1.0, 1.0), &shape),
    );
    expected.pop_layer();
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

// ---- Inset shadows ----

#[test]
fn inner_ring() {
    let mut tree = one_box(
        r##""width":100,"height":100,"borderRadius":8,"boxShadow":"inset 0 0 0 1px #e3e6eb""##,
    );
    let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
    let mut expected = Scene::new();
    expected.push_clip_layer(Fill::NonZero, T, &rounded(0.0, 0.0, 100.0, 100.0, 8.0));
    expected.fill(
        Fill::EvenOdd,
        T,
        rgba(0xe3, 0xe6, 0xeb, 255),
        None,
        &ring(&rect, &rounded(1.0, 1.0, 99.0, 99.0, 7.0)),
    );
    expected.pop_layer();
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn inner_top_shadow() {
    let mut tree = one_box(r##""width":100,"height":100,"boxShadow":"inset 0 2px 4px #0004""##);
    let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
    let mut expected = Scene::new();
    expected.push_clip_layer(Fill::NonZero, T, &rounded(0.0, 0.0, 100.0, 100.0, 0.0));
    expected.draw_blurred_rounded_rect_in(
        &rect,
        T,
        Rect::new(0.0, 2.0, 100.0, 102.0),
        rgba(0, 0, 0, 0x44),
        0.0,
        2.0,
        true,
    );
    expected.pop_layer();
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn inset_spread_that_fills_the_box() {
    let mut tree = one_box(r##""width":10,"height":10,"boxShadow":"inset 0 0 0 6px #000""##);
    let rect = Rect::new(0.0, 0.0, 10.0, 10.0);
    let mut expected = Scene::new();
    expected.push_clip_layer(Fill::NonZero, T, &rounded(0.0, 0.0, 10.0, 10.0, 0.0));
    expected.fill(Fill::NonZero, T, rgba(0, 0, 0, 255), None, &rect);
    expected.pop_layer();
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

#[test]
fn inset_shadow_under_the_border_and_children() {
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"backgroundColor":"#ffffff","borderWidth":2,"borderColor":"#ff0000","boxShadow":"inset 0 0 0 4px #000"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":10,"height":10,"backgroundColor":"#ff0000"}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    let padding = Rect::new(2.0, 2.0, 98.0, 98.0);
    let mut expected = Scene::new();
    node(&mut expected, (0.0, 0.0), |s| {
        fill(s, WHITE, &rounded(0.0, 0.0, 100.0, 100.0, 0.0));
        s.push_clip_layer(Fill::NonZero, T, &rounded(2.0, 2.0, 98.0, 98.0, 0.0));
        s.fill(
            Fill::EvenOdd,
            T,
            rgba(0, 0, 0, 255),
            None,
            &ring(&padding, &rounded(6.0, 6.0, 94.0, 94.0, 0.0)),
        );
        s.pop_layer();
        s.stroke(
            &Stroke::new(2.0),
            T,
            rgba(255, 0, 0, 255),
            None,
            &rounded(1.0, 1.0, 99.0, 99.0, 0.0),
        );
    });
    node(&mut expected, (2.0, 2.0), |s| {
        fill(s, RED, &rounded(0.0, 0.0, 10.0, 10.0, 0.0));
    });
    assert_scene(&paint_at_1x(&mut tree), &expected);
}

// ---- Opacity ----

#[test]
fn translucent_clipping_card_with_a_shadow() {
    let mut tree = tree(
        r##"[
        {"op":"createNode","id":1,"kind":"box","props":{"style":{"width":100,"height":100,"overflow":"hidden","opacity":0.5,"backgroundColor":"#ffffff","boxShadow":"0 4px 8px #000"}}},
        {"op":"createNode","id":2,"kind":"box","props":{"style":{"width":300,"height":300,"backgroundColor":"#ff0000"}}},
        {"op":"appendChild","parent":1,"child":2},
        {"op":"appendChild","parent":0,"child":1}
    ]"##,
    );
    let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
    let shape = rounded(0.0, 0.0, 100.0, 100.0, 0.0);
    let mut expected = Scene::new();
    // The group covers the viewport so the shadow below the box is kept.
    expected.push_layer(
        Fill::NonZero,
        Mix::Normal,
        0.5,
        T,
        &Rect::new(0.0, 0.0, 400.0, 300.0),
    );
    node(&mut expected, (0.0, 0.0), |s| {
        s.push_clip_layer(Fill::EvenOdd, T, &ring(&rect.inflate(15.0, 15.0), &shape));
        s.draw_blurred_rounded_rect(
            T,
            Rect::new(0.0, 4.0, 100.0, 104.0),
            rgba(0, 0, 0, 255),
            0.0,
            4.0,
        );
        s.pop_layer();
        fill(s, WHITE, &shape);
    });
    // The children are still clipped to the box.
    expected.push_clip_layer(Fill::NonZero, T, &shape);
    node(&mut expected, (0.0, 0.0), |s| {
        fill(s, RED, &rounded(0.0, 0.0, 300.0, 300.0, 0.0));
    });
    expected.pop_layer();
    expected.pop_layer();
    assert_scene(&paint_at_1x(&mut tree), &expected);
}
