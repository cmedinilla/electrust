# ui-protocol Specification

## Purpose

Defines the contract between the JavaScript side (React renderer inside V8) and the
native side (scene tree, layout, renderer): the UI mutation commands sent from JS to
Rust, the UI events sent from Rust to JS, and the engine-agnostic style values. The
Rust source of truth is `crates/core-protocol`; the TypeScript mirror is
`packages/react-renderer/src/protocol.ts`.

## Requirements

### Requirement: UI mutation commands

The protocol SHALL define exactly these mutation commands, each encoded as an object
tagged by an `op` field with camelCase names: `createNode` (`id`, `kind`, optional
`props`), `updateProps` (`id`, `props`), `appendChild` (`parent`, `child`),
`insertBefore` (`parent`, `child`, `before`), `removeChild` (`parent`, `child`),
`setText` (`id`, `text`) and `scrollTo` (`id`, optional `x`, optional `y`).

#### Scenario: Deserializing a batch produced by JS
- **WHEN** Rust receives `[{ "op": "createNode", "id": 1, "kind": "box" }, { "op": "appendChild", "parent": 0, "child": 1 }]`
- **THEN** it decodes a batch of two commands, `CreateNode { id: 1, kind: Box, props: default }` and `AppendChild { parent: 0, child: 1 }`

#### Scenario: Omitted props default to empty
- **WHEN** a `createNode` command has no `props` field
- **THEN** the node is created with an empty style and no listeners

#### Scenario: Scroll on one axis
- **WHEN** Rust receives `{ "op": "scrollTo", "id": 5, "y": 120 }`
- **THEN** it decodes to a scroll command for node 5 with no x and a y of 120

### Requirement: Batches

A batch (`UiBatch`) SHALL be an ordered list of mutation commands representing one React
commit, and SHALL be applied in order.

#### Scenario: Batch order is preserved
- **WHEN** a batch contains `createNode` for id 1 followed by `appendChild` of 1 into 0
- **THEN** the node exists before it is appended

### Requirement: Node identity and the root

Node ids SHALL be unsigned 32-bit integers allocated by the JS side, unique across all
windows. Each window SHALL have its own implicit root container with id `0`
(`ROOT_NODE_ID`), which always exists natively while the window exists and is never
created through `createNode`.

#### Scenario: Appending to the root
- **WHEN** JS sends `{ "op": "appendChild", "parent": 0, "child": 5 }` in a batch for window 2
- **THEN** node 5 becomes a child of window 2's root container

### Requirement: Node kinds

The protocol SHALL support the node kinds `box` (container), `text` (text container)
and `rawText` (a string run created for text children).

#### Scenario: Unknown kind is rejected
- **WHEN** a `createNode` command has `"kind": "div"`
- **THEN** deserialization of the batch fails

### Requirement: Serializable props and listeners

Props crossing the bridge SHALL contain only `style`, `listeners` (the list of event kinds
the node has handlers for) and an optional `testId`. Functions SHALL NOT be serialized.

#### Scenario: A clickable box
- **WHEN** a node has an `onClick` handler in React
- **THEN** its wire props contain `"listeners": ["click"]` and no function values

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

### Requirement: Layout style properties

The style SHALL support these layout properties: `width`, `height`, `minWidth`,
`minHeight`, `flexDirection`, `flexGrow`, `flexShrink`, `alignItems`,
`justifyContent`, `gap`, `padding` and `margin`.

#### Scenario: Flex direction values
- **WHEN** a style has `"flexDirection": "row-reverse"`
- **THEN** it decodes to the row-reverse direction; the accepted values are `row`, `column`, `row-reverse` and `column-reverse`

#### Scenario: Justify content values
- **WHEN** a style has `"justifyContent": "space-between"`
- **THEN** it decodes; the accepted values are `flex-start`, `flex-end`, `center`, `space-between`, `space-around` and `space-evenly`

### Requirement: Paint and text style properties

The style SHALL support the paint properties `backgroundColor`, `backgroundImage`,
`borderRadius`, `borderTopLeftRadius`, `borderTopRightRadius`, `borderBottomRightRadius`,
`borderBottomLeftRadius`, `borderWidth`, `borderColor`, `boxShadow`, `opacity`,
`overflow`, `selectionColor` and `caretColor`, and the text properties `color`,
`fontSize`, `fontFamily`, `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing`,
`textAlign`, `direction`, `lang` and `userSelect`.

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

#### Scenario: Direction and language
- **WHEN** a style has `"direction": "rtl", "lang": "ar"`
- **THEN** both fields decode and are available to the text engine

#### Scenario: Selection styles
- **WHEN** a style has `"userSelect": "text", "selectionColor": "#ffcc0080", "caretColor": "#000000"`
- **THEN** every field decodes; `userSelect` accepts only `"none"` and `"text"`, and the colors accept the same forms as `color`

### Requirement: Unknown style properties

Style properties that the protocol does not define SHALL be ignored, not rejected.

#### Scenario: Unknown property
- **WHEN** a style contains `"textShadow": "..."`
- **THEN** the remaining properties of the style are still decoded

### Requirement: UI events

Native-to-JS events SHALL carry `window` (the window id), `target` (node id), `kind`
(`click`, `pointerDown`, `pointerUp`, `pointerEnter`, `pointerLeave`, `scroll`,
`selectionChange`), `x` and `y` in logical pixels relative to that window, and an
optional `button` (`primary`, `secondary`, `auxiliary`). A `scroll` event SHALL also
carry `scrollX` and `scrollY`, the target's new scroll offset; its `x` and `y` SHALL be
the pointer position when input caused it, and 0 otherwise.

#### Scenario: Serializing a click
- **WHEN** Rust serializes a primary click on node 4 at (1, 2) in the main window
- **THEN** the JSON is `{"window":0,"target":4,"kind":"click","x":1.0,"y":2.0,"button":"primary"}`

#### Scenario: Serializing a scroll
- **WHEN** Rust serializes a scroll of node 5 in the main window to offset (0, 120), caused by `scrollTo`
- **THEN** the JSON is `{"window":0,"target":5,"kind":"scroll","x":0.0,"y":0.0,"scrollX":0.0,"scrollY":120.0}`

### Requirement: Window identity

Windows SHALL be identified by unsigned 32-bit ids (`WindowId`) allocated by the JS
side. Id `0` (`MAIN_WINDOW_ID`) SHALL be reserved for the main window, which the native
side opens at startup.

#### Scenario: Main window
- **WHEN** a batch targets window `0`
- **THEN** it applies to the main window's scene tree

### Requirement: Window options

Opening a window SHALL accept options with an optional `title` (string), `width` and
`height` (positive logical pixels). Missing fields SHALL default to the title
`"Electrust"` and a size of 800x600.

#### Scenario: Partial options
- **WHEN** a window is opened with `{ "title": "Details" }`
- **THEN** it decodes to the title "Details" with width 800 and height 600

#### Scenario: Invalid size
- **WHEN** a window is opened with `{ "width": 0 }`
- **THEN** decoding fails

### Requirement: Window events

Native-to-JS window events SHALL carry `window` and `kind`. The only kind SHALL be
`closed`, sent when the native side closed a window that JS did not ask to close.

#### Scenario: Serializing a close
- **WHEN** Rust serializes the closing of window 2
- **THEN** the JSON is `{"window":2,"kind":"closed"}`

### Requirement: Protocol parity between Rust and TypeScript

Every type in `crates/core-protocol` SHALL have an equivalent in
`packages/react-renderer/src/protocol.ts` with the same wire format.

#### Scenario: Adding a command
- **WHEN** a new command variant is added in Rust
- **THEN** the same variant is added to the TypeScript `UiCommand` union, and a wire-format test covers it

### Requirement: Font weight values

`fontWeight` SHALL accept a number from 1 to 1000, or the keywords `"normal"` (400) and
`"bold"` (700). Other values SHALL make the command fail to decode.

#### Scenario: Keyword weight
- **WHEN** a style has `"fontWeight": "bold"`
- **THEN** it decodes to weight 700

#### Scenario: Out of range
- **WHEN** a style has `"fontWeight": 0`
- **THEN** deserialization fails with a font weight error

### Requirement: Font style and alignment values

`fontStyle` SHALL accept `"normal"` and `"italic"`. `textAlign` SHALL accept `"start"`,
`"end"`, `"left"`, `"right"` and `"center"`. Other values SHALL make the command fail to
decode.

#### Scenario: Italic
- **WHEN** a style has `"fontStyle": "italic"`
- **THEN** it decodes to the italic style

#### Scenario: Unsupported alignment
- **WHEN** a style has `"textAlign": "justify"`
- **THEN** deserialization fails

### Requirement: Text metric values

`fontFamily` SHALL be a string (a comma-separated family list). `lineHeight` SHALL be a
positive number of logical pixels. `letterSpacing` SHALL be a number of logical pixels,
negative values allowed.

#### Scenario: Line height in pixels
- **WHEN** a style has `"fontSize": 16, "lineHeight": 24`
- **THEN** `lineHeight` decodes to 24 logical pixels, not to a multiplier

#### Scenario: Negative line height
- **WHEN** a style has `"lineHeight": -4`
- **THEN** deserialization fails

### Requirement: Display values

The style SHALL support a `display` property that accepts `"flex"`, the default,
`"grid"` and `"none"`. Values the protocol does not define SHALL fail decoding like other
invalid enum values.

#### Scenario: Hidden node
- **WHEN** a style has `"display": "none"`
- **THEN** it decodes to the hidden display value, and serializing it back produces `"display":"none"`

#### Scenario: Grid node
- **WHEN** a style has `"display": "grid"`
- **THEN** it decodes to the grid display value, and serializing it back produces `"display":"grid"`

#### Scenario: Unsupported value
- **WHEN** a style has `"display": "inline"`
- **THEN** decoding fails

### Requirement: Grid style properties

The style SHALL support `gridTemplateColumns`, `gridTemplateRows` and `gridAutoRows`
(arrays of grid tracks), `gridColumn` and `gridRow` (grid placements), and `rowGap` and
`columnGap` (numbers in logical px).

#### Scenario: Grid container
- **WHEN** a style has `"display": "grid", "gridTemplateColumns": [200, "1fr", "1fr"], "columnGap": 8`
- **THEN** it decodes to a grid with three column tracks and a column gap of 8

#### Scenario: Placement
- **WHEN** a style has `"gridColumn": { "start": 1, "span": 2 }, "gridRow": 3`
- **THEN** it decodes to a column placement starting at line 1 spanning 2 tracks, and a row placement starting at line 3

### Requirement: Grid track values

A grid track SHALL be a number (logical px), a percentage string (`"25%"`), a flex
fraction string (`"1fr"`, `"0.5fr"`), `"auto"`, `"min-content"`, `"max-content"`, or an
object `{ "min": <track>, "max": <track> }` meaning `minmax(min, max)`. A flex fraction
SHALL NOT be used as a `min`. Any other value SHALL fail decoding.

#### Scenario: Minmax track
- **WHEN** a track is `{ "min": 100, "max": "1fr" }`
- **THEN** it decodes to a track at least 100px wide that takes one share of the free space

#### Scenario: Invalid tracks
- **WHEN** a track is `"repeat(3, 1fr)"`, `"-1fr"` or `{ "min": "1fr", "max": 100 }`
- **THEN** decoding fails

### Requirement: Grid placement values

A grid placement SHALL be either a positive or negative integer line number, meaning the
start line, or an object with optional integer `start` and `end` lines and an optional
positive integer `span`. Line `0`, `span: 0` and lines or spans beyond 16 bits SHALL fail
decoding.

#### Scenario: Negative line
- **WHEN** a placement is `{ "start": 1, "end": -1 }`
- **THEN** it decodes to an item spanning from the first to the last explicit line

### Requirement: Positioning style properties

The style SHALL support `position` (`"relative"`, the default, or `"absolute"`), the
offsets `top`, `right`, `bottom` and `left` (each a style dimension), the shorthand
`inset` (a dimension for all four edges, or an object with optional `top`, `right`,
`bottom`, `left` dimensions) and `zIndex` (an integer, default 0).

#### Scenario: Pinned to a corner
- **WHEN** a style has `"position": "absolute", "top": 0, "right": "10%", "zIndex": 2`
- **THEN** it decodes to absolute positioning with a top offset of 0, a right offset of 10% and z-index 2

#### Scenario: Inset shorthand
- **WHEN** a style has `"inset": 0`
- **THEN** all four offsets decode to 0

#### Scenario: Edge overrides the shorthand
- **WHEN** a style has `"inset": 0, "left": 20`
- **THEN** the left offset is 20 and the other three are 0

#### Scenario: Invalid values
- **WHEN** a style has `"position": "fixed"` or `"zIndex": 1.5`
- **THEN** decoding fails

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

### Requirement: Font face descriptors

A font face descriptor SHALL have a required non-empty `family` string, a required `src`
string, an optional `weight` (the same values as `fontWeight`) and an optional `style`
(`"normal"` or `"italic"`). `src` SHALL be a relative path with `/` separators. A
descriptor whose `src` is empty, absolute, or contains a `..` segment SHALL fail to
decode.

#### Scenario: Minimal descriptor
- **WHEN** a descriptor `{ "family": "Inter", "src": "fonts/Inter-Regular.ttf" }` is decoded
- **THEN** it decodes with family `Inter`, that path, and no weight or style override

#### Scenario: Weight and style override
- **WHEN** a descriptor has `"weight": "bold", "style": "italic"`
- **THEN** it decodes with weight 700 and the italic style

#### Scenario: Path outside the bundle
- **WHEN** a descriptor has `"src": "../secrets/font.ttf"` or `"src": "/usr/share/fonts/a.ttf"`
- **THEN** decoding fails

#### Scenario: Empty family
- **WHEN** a descriptor has `"family": ""`
- **THEN** decoding fails

### Requirement: Direction and language values

`direction` SHALL accept `"ltr"`, `"rtl"` and `"auto"`. `lang` SHALL be a BCP 47 language
tag: one or more subtags of 1 to 8 ASCII letters or digits, separated by `-`, the first
made of letters only. Other values SHALL make the command fail to decode.

#### Scenario: Region and script subtags
- **WHEN** a style has `"lang": "zh-Hant-TW"`
- **THEN** it decodes with that tag

#### Scenario: Malformed language
- **WHEN** a style has `"lang": "en_US"` or `"lang": ""`
- **THEN** deserialization fails

#### Scenario: Unsupported direction
- **WHEN** a style has `"direction": "ttb"`
- **THEN** deserialization fails

### Requirement: Selection change event fields

A `selectionChange` event SHALL carry `selectionStart` and `selectionEnd` (UTF-16
offsets) when its target has a selection, and neither field when the selection was
cleared.

#### Scenario: Serializing a selection change
- **WHEN** Rust serializes a selection of offsets 6 to 11 in node 7 of the main window, caused by the pointer at (40, 12)
- **THEN** the JSON is `{"window":0,"target":7,"kind":"selectionChange","x":40.0,"y":12.0,"selectionStart":6,"selectionEnd":11}`

#### Scenario: Serializing a cleared selection
- **WHEN** Rust serializes the clearing of node 7's selection
- **THEN** the JSON has `"kind":"selectionChange"` and no `selectionStart` or `selectionEnd` field

### Requirement: Set selection command

`setSelection` SHALL carry `id` and optional non-negative integer `start` and `end`
(UTF-16 offsets). With both present it SHALL ask to select that range in the paragraph
rooted at `id`; with both missing it SHALL ask to clear that paragraph's selection. A
command with only one of them SHALL fail to decode.

#### Scenario: Select a range
- **WHEN** a batch contains `{ "op": "setSelection", "id": 7, "start": 0, "end": 5 }`
- **THEN** it decodes to a selection request for node 7 from 0 to 5

#### Scenario: Clear
- **WHEN** a batch contains `{ "op": "setSelection", "id": 7 }`
- **THEN** it decodes to a clear request for node 7

#### Scenario: Half a range
- **WHEN** a batch contains `{ "op": "setSelection", "id": 7, "start": 2 }`
- **THEN** deserialization fails
