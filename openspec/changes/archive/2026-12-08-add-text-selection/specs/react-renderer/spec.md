# Spec Delta

## MODIFIED Requirements

### Requirement: Event props

The props `onClick`, `onPointerDown`, `onPointerUp`, `onPointerEnter`,
`onPointerLeave`, `onScroll` and `onSelectionChange` SHALL map to the event kinds
`click`, `pointerDown`, `pointerUp`, `pointerEnter`, `pointerLeave`, `scroll` and
`selectionChange`, and only their presence SHALL be announced in `listeners`.

#### Scenario: Hover handlers
- **WHEN** a box has `onPointerEnter` and `onPointerLeave`
- **THEN** its wire props contain `["pointerEnter", "pointerLeave"]`

#### Scenario: Scroll handler
- **WHEN** a box has `onScroll`
- **THEN** its wire props contain `["scroll"]`, and a native `scroll` event for it calls the handler with `scrollX` and `scrollY`

#### Scenario: Selection handler
- **WHEN** a `text` has `onSelectionChange`
- **THEN** its wire props contain `["selectionChange"]`, and a native `selectionChange` event for it calls the handler with `selectionStart` and `selectionEnd`

## ADDED Requirements

### Requirement: Imperative selection

The package SHALL export `setSelection(instance, { start, end } | null)`, which queues a
`setSelection` command for that host instance on its root, in the same queue and with
the same timing as `scrollTo`. `null` SHALL queue a clear request. Calls on instances
that are not attached SHALL be ignored.

#### Scenario: Select all from a handler
- **WHEN** an `onClick` handler calls `setSelection(textRef.current, { start: 0, end: 5 })` and the click changes no state
- **THEN** one op call carrying `{ op: "setSelection", id, start: 0, end: 5 }` is made before the next macrotask

#### Scenario: Scroll and select together
- **WHEN** a handler calls `scrollTo` and then `setSelection` without changing state
- **THEN** both commands are sent in one op call, in call order
