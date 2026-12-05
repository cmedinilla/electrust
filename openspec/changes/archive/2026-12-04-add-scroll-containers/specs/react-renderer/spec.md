# Spec Delta

## MODIFIED Requirements

### Requirement: Event props

The props `onClick`, `onPointerDown`, `onPointerUp`, `onPointerEnter`,
`onPointerLeave` and `onScroll` SHALL map to the event kinds `click`, `pointerDown`,
`pointerUp`, `pointerEnter`, `pointerLeave` and `scroll`, and only their presence SHALL
be announced in `listeners`.

#### Scenario: Hover handlers
- **WHEN** a box has `onPointerEnter` and `onPointerLeave`
- **THEN** its wire props contain `["pointerEnter", "pointerLeave"]`

#### Scenario: Scroll handler
- **WHEN** a box has `onScroll`
- **THEN** its wire props contain `["scroll"]`, and a native `scroll` event for it calls the handler with `scrollX` and `scrollY`

## ADDED Requirements

### Requirement: Imperative scrolling

The package SHALL export `scrollTo(instance, { x?, y? })`, which queues a `scrollTo`
command for that host instance on its root. If a commit sends the root's pending
commands first, the command SHALL go with them. Otherwise the root SHALL send it in its
own op call on the next microtask, together with any other `scrollTo` calls made in
the meantime. Calls on instances that are not attached SHALL be ignored.

#### Scenario: Scroll to top from a click handler
- **WHEN** an `onClick` handler calls `scrollTo(listRef.current, { y: 0 })` and the click changes no state
- **THEN** one op call carrying `{ op: "scrollTo", id, y: 0 }` is made before the next macrotask

#### Scenario: Scroll with a state update
- **WHEN** a handler appends an item with `setState` and then calls `scrollTo`
- **THEN** the `scrollTo` command is sent in the same op call as the commit's mutations, after them
