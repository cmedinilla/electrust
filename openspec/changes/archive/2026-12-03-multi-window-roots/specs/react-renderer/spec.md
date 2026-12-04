# Spec Delta

## MODIFIED Requirements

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

### Requirement: Bridge isolation

Only `bridge.ts` SHALL access runtime globals (`Deno`, `__electrust`). The rest of the
renderer SHALL depend on the `NativeBridge` interface (`commit(window, batch)`,
`openWindow`, `closeWindow`, `onEvent`, `onWindowEvent`).

#### Scenario: Headless tests
- **WHEN** a test passes a fake bridge to `createRoot`
- **THEN** batches and window requests are captured without any V8 runtime

## ADDED Requirements

### Requirement: Independent roots

Each root SHALL keep its own pending commands, instance map and discarded-render
tracking, and SHALL send only its own commands, to its own window. Node ids SHALL stay
unique across roots.

#### Scenario: Two windows updating in one tick
- **WHEN** state shared by the main window and a details window changes and both roots commit
- **THEN** each window receives one batch that only names its own nodes

### Requirement: Native window close

When the native side reports that a root's window was closed, the renderer SHALL unmount
that root without sending any command or close request for it, and SHALL stop routing
events to it.

#### Scenario: User closes the details window
- **WHEN** a `{ window: 1, kind: "closed" }` event arrives
- **THEN** the root of window 1 unmounts, its effects clean up, and no batch for window 1 is sent afterwards
