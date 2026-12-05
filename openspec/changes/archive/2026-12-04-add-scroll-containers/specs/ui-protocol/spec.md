# Spec Delta

## MODIFIED Requirements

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
- **WHEN** a style has `"overflow": "scroll"`
- **THEN** it decodes to scrolling overflow; the accepted values are `visible`, `hidden` and `scroll`, and any other value fails decoding like other invalid enum values

### Requirement: UI events

Native-to-JS events SHALL carry `window` (the window id), `target` (node id), `kind`
(`click`, `pointerDown`, `pointerUp`, `pointerEnter`, `pointerLeave`, `scroll`), `x` and
`y` in logical pixels relative to that window, and an optional `button` (`primary`,
`secondary`, `auxiliary`). A `scroll` event SHALL also carry `scrollX` and `scrollY`, the
target's new scroll offset; its `x` and `y` SHALL be the pointer position when input
caused it, and 0 otherwise.

#### Scenario: Serializing a click
- **WHEN** Rust serializes a primary click on node 4 at (1, 2) in the main window
- **THEN** the JSON is `{"window":0,"target":4,"kind":"click","x":1.0,"y":2.0,"button":"primary"}`

#### Scenario: Serializing a scroll
- **WHEN** Rust serializes a scroll of node 5 in the main window to offset (0, 120), caused by `scrollTo`
- **THEN** the JSON is `{"window":0,"target":5,"kind":"scroll","x":0.0,"y":0.0,"scrollX":0.0,"scrollY":120.0}`
