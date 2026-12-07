# Tasks

## 1. Protocol: radii, colors, shadows

- [x] 1.1 Accept `#rgba` in `Color` (`crates/core-protocol/src/style.rs`) and add the "Short hex color with alpha" test; verify with `cargo test -p core-protocol`
- [x] 1.2 Add `CornerRadii` (number or `{ topLeft, topRight, bottomRight, bottomLeft }`, serializes as a number when uniform), change `Style.border_radius` to it, add the four `border*Radius` longhands and `Style::corner_radii()`; update existing callers (`CornerRadii::all`) and add tests for "Uniform radius", "Top corners only" and "Longhand overrides the shorthand"; verify with `cargo test -p core-protocol -p ui-engine`
- [x] 1.3 Create `crates/core-protocol/src/css.rs` with the top-level comma splitter, the length/color/angle token readers and the shadow-list parser; unit-test the "CSS shadow list", "Inset keyword", "No shadow" and "Unsupported shadow syntax" scenarios; verify with `cargo test -p core-protocol css`
- [x] 1.4 Add `BoxShadow` and `Style.box_shadow` (object, string or array of either, flattened; `"none"` → empty; negative `blur` rejected) and tests for "Shadow object", "Several shadows", "Negative blur" and the "String round trip" serialization; verify with `cargo test -p core-protocol`

## 2. Protocol: gradients and mirror

- [x] 2.1 Add `LengthPercentage`, `ColorStop`, `LinearDirection`, `Gradient` (`Linear`/`Radial`, tagged by `"type"`, at least 2 stops, `angle`/`to` conflict rejected) and the object-form tests for "Angle", "Corner direction", "Conflicting direction", "Circle at a corner", "Unsupported size", "Positioned stop" and "Too few stops"; verify with `cargo test -p core-protocol`
- [x] 2.2 Extend `css.rs` with `linear-gradient(...)`/`radial-gradient(...)` parsing and test "Linear string" (equal to the object form), "Radial string" and "Unsupported gradient syntax"; verify with `cargo test -p core-protocol css`
- [x] 2.3 Add `Style.background_image` (`"none"` → `None`) and the `Paint` type for `border_color`; test "No background image", "Gradient border", "Shadow and gradient", move the "Unknown property" test to `textShadow`, and add a wire-format test in `lib.rs` for a batch using every new property; verify with `cargo test -p core-protocol`
- [x] 2.4 Mirror every new type and field in `packages/react-renderer/src/protocol.ts` (`CornerRadii`, longhands, `BoxShadow`/`BoxShadowValue`, linear/radial gradient unions with template-literal string forms, `backgroundImage`, `borderColor: Color | Gradient`), with doc comments noting the averaged-radius limit for blurred shadows; verify with `pnpm typecheck`

## 3. Rendering: radii and gradients

- [x] 3.1 Add `fit_radii` in `crates/ui-engine/src/paint.rs` and use the fitted per-corner radii for the fill, the stroke (`r - border/2`) and the padding-box clip (`r - border`); add `paint_tests.rs` cases for "Per-corner radii", "Per-corner clip", "Pill shape" and "Unequal radii keep their proportion", keeping the existing radius tests passing; verify with `cargo test -p ui-engine`
- [x] 3.2 Add `gradient_brush` (linear angle and magic-corner `to`, radial center/shape/size with the y-scale brush transform, stop fill-in and monotonic fix-up, normalization of out-of-range positions, `Extend::Pad`, premultiplied sRGB) with unit tests on the resulting peniko gradients for "Horizontal gradient", "Corner gradient on a wide box", "Closest-side circle", "Evenly spaced stops", "Hard edge" and "Fade to transparent"; verify with `cargo test -p ui-engine`
- [x] 3.3 Paint `backgroundImage` over `backgroundColor` and stroke gradient `borderColor`s; add paint tests for "Gradient over a color" and "Gradient border"; verify with `cargo test -p ui-engine`

## 4. Rendering: shadows

- [x] 4.1 Paint outer shadows (even-odd clip layer outside the border box, last-to-first order, exact shape for `blur: 0`, `draw_blurred_rounded_rect` with `std_dev = blur / 2` otherwise, default color from `resolved_color`); add paint tests for "Card shadow", "Shadow under a translucent background", "Shadow without color" and "Shadow layering", and a case where an ancestor's clip cuts a shadow ("Clipped by an ancestor"); verify with `cargo test -p ui-engine`
- [x] 4.2 Paint inset shadows (padding-box clip layer, `draw_blurred_rounded_rect_in` with `invert`, even-odd fill for `blur: 0`, full fill when the spread empties the inner rect) between `backgroundImage` and the border; add paint tests for "Inner ring", "Inner top shadow" and "Inset shadow under the border"; verify with `cargo test -p ui-engine`
- [x] 4.3 Use the viewport-sized group for translucent clipping nodes that have outer shadows; add a paint test for "Translucent clipping card with a shadow" and keep "Translucent clipping card" passing; update the `paint()` doc comment to describe the per-node paint order; verify with `cargo test -p ui-engine`

## 5. Renderer and demo

- [x] 5.1 Replace `shallowEqualStyle` in `packages/react-renderer/src/host-config.ts` with by-value style comparison and add vitest cases for "Inline shadow object" and "Nested value change" next to the existing prop-update tests; verify with `pnpm test`
- [x] 5.2 Use the new properties in `packages/app-ui` (a `boxShadow` on the card, a gradient `backgroundImage` on the primary button, top-only radii somewhere visible); verify with `pnpm build` and by inspecting a PNG from `cargo run -p app-shell -- --headless --render-png <scratch dir>`

## 6. Docs and verification

- [x] 6.1 Tick the "Per-corner radii, shadows, gradients" item in `TASKS.md`, add the new properties and both wire forms to the style list in `README.md`, and add a short note to `ARCHITECTURE.md` (CSS strings parsed in `core-protocol`, the averaged-radius limit for blurred shadows, gradients laid out in the border box); verify with `git diff`
- [x] 6.2 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR before merging.
