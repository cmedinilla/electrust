# react-renderer Specification

## Purpose

A React custom renderer (`react-reconciler`, mutation mode) that turns React's host
operations into batched UI commands for the native engine, and routes native events back
to React handlers. Implemented in `packages/react-renderer`.

## Requirements

### Requirement: Root API

The package SHALL export `createRoot(options?)`, returning a root with
`render(element)` and `unmount()`. The root SHALL be a concurrent root bound to the
root container (id `0`) of one window: a new window opened with `options.window`
(`title`, `width`, `height`), or the main window when `window` is omitted. Options SHALL
also allow a custom bridge and a custom uncaught-error handler. Creating a second root
for the main window SHALL throw.

#### Scenario: Mounting the app
- **WHEN** the bundle runs `createRoot().render(<App />)`
- **THEN** the app's host tree is sent to the native side and attached to the main window's root container

#### Scenario: Opening a window
- **WHEN** the app runs `createRoot({ window: { title: "Details" } }).render(<Details />)`
- **THEN** a window open request with a new window id is sent before the first batch for that window

#### Scenario: Unmounting
- **WHEN** `unmount()` is called on the main window's root
- **THEN** event routing stops and a `removeChild` command detaches the top-level node from the root, destroying its subtree natively

#### Scenario: Unmounting a window root
- **WHEN** `unmount()` is called on a root that opened its own window
- **THEN** event routing for it stops and a close request for that window is sent instead of `removeChild`

### Requirement: Independent roots

Each root SHALL keep its own pending commands, instance map and discarded-render
tracking, and SHALL send only its own commands, to its own window. Node ids SHALL stay
unique across roots.

#### Scenario: Two windows updating in one tick
- **WHEN** state shared by the main window and a details window changes and both roots commit
- **THEN** each window receives one batch that only names its own nodes

### Requirement: Host elements

The renderer SHALL support the intrinsic elements `<box>` and `<text>`. Strings and
numbers SHALL become `rawText` nodes. Text outside a `<text>` element SHALL produce a
console warning.

#### Scenario: Text outside text
- **WHEN** a `<box>` has a string child directly
- **THEN** a warning `text "..." must be wrapped in <text>` is logged and the run is still created

### Requirement: Batched commits

Every host mutation, from both the render phase and the commit phase, SHALL be appended
to the container's pending list. The list SHALL be sent in a single
`Deno.core.ops.op_commit_ui_batch` call from `resetAfterCommit`, without the commands of
instances from discarded renders. Commits with no mutations left to send SHALL NOT call
the op.

#### Scenario: Initial render
- **WHEN** an app with 17 host nodes mounts
- **THEN** exactly one op call carries all the `createNode`, `setText` and `appendChild` commands

#### Scenario: Only discarded work pending
- **WHEN** a commit happens while the pending list holds only commands of instances from discarded renders
- **THEN** the op is not called

### Requirement: Discarded render instances

At each commit, a host instance created since the previous commit that is not reachable
from the root container SHALL be treated as belonging to a discarded render. Commands
that create, fill or connect only such instances SHALL NOT be sent, and those instances
SHALL be removed from the renderer's instance map, so events never reach them.

#### Scenario: Sibling of a suspending component on mount
- **WHEN** a new `Suspense` boundary renders a `box` next to a child that suspends, and React commits the fallback instead
- **THEN** no batch contains a command for that `box`, and the native tree has no node that is not reachable from the root

#### Scenario: Committed instances are kept
- **WHEN** a render commits normally
- **THEN** every instance it created is sent and stays in the instance map

#### Scenario: Suspended tree resolves later
- **WHEN** the suspended data resolves and React renders and commits the primary content
- **THEN** the committed content is created with new ids, sent, and reachable from the root

### Requirement: Node ids

The renderer SHALL allocate node ids from a monotonic counter starting at 1.

#### Scenario: Two instances
- **WHEN** two host instances are created
- **THEN** they get consecutive ids greater than 0

### Requirement: Minimal prop updates

On update, the renderer SHALL always store the latest props in JS, but SHALL send
`updateProps` only when the style changed, `testID` changed, or a handler was added or
removed. Style properties SHALL be compared by value: nested objects and arrays with the
same content SHALL count as unchanged. A handler being replaced by another function SHALL
NOT cross the bridge.

#### Scenario: New inline handler on each render
- **WHEN** a component re-renders with a new `onClick` arrow function and the same style
- **THEN** no `updateProps` command is sent, and the next click calls the new function

#### Scenario: Style change
- **WHEN** `backgroundColor` changes between renders
- **THEN** one `updateProps` command with the full new wire props is sent

#### Scenario: Inline shadow object
- **WHEN** a component re-renders with a new but identical `boxShadow: { offsetY: 2, blur: 8 }` object
- **THEN** no `updateProps` command is sent

#### Scenario: Nested value change
- **WHEN** the color of one stop inside `backgroundImage` changes between renders
- **THEN** one `updateProps` command with the full new wire props is sent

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

### Requirement: Event routing

For each native event, the renderer SHALL find the root of the event's window, look up
the target instance in that root and call its handler for the event kind with the
`UiEvent`, at discrete priority, and then flush synchronous work, so the resulting commit
is sent before control returns to the native side. Events for unknown windows, unknown
targets or without a handler SHALL be ignored. Events SHALL NOT bubble.

#### Scenario: Counter increment
- **WHEN** the native side dispatches a click on the "Increment" button of the main window
- **THEN** the handler runs, React commits, and a batch with a `setText` for the new count is queued before `dispatch_event` returns

#### Scenario: Same node id in another window
- **WHEN** an event names window 1 and a target id that belongs to the main window's root
- **THEN** no handler runs

### Requirement: Native window close

When the native side reports that a root's window was closed, the renderer SHALL unmount
that root without sending any command or close request for it, and SHALL stop routing
events to it.

#### Scenario: User closes the details window
- **WHEN** a `{ window: 1, kind: "closed" }` event arrives
- **THEN** the root of window 1 unmounts, its effects clean up, and no batch for window 1 is sent afterwards

### Requirement: Suspense visibility

Hiding an instance SHALL send its props with `display: "none"` added to its style, and
unhiding SHALL resend its real props. Hiding a text run SHALL set its text to an empty
string, and unhiding SHALL restore it.

#### Scenario: Suspense fallback shown
- **WHEN** a subtree suspends and React hides it
- **THEN** its nodes are sent with `display: "none"`, stay in the tree, and take no space while the fallback is shown

#### Scenario: Suspended content resolves
- **WHEN** the hidden subtree is shown again
- **THEN** its nodes are sent with their real props, without `display: "none"`

### Requirement: Electrust JSX runtime

The package SHALL provide `jsx-runtime` and `jsx-dev-runtime` entry points that re-export
React's runtime but declare a `JSX` namespace whose only intrinsic elements are `box` and
`text`. Apps SHALL opt in with `"jsxImportSource": "@electrust/react-renderer"`.

#### Scenario: DOM element
- **WHEN** app code uses `<div>`
- **THEN** TypeScript reports a compile error

### Requirement: Bridge isolation

Only `bridge.ts` SHALL access runtime globals (`Deno`, `__electrust`). The rest of the
renderer SHALL depend on the `NativeBridge` interface (`commit(window, batch)`,
`openWindow`, `closeWindow`, `onEvent`, `onWindowEvent`).

#### Scenario: Headless tests
- **WHEN** a test passes a fake bridge to `createRoot`
- **THEN** batches and window requests are captured without any V8 runtime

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

### Requirement: Font registration

The package SHALL export `registerFont(face)`, which sends the font face descriptor to
the native side through the bridge right away, outside any commit, and returns nothing.
A descriptor that the native side rejects SHALL make the call throw.

#### Scenario: Font before render
- **WHEN** app code calls `registerFont({ family: "Inter", src: "fonts/Inter.ttf" })` and then `createRoot().render(<App />)`
- **THEN** the bridge receives the registration before the root's first commit

#### Scenario: Font with a fake bridge
- **WHEN** a test passes a fake bridge to `registerFont(face, { bridge })`
- **THEN** the fake bridge's `registerFont` receives the descriptor and the real native ops are not called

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
