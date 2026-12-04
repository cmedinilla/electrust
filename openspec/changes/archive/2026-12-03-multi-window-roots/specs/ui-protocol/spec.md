# Spec Delta

## MODIFIED Requirements

### Requirement: Node identity and the root

Node ids SHALL be unsigned 32-bit integers allocated by the JS side, unique across all
windows. Each window SHALL have its own implicit root container with id `0`
(`ROOT_NODE_ID`), which always exists natively while the window exists and is never
created through `createNode`.

#### Scenario: Appending to the root
- **WHEN** JS sends `{ "op": "appendChild", "parent": 0, "child": 5 }` in a batch for window 2
- **THEN** node 5 becomes a child of window 2's root container

### Requirement: UI events

Native-to-JS events SHALL carry `window` (the window id), `target` (node id), `kind`
(`click`, `pointerDown`, `pointerUp`, `pointerEnter`, `pointerLeave`), `x` and `y` in
logical pixels relative to that window, and an optional `button` (`primary`,
`secondary`, `auxiliary`).

#### Scenario: Serializing a click
- **WHEN** Rust serializes a primary click on node 4 at (1, 2) in the main window
- **THEN** the JSON is `{"window":0,"target":4,"kind":"click","x":1.0,"y":2.0,"button":"primary"}`

## ADDED Requirements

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
