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
`insertBefore` (`parent`, `child`, `before`), `removeChild` (`parent`, `child`) and
`setText` (`id`, `text`).

#### Scenario: Deserializing a batch produced by JS
- **WHEN** Rust receives `[{ "op": "createNode", "id": 1, "kind": "box" }, { "op": "appendChild", "parent": 0, "child": 1 }]`
- **THEN** it decodes a batch of two commands, `CreateNode { id: 1, kind: Box, props: default }` and `AppendChild { parent: 0, child: 1 }`

#### Scenario: Omitted props default to empty
- **WHEN** a `createNode` command has no `props` field
- **THEN** the node is created with an empty style and no listeners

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
`#rgb`, `#rrggbb` or `#rrggbbaa`. Every style field SHALL be optional.

#### Scenario: Percentage dimension
- **WHEN** a style has `"height": "50%"`
- **THEN** it decodes to `Dimension::Percent(0.5)`

#### Scenario: Short hex color
- **WHEN** a style has `"backgroundColor": "#f00"`
- **THEN** it decodes to the opaque color red (255, 0, 0, 255)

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

The style SHALL support the paint properties `backgroundColor`, `borderRadius`,
`borderWidth`, `borderColor`, `opacity` and `overflow`, and the text properties `color`, `fontSize`,
`fontFamily`, `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing` and `textAlign`.

#### Scenario: Border
- **WHEN** a style has `"borderWidth": 1, "borderColor": "#e3e6eb"`
- **THEN** both fields decode and are available to the renderer

#### Scenario: Full text style
- **WHEN** a style has `"fontFamily": "Inter, sans-serif", "fontWeight": 600, "fontStyle": "italic", "lineHeight": 24, "letterSpacing": 0.5, "textAlign": "center"`
- **THEN** every field decodes and is available to the text engine

#### Scenario: Overflow values
- **WHEN** a style has `"overflow": "hidden"`
- **THEN** it decodes to hidden overflow; the accepted values are `visible` and `hidden`, and any other value fails decoding like other invalid enum values

### Requirement: Unknown style properties

Style properties that the protocol does not define SHALL be ignored, not rejected.

#### Scenario: Unknown property
- **WHEN** a style contains `"boxShadow": "..."`
- **THEN** the remaining properties of the style are still decoded

### Requirement: UI events

Native-to-JS events SHALL carry `window` (the window id), `target` (node id), `kind`
(`click`, `pointerDown`, `pointerUp`, `pointerEnter`, `pointerLeave`), `x` and `y` in
logical pixels relative to that window, and an optional `button` (`primary`,
`secondary`, `auxiliary`).

#### Scenario: Serializing a click
- **WHEN** Rust serializes a primary click on node 4 at (1, 2) in the main window
- **THEN** the JSON is `{"window":0,"target":4,"kind":"click","x":1.0,"y":2.0,"button":"primary"}`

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

The style SHALL support a `display` property that accepts `"flex"`, the default, and
`"none"`. Values the protocol does not define SHALL fail decoding like other invalid enum
values.

#### Scenario: Hidden node
- **WHEN** a style has `"display": "none"`
- **THEN** it decodes to the hidden display value, and serializing it back produces `"display":"none"`

#### Scenario: Unsupported value
- **WHEN** a style has `"display": "inline"`
- **THEN** decoding fails
