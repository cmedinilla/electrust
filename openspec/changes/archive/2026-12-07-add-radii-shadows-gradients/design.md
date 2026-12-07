# Design

## Context

- `core_protocol::Style` has `border_radius: Option<f32>`, `background_color` and
  `border_color: Option<Color>`. `Color` parses `#rgb`, `#rrggbb` and `#rrggbbaa` only.
  `core-protocol` may depend on nothing but `serde`/`thiserror`, so any CSS parsing has to
  be written by hand.
- `ui-engine/src/paint.rs` builds one `RoundedRect` per node with a scalar radius and uses
  it for the fill, the stroke (inset by half the border width), the padding-box clip
  (`radius - border`) and, for a translucent clipping node, the group layer. A
  translucent non-clipping node's group covers the whole viewport.
  `paint_tests.rs` checks paint by comparing the encoded `vello::Scene` with a scene built
  by hand.
- Vello 0.12 offers `Scene::draw_blurred_rounded_rect_in(shape, transform, rect, color,
  radius, std_dev, invert)`: an analytic gaussian-blurred rounded rect with **one**
  radius, clipped to `shape`, which can be inverted for inset shadows. `fill`/`stroke`
  take any `BrushRef`, including `peniko::Gradient` (linear, radial; `Extend::Pad`;
  `interpolation_alpha_space` for premultiplied interpolation). kurbo 0.13
  `RoundedRect::from_rect` accepts `RoundedRectRadii` (TL, TR, BR, BL) but clamps each
  radius to half the shortest side on its own, which is not what CSS does.
- The renderer's `shallowEqualStyle` compares style values by identity.
- Hit-testing ignores radii and stays that way.

## Goals / Non-Goals

**Goals:**

- One Rust type per concept, decoded from both the object and the CSS-string forms, so
  `ui-engine` never sees strings.
- Pixel-faithful CSS behavior for radii fitting, shadow placement, gradient geometry and
  paint order, within the limits listed under risks.

**Non-Goals:**

- A general CSS parser or tokenizer shared with other properties. The parser only
  understands the shadow and gradient grammars in the spec.
- Caching gradient or shadow encodings across frames. The damage-tracking item in
  `TASKS.md` covers re-encoding cost.

## Decisions

### Protocol types

In `core-protocol` (new module `paint.rs`, re-exported from `lib.rs`; the CSS parser in
`css.rs`):

- `CornerRadii { top_left, top_right, bottom_right, bottom_left: f32 }`. It decodes from
  a number or an object with missing corners set to 0, and serializes as a number when the
  four corners are equal. `Style` gets `border_radius: Option<CornerRadii>` plus four
  `Option<f32>` longhands, and `Style::corner_radii()` merges them the way `offsets()`
  merges `inset`.
- `LengthPercentage { Points(f32), Percent(f32) }`, used for stop positions and radial
  centers. `Dimension` is not reused because it allows `auto`.
- `BoxShadow { offset_x, offset_y, blur, spread: f32, color: Option<Color>, inset: bool }`.
  `Style.box_shadow: Option<Vec<BoxShadow>>` is decoded through a
  `deserialize_with` that accepts an object, a string or an array of either. `"none"`
  gives `Some(vec![])`.
- `Gradient` is an enum tagged by `"type"`: `Linear { direction: LinearDirection, stops }`
  and `Radial { shape, size, center, stops }`. `LinearDirection` is `Angle(f32)`
  (degrees) or `To { x: Option<HSide>, y: Option<VSide> }`, since the actual angle of a
  `to <corner>` gradient depends on the box. It decodes through an untagged repr: a string
  goes to `css::parse_gradient`, an object to the tagged form with an `angle`/`to`
  conflict check. `ColorStop { color, position: Option<LengthPercentage> }` is a bare
  color string or an object. Fewer than 2 stops is a decode error.
- `Paint { Color(Color), Gradient(Gradient) }` for `border_color`. A string that starts
  with `#` is a color. Any other string, or an object, is a gradient.
- `background_image: Option<Gradient>` with a `deserialize_with` that maps `"none"` to
  `None`.
- `Color` accepts 4 hex digits (`#rgba`).

Serialization always emits the object forms (see "Normalized serialization").

*Alternative:* keep the CSS strings in the protocol and parse them in `ui-engine`.
Rejected: invalid strings must fail at decode time, so that `apply_batch` reports them
like any other bad value, and `ui-engine` should only see typed data.

### Hand-written CSS parser

`css.rs` splits a value on top-level commas, ignoring commas inside parentheses, then
reads whitespace-separated tokens. Shadows: an `inset` keyword, 2 to 4 lengths
(`<n>` or `<n>px`) and one `#hex` color, with the keyword and color allowed before or
after the lengths, as in CSS. Gradients: `linear-gradient(`/`radial-gradient(` with an
optional prelude (angle in `deg|rad|grad|turn`, unitless `0`, `to` + 1–2 sides;
`circle|ellipse`, size keyword, `at` + 1–2 position tokens using
`left|center|right|top|bottom|<length>|<percent>`), then the stops. Errors carry the
offending input, like `ColorParseError`. The parser is about 300 lines and has its own
unit tests. It is an acceptable cost for the "Both" wire format the user chose.

### Fitting radii (`ui-engine`)

`fit_radii(rect, CornerRadii) -> RoundedRectRadii` clamps negative radii to 0. It then
computes `f = min(side_len / (r_a + r_b))` over the four sides and, when `f < 1`,
multiplies every radius by `f`. kurbo's own clamp then has nothing left to change. Every
derived shape (stroke, padding clip, shadows) starts from the fitted radii.

- Inner (padding-box) radius per corner: `max(r - border, 0)`. The stroke path is inset
  by half the border width, with `max(r - border/2, 0)`.
- Outer shadow radius per corner: `0` if `r == 0`, otherwise `max(r + spread, 0)`.
  Inset shadow radius: `max(r_inner - spread, 0)`. These are simplified versions of the
  CSS spread-radius adjustment.

### Shadows

- **Outer.** Inside a node's `Enter` visit, before the background, if the node has any
  outer shadows, push one `push_clip_layer(Fill::EvenOdd, …)` whose path is a rect that
  covers every shadow's extent (`blur * 1.25 + |offset| + spread` past the border box)
  followed by the border-box rounded rect. The even-odd fill makes the clip "outside the
  box". Shadows are drawn last-to-first and the layer is popped before the background.
  For each shadow:
  - `blur == 0`: `fill` the exact per-corner `RoundedRect` (crisp, exact corners).
  - `blur > 0`: `draw_blurred_rounded_rect(rect, color, r, std_dev = blur / 2)`, where
    `r` is the corner radius when all four corners are equal, otherwise the mean of the
    four fitted shadow radii (Vello only accepts one radius).
- **Inset.** After `backgroundImage`, push a clip layer with the exact padding-box shape.
  For each inset shadow, last to first, call `draw_blurred_rounded_rect_in(padding_rect,
  …, inner_rect, color, r, blur / 2, invert = true)`. `inner_rect` is the padding box
  moved by the offset and shrunk by `spread`. If the shrunk rect is empty, fill the whole
  padding box with the color. With `blur == 0`, fill the even-odd path of padding box
  plus inner rounded rect instead, which gives exact corners.
- **Color.** `shadow.color.unwrap_or_else(|| self.resolved_color(id))`.

*Alternative:* skip the outer clip layer when the background is opaque. Deferred: it
saves one layer per card but adds a second code path. It can come with the
damage-tracking or benchmarking work if layers turn out to cost too much.

### Opacity groups and clipping nodes

The group of a translucent clipping node is currently the border-box shape. If that node
has outer shadows, the group switches to the viewport rect, as for non-clipping nodes, so
the shadows stay visible. The clip on the children is the separate padding-box clip
layer, so content is still clipped.

### Gradients

`gradient_brush(&Gradient, border_box) -> peniko::Gradient`, used by `fill` for
`backgroundImage` and by `stroke` for a gradient `borderColor`. Coordinates are logical
px and the scene transform applies the DPI scale.

- **Linear.** `To` directions are turned into an angle from the box size: the CSS
  "magic corners" rule, where the angle is perpendicular to the diagonal through the other
  two corners. The line length is `|w·sin θ| + |h·cos θ|` and the line is centered on the
  box.
- **Radial.** The center is resolved against the box. The size keyword gives `(rx, ry)`
  (a circle uses one radius, and an ellipse's `*-corner` sizes keep the aspect ratio of
  the matching `*-side` size, as CSS defines). Peniko's radial is circular, so it is built
  with radius `rx`, and `brush_transform` scales y by `ry / rx` about the center. If
  `rx` or `ry` is 0, fill with the last stop color, as CSS does for degenerate gradients.
- **Stops.** Positions are resolved to fractions of the line length (linear) or `rx`
  (radial), then filled in and made monotonic as the spec describes. Fractions above 1
  extend the line or radius, and all offsets are divided by the last one. Fractions below
  0 are cut at 0 by computing the interpolated color there. Gradients use `Extend::Pad`
  and premultiplied alpha interpolation in sRGB.

### Renderer: style compared by value

`shallowEqualStyle` becomes `styleEqual`. It compares keys one by one with a small
recursive `valueEqual` for JSON-like values (primitives, arrays, plain objects). Style
values never contain functions, so plain recursion is enough. The extra cost only applies
to the nested values (grid tracks, shadows, gradients), which are small.

*Alternative:* tell users to hoist constant objects, as the grid change did. Rejected:
inline `boxShadow={{…}}` is the normal way to write it, and every commit would cross the
bridge.

### Types in TypeScript

`protocol.ts` mirrors the types: `CornerRadii`, `BoxShadow`,
`BoxShadowValue = BoxShadow | string | (BoxShadow | string)[]`, `LinearGradient` (a union
that makes `angle` and `to` mutually exclusive), `RadialGradient`, `GradientStop`, and
`Gradient = LinearGradient | RadialGradient` with
`` `linear-gradient(${string})` | `radial-gradient(${string})` ``. Then
`backgroundImage?: Gradient | "none"` and `borderColor?: Color | Gradient`. `Color`
already allows any `#…` string.

## Risks / Trade-offs

- [A blurred shadow with different corner radii uses one averaged radius] → Exact for the
  common uniform case and for `blur: 0`. It is documented in the `boxShadow` doc comment.
  A per-corner approach (four quadrant draws, each clipped) can come later without a
  protocol change.
- [One extra clip layer per node with outer shadows, and one per node with inset shadows]
  → Acceptable for typical UIs (tens of shadowed cards). Measure with the planned
  `criterion` benchmarks before optimizing.
- [Gradient geometry uses the border box, while CSS uses the padding box by default
  (`background-origin`)] → The difference only shows with thick borders. Using the border
  box keeps background and border gradients aligned. It is documented in the spec.
- [The hand-written parser may accept or reject edge cases differently from browsers] →
  The grammar is narrow and spec'd. Anything outside it fails loudly, so there are no
  silent misparses.
- [`borderRadius` changes from `f32` to `CornerRadii`] → Not a wire break: numbers still
  decode, and a uniform radius serializes as a number. Rust callers that build `Style`
  directly (tests) need `CornerRadii::all(r)`.

## Migration Plan

None. Existing styles decode and paint as before. Rollback means reverting the PR.
