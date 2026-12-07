# Spec Delta

## MODIFIED Requirements

### Requirement: Style values

Style dimensions SHALL accept a number (logical pixels), a string number with an optional
`px` suffix, a percentage string (`"50%"`, stored as the fraction `0.5`) or `"auto"`. Edge
values (`padding`, `margin`) SHALL accept a single number for all edges or an object with
optional `top`, `right`, `bottom`, `left` (missing edges are `0`). Colors SHALL accept
`#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`. Every style field SHALL be optional.

#### Scenario: Percentage dimension
- **WHEN** a style has `"height": "50%"`
- **THEN** it decodes to `Dimension::Percent(0.5)`

#### Scenario: Short hex color
- **WHEN** a style has `"backgroundColor": "#f00"`
- **THEN** it decodes to the opaque color red (255, 0, 0, 255)

#### Scenario: Short hex color with alpha
- **WHEN** a style has `"backgroundColor": "#0003"`
- **THEN** it decodes to black with alpha 51 (0, 0, 0, 51)

#### Scenario: Invalid color
- **WHEN** a style has `"backgroundColor": "red"`
- **THEN** deserialization fails with a color parse error

### Requirement: Paint and text style properties

The style SHALL support the paint properties `backgroundColor`, `backgroundImage`,
`borderRadius`, `borderTopLeftRadius`, `borderTopRightRadius`, `borderBottomRightRadius`,
`borderBottomLeftRadius`, `borderWidth`, `borderColor`, `boxShadow`, `opacity` and
`overflow`, and the text properties `color`, `fontSize`, `fontFamily`, `fontWeight`,
`fontStyle`, `lineHeight`, `letterSpacing` and `textAlign`.

#### Scenario: Border
- **WHEN** a style has `"borderWidth": 1, "borderColor": "#e3e6eb"`
- **THEN** both fields decode and are available to the renderer

#### Scenario: Shadow and gradient
- **WHEN** a style has `"boxShadow": "0 2px 8px #0003", "backgroundImage": "linear-gradient(#fff, #eee)"`
- **THEN** both fields decode and are available to the renderer

#### Scenario: Full text style
- **WHEN** a style has `"fontFamily": "Inter, sans-serif", "fontWeight": 600, "fontStyle": "italic", "lineHeight": 24, "letterSpacing": 0.5, "textAlign": "center"`
- **THEN** every field decodes and is available to the text engine

#### Scenario: Overflow values
- **WHEN** a style has `"overflow": "scroll"`
- **THEN** it decodes to scrolling overflow; the accepted values are `visible`, `hidden` and `scroll`, and any other value fails decoding like other invalid enum values

### Requirement: Unknown style properties

Style properties that the protocol does not define SHALL be ignored, not rejected.

#### Scenario: Unknown property
- **WHEN** a style contains `"textShadow": "..."`
- **THEN** the remaining properties of the style are still decoded

## ADDED Requirements

### Requirement: Corner radius values

`borderRadius` SHALL accept a number (all four corners) or an object with optional
`topLeft`, `topRight`, `bottomRight` and `bottomLeft` numbers in logical px, where missing
corners are `0`. Each longhand `border<Corner>Radius` SHALL override that corner of
`borderRadius`.

#### Scenario: Uniform radius
- **WHEN** a style has `"borderRadius": 8`
- **THEN** all four corners have radius 8

#### Scenario: Top corners only
- **WHEN** a style has `"borderRadius": { "topLeft": 12, "topRight": 12 }`
- **THEN** the top corners have radius 12 and the bottom corners 0

#### Scenario: Longhand overrides the shorthand
- **WHEN** a style has `"borderRadius": 8, "borderBottomLeftRadius": 0`
- **THEN** the bottom-left corner has radius 0 and the other three 8

### Requirement: Box shadow values

`boxShadow` SHALL accept a shadow object, a CSS shadow string, or an array of shadow
objects and CSS shadow strings, flattened in order into one list. A shadow object has
optional `offsetX`, `offsetY`, `blur` and `spread` numbers in logical px (default 0), an
optional `color` and an optional boolean `inset` (default false). A negative `blur` SHALL
fail decoding.

#### Scenario: Shadow object
- **WHEN** a style has `"boxShadow": { "offsetY": 4, "blur": 12, "color": "#00000040" }`
- **THEN** it decodes to one outer shadow with offset (0, 4), blur 12, spread 0 and that color

#### Scenario: Several shadows
- **WHEN** a style has `"boxShadow": [{ "blur": 2 }, "inset 0 1px #fff"]`
- **THEN** it decodes to two shadows in that order, the second one inset

#### Scenario: Negative blur
- **WHEN** a shadow has `"blur": -1`
- **THEN** decoding fails

### Requirement: Box shadow strings

A CSS shadow string SHALL be `"none"` (no shadows) or a comma-separated list of shadows.
Each shadow SHALL contain 2 to 4 lengths (offset x, offset y, blur, spread) and MAY add
the keyword `inset` and one hex color, each before or after the lengths. A length SHALL
be a number with an optional `px` suffix. Any other token or unit SHALL fail decoding.

#### Scenario: CSS shadow list
- **WHEN** a style has `"boxShadow": "0 1px 2px #0002, 0 8px 24px -4px #0003"`
- **THEN** it decodes to two outer shadows, the second with blur 24 and spread -4

#### Scenario: Inset keyword
- **WHEN** a style has `"boxShadow": "inset 0 0 0 1px #e3e6eb"`
- **THEN** it decodes to one inset shadow with spread 1 and no blur

#### Scenario: No shadow
- **WHEN** a style has `"boxShadow": "none"`
- **THEN** it decodes to an empty shadow list

#### Scenario: Unsupported shadow syntax
- **WHEN** a shadow string is `"0 2em 4px #000"`, `"2px #000"` or `"0 2px 4px rgba(0,0,0,.2)"`
- **THEN** decoding fails

### Requirement: Shadow color default

A shadow without a color SHALL use the node's resolved text `color` (inherited from its
ancestors, black by default), like CSS `currentColor`.

#### Scenario: Shadow without color
- **WHEN** a box with `"color": "#ff0000"` has `"boxShadow": "0 2px 4px"`
- **THEN** the shadow is drawn in red

### Requirement: Linear gradient values

A linear gradient object SHALL be `{ "type": "linear", "stops": [...] }` with either an
optional `angle` in degrees (0 points up, 90 right) or an optional `to` side or corner:
`"top"`, `"right"`, `"bottom"`, `"left"` or two of them such as `"top right"`. With
neither, it SHALL point to the bottom. Giving both SHALL fail decoding.

#### Scenario: Angle
- **WHEN** a gradient is `{ "type": "linear", "angle": 90, "stops": ["#000", "#fff"] }`
- **THEN** it decodes to a left-to-right gradient from black to white

#### Scenario: Corner direction
- **WHEN** a gradient is `{ "type": "linear", "to": "bottom left", "stops": ["#000", "#fff"] }`
- **THEN** it decodes to a gradient toward the bottom-left corner

#### Scenario: Conflicting direction
- **WHEN** a gradient has both `"angle": 45` and `"to": "top"`
- **THEN** decoding fails

### Requirement: Radial gradient values

A radial gradient object SHALL be `{ "type": "radial", "stops": [...] }` with an
optional `shape` (`"ellipse"`, the default, or `"circle"`), an optional `size`
(`"closest-side"`, `"closest-corner"`, `"farthest-side"` or `"farthest-corner"`, the
default) and an optional `center` `{ x, y }` of px or percentage dimensions (default
`50%` each).

#### Scenario: Circle at a corner
- **WHEN** a gradient is `{ "type": "radial", "shape": "circle", "center": { "x": 0, "y": 0 }, "stops": ["#fff", "#0000"] }`
- **THEN** it decodes to a circular gradient centered on the top-left corner

#### Scenario: Unsupported size
- **WHEN** a radial gradient has `"size": "cover"` or a center of `"auto"`
- **THEN** decoding fails

### Requirement: Gradient color stops

A gradient SHALL have at least two color stops. A stop SHALL be a color or an object
`{ "color", "position"? }`, where `position` is a px number or a percentage string along
the gradient line.

#### Scenario: Positioned stop
- **WHEN** a stop is `{ "color": "#4c6ef5", "position": "30%" }`
- **THEN** it decodes to that color at 30% of the gradient line

#### Scenario: Too few stops
- **WHEN** a gradient has a single stop
- **THEN** decoding fails

### Requirement: Gradient strings

A gradient SHALL also accept a CSS string `linear-gradient(...)` or `radial-gradient(...)`.
The linear form takes an optional angle (`deg`, `rad`, `grad`, `turn`) or `to <side or
corner>`. The radial form takes an optional shape and/or size keyword and `at <position>`.
Each stop is a hex color with an optional length or percentage. Other syntax SHALL fail.

#### Scenario: Linear string
- **WHEN** a style has `"backgroundImage": "linear-gradient(135deg, #4c6ef5, #15aabf 80%)"`
- **THEN** it decodes to the same gradient as `{ "type": "linear", "angle": 135, "stops": ["#4c6ef5", { "color": "#15aabf", "position": "80%" }] }`

#### Scenario: Radial string
- **WHEN** a style has `"backgroundImage": "radial-gradient(circle closest-side at 25% 75%, #fff, #000)"`
- **THEN** it decodes to a circular, closest-side gradient centered at (25%, 75%)

#### Scenario: Unsupported gradient syntax
- **WHEN** a gradient string is `"repeating-linear-gradient(#000, #fff)"`, `"conic-gradient(#000, #fff)"` or `"linear-gradient(#000, 30%, #fff)"`
- **THEN** decoding fails

### Requirement: Background image values

`backgroundImage` SHALL accept a gradient (object or string) or `"none"`, which means no
image.

#### Scenario: No background image
- **WHEN** a style has `"backgroundImage": "none"`
- **THEN** it decodes to no background image

### Requirement: Border paint values

`borderColor` SHALL accept a color or a gradient (object or string).

#### Scenario: Gradient border
- **WHEN** a style has `"borderWidth": 2, "borderColor": "linear-gradient(90deg, #f00, #00f)"`
- **THEN** the border paint decodes to that gradient

### Requirement: Normalized serialization

Serializing a decoded style SHALL produce the object forms: shadows as an array of shadow
objects, gradients as gradient objects, and `borderRadius` as a number when its four
corners are equal, otherwise as an object. Decoding that output SHALL produce an equal
style.

#### Scenario: String round trip
- **WHEN** `"boxShadow": "0 2px 8px #0003"` is decoded and serialized
- **THEN** the output's `boxShadow` is an array with one object whose `offsetX` is 0, `offsetY` 2, `blur` 8, `spread` 0, `color` `"#00000033"` and `inset` false, and decoding it again gives an equal style
