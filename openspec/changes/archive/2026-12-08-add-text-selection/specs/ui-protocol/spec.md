# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
