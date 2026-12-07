# Proposal

## Why

Boxes today can only have one corner radius, a flat fill and a flat border. Common UI
(cards that lift off the page, tabs with only the top corners rounded, buttons and
headers with gradients) cannot be drawn. Vello already offers analytic blurred rounded
rects (outer and inset) and linear and radial gradients, but the protocol has no way to
ask for them. This is the open Phase 2 item "Per-corner radii, shadows, gradients".

## What Changes

- **Per-corner radii.** `borderRadius` accepts a number (all corners) or
  `{ topLeft, topRight, bottomRight, bottomLeft }`. The longhands `borderTopLeftRadius`,
  `borderTopRightRadius`, `borderBottomRightRadius` and `borderBottomLeftRadius` override
  it per corner. Radii that do not fit the box are scaled down together, as in CSS. Fills,
  borders, overflow clips and shadows all use the per-corner shape.
- **Box shadows.** `boxShadow` accepts one shadow or a list. Each shadow has an x/y
  offset, a blur radius, a spread, a color and an optional `inset` flag. Each shadow can
  be written as an object (`{ offsetX, offsetY, blur, spread, color, inset }`) or as a CSS
  string (`"0 2px 8px #0003, inset 0 1px 0 #fff"`). `"none"` means no shadow. Outer
  shadows are drawn under the node's background and only outside its border box. Inset
  shadows are drawn inside its padding box, over the background and under the border.
  Blur is Vello's analytic gaussian.
- **Gradients.** A new `backgroundImage` property takes a linear or radial gradient. It is
  drawn over `backgroundColor`. Gradients come in an object form (`{ type: "linear",
  angle | to, stops }`, `{ type: "radial", shape, size, center, stops }`) and a CSS string
  form (`"linear-gradient(135deg, #4c6ef5, #15aabf 80%)"`,
  `"radial-gradient(circle at top left, #fff, #0000)"`). Stops are a color plus an
  optional position. Stops without a position are spread out as in CSS.
- **Gradient borders.** `borderColor` accepts a gradient as well as a color.
- **Colors** also accept the 4-digit `#rgba` form, so translucent shadow colors like
  `#0003` can be written in short form.
- **Renderer:** style objects and arrays are compared by value. An inline
  `boxShadow={{...}}` or gradient that is the same on every render no longer sends an
  `updateProps`.
- The "Unknown style properties" example currently uses `boxShadow`. It switches to a
  property the protocol still does not define.

Out of scope: `rgba()`/named colors, `repeating-*` and conic gradients, gradients as text
fill, per-side border widths and colors, elliptical (`a / b`) corner radii, a separate
`backgroundGradient` stack (only one `backgroundImage` layer), and changes to
hit-testing (hit areas stay the full layout rect).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-protocol`: adds `#rgba` to "Style values". Adds `boxShadow` and `backgroundImage`
  and the per-corner radius properties to "Paint and text style properties". Changes the
  example in "Unknown style properties". Adds requirements for corner radius values,
  shadow values (object and CSS string), gradient values (object and CSS string) and
  border paint values.
- `rendering`: "Box painting" uses per-corner radii, draws `backgroundImage` over
  `backgroundColor` and strokes gradient borders. "Overflow clipping" uses per-corner
  inner radii. "Clipping with opacity" keeps outer shadows outside the clip and inside
  the group. Adds requirements for outer shadows, inset shadows, gradient geometry and the
  paint order inside a node.
- `react-renderer`: "Minimal prop updates" compares style values by value, so nested
  objects and arrays with the same content count as unchanged.

## Impact

- `crates/core-protocol/src/style.rs`: new `CornerRadii`, `BoxShadow`, `Gradient`
  (`Linear`/`Radial`), `ColorStop` and `Paint` (color or gradient) types. A small parser
  for the CSS strings. `#rgba` support in `Color`. Wire-format tests.
- `packages/react-renderer/src/protocol.ts`: mirrored types, including template-literal
  string types for the CSS forms. `host-config.ts`: compare style values by value.
- `crates/ui-engine/src/paint.rs`: per-corner shapes, shadow drawing with
  `draw_blurred_rounded_rect_in`, gradient brushes (`peniko::Gradient`), and a wider
  opacity group for clipping nodes that have outer shadows. No change to layout or
  hit-testing.
- `packages/app-ui`: the demo card and buttons use a shadow and a gradient, so
  `--render-png` and the window show the feature.
- No new dependencies: `vello::peniko` and `vello::kurbo` already provide everything.
