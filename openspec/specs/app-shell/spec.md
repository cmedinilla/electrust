# app-shell Specification

## Purpose

The `electrust` binary: it loads the JS bundle, opens the native window, runs the event
loop, translates input into UI events and coordinates the JS runtime, the scene tree and
the GPU renderer. Implemented in `crates/app-shell`.

## Requirements

### Requirement: Bundle resolution

The binary SHALL load the bundle from the first positional argument, else from
`ELECTRUST_BUNDLE`, else from `packages/app-ui/dist/app.js`. If loading fails, it SHALL
exit with an error that names the path and suggests running `pnpm build`.

#### Scenario: Bundle not built
- **WHEN** `electrust` runs before `pnpm build`
- **THEN** it exits with an error mentioning the missing path and `pnpm build`

### Requirement: Startup order

The binary SHALL create a current-thread Tokio runtime, enter its context, create the JS
runtime, load and evaluate the bundle, and only then create the event loop and the window.

#### Scenario: Initial batches
- **WHEN** the window is created
- **THEN** the batches committed during bundle evaluation are applied to the scene tree and a redraw is requested

### Requirement: Window

The main window SHALL be titled "Electrust", with an initial logical size of 800x600 and
a minimum of 240x160. Closing it SHALL exit the application.

#### Scenario: Close button
- **WHEN** the user closes the main window
- **THEN** the process exits cleanly

### Requirement: Secondary windows

On an open request, the shell SHALL create a scene tree for the window at once and a
native window with the requested title and size (minimum 240x160) before the loop next
waits, sharing one GPU device and renderer across windows. Closing a secondary window,
by the user or by a close request, SHALL destroy its window and tree; a user close SHALL
also send a `closed` window event to JS.

#### Scenario: Opening a details window
- **WHEN** JS opens window 1 and commits its first batch in the same tick
- **THEN** the batch is applied to window 1's tree and the window shows it on its first frame

#### Scenario: User closes a secondary window
- **WHEN** the user closes window 1
- **THEN** window 1 and its tree are gone, JS receives `{ window: 1, kind: "closed" }`, and the app keeps running

### Requirement: Event loop pumping

Before the event loop waits, the shell SHALL run one non-blocking JS tick, after letting
Tokio process expired timers, and then apply any committed batches. While JS is busy, the
loop SHALL wake again within 4 ms. While JS is idle, it SHALL wait for the next OS event.

#### Scenario: Idle app
- **WHEN** no timers or promises are pending and there is no input
- **THEN** the loop sleeps until the next OS event

### Requirement: Pointer input

Pointer positions SHALL be converted to logical pixels. A button press or release SHALL
dispatch `pointerDown` or `pointerUp` to the hit-tested listener. Releasing the primary
button SHALL also dispatch `click` to the hit-tested click listener. Left, right and
middle buttons SHALL map to `primary`, `secondary` and `auxiliary`, and other buttons
SHALL be ignored.

#### Scenario: Click
- **WHEN** the user presses and releases the left button over a button
- **THEN** `pointerDown`, `pointerUp` and `click` are dispatched in that order to their listeners

### Requirement: Hover

When the pointer moves, the shell SHALL bring layout up to date and hit-test for
`pointerEnter` listeners. When the hovered node changes, it SHALL dispatch
`pointerLeave` to the previous node (if it listens for it) and `pointerEnter` to the new
one. When the pointer leaves the window, it SHALL dispatch `pointerLeave` to the hovered
node. While a selection drag is in progress, the hovered node SHALL NOT change; it SHALL
be updated from the pointer position when the drag ends.

#### Scenario: Moving between buttons
- **WHEN** the pointer moves from button A to button B
- **THEN** A receives `pointerLeave` and B receives `pointerEnter`

#### Scenario: Drag ends over another button
- **WHEN** a selection drag that started in a paragraph is released over a button with `onPointerEnter`
- **THEN** the button receives `pointerEnter` after the release

### Requirement: Per-window input

Pointer and hover handling SHALL be per window: positions SHALL be relative to the window
the input came from, hit-testing SHALL use that window's tree, each window SHALL track
its own hovered node, and dispatched events SHALL carry that window's id.

#### Scenario: Click in a secondary window
- **WHEN** the user clicks a button in window 1
- **THEN** the events carry `window: 1` and target a node of window 1's tree

### Requirement: Same-iteration updates

After handling any window event, the shell SHALL apply committed batches and window
requests, and request a redraw of every window whose tree changed.

#### Scenario: Click feedback
- **WHEN** a click handler updates state
- **THEN** the change is painted on the next frame, without waiting for a timer

#### Scenario: Update in another window
- **WHEN** a click in the main window changes state shown in a details window
- **THEN** only the details window and the main window, if their trees changed, are redrawn

### Requirement: Unknown windows

Batches and close requests for a window that does not exist (never opened or already
closed) SHALL be logged and ignored, not treated as fatal. A second open request for an
existing window id SHALL be logged and ignored.

#### Scenario: Batch after close
- **WHEN** a batch arrives for window 1 after the user closed it
- **THEN** a warning is logged and the app keeps running

### Requirement: Fatal errors

Errors creating the window or GPU, rendering errors and JS event loop errors SHALL be
logged, SHALL stop the event loop, and SHALL make the process exit with that error.

#### Scenario: GPU unavailable
- **WHEN** no compatible GPU adapter exists
- **THEN** the process exits with an error describing the surface failure

### Requirement: Headless smoke mode

With `--headless`, the binary SHALL skip the window and GPU entirely. It SHALL settle the
JS loop and apply batches, print the scene tree, then simulate three primary clicks
through hit-testing on the node with `testID="button:Increment"`, print the progress bar
rect after each click, and print the final tree. It SHALL exit with an error if that node
is missing, if a batch is invalid, or if the `progress-fill` node's width is still 0, and
otherwise print an `OK` line.

#### Scenario: Smoke test passes
- **WHEN** `pnpm smoke` runs against the demo app
- **THEN** the output ends with `OK: React state -> batched ops -> scene tree -> Taffy layout round trip works` and the exit code is 0

### Requirement: Headless leak check

After the clicks of headless smoke mode, `--headless` SHALL exit with an error that
reports the count when the scene tree of any window still has detached nodes.

#### Scenario: Leaked native nodes
- **WHEN** the renderer sent nodes that were never attached to the root
- **THEN** `--headless` prints how many nodes are detached and exits with an error instead of printing the `OK` line

#### Scenario: Clean demo
- **WHEN** `pnpm smoke` runs against the demo app
- **THEN** no node is detached and the run still ends with the `OK` line

### Requirement: Headless windows

With `--headless`, every opened window SHALL get its own scene tree laid out at its
requested size, without a native window. After the increment clicks, smoke mode SHALL
click `testID="button:Details"`, and SHALL exit with an error unless a new window's tree
contains a node with `testID="details-count"`.

#### Scenario: Details window in smoke
- **WHEN** `pnpm smoke` runs against the demo app
- **THEN** it reports the details window's tree and still ends with the `OK` line

### Requirement: Logging

Logging SHALL use `RUST_LOG` when set, and otherwise default to `info`, with `wgpu_core`,
`wgpu_hal` and `naga` at `warn`.

#### Scenario: Verbose logs
- **WHEN** `RUST_LOG=debug` is set
- **THEN** every applied batch is logged with its command count

### Requirement: Wheel scrolling

Mouse wheel and trackpad input SHALL scroll the deepest scroll container on the hit path
under the pointer that can still move in the input's direction; if none can, the input
SHALL be ignored. Pixel deltas SHALL be converted from physical to logical pixels, and
line deltas SHALL scroll 40 logical pixels per line. Scrolling SHALL request a redraw of
that window.

#### Scenario: Nested lists
- **WHEN** the pointer is over an inner scroll container that is already at the bottom of its range, inside an outer one that is not, and the user scrolls down
- **THEN** the outer container scrolls

#### Scenario: Line delta
- **WHEN** a mouse wheel reports one line down over a scroll container at offset (0, 0)
- **THEN** the container's offset becomes (0, 40), clamped to its range

### Requirement: Scroll events

After applying input, batches and layout, the shell SHALL send one `scroll` event for
each scroll container whose offset changed and that listens for `scroll`, with the new
offset.

#### Scenario: Programmatic scroll is reported
- **WHEN** JS sends `scrollTo` for a container with an `onScroll` handler, and the offset changes
- **THEN** a `scroll` event with the new `scrollX` and `scrollY` reaches JS

#### Scenario: No change, no event
- **WHEN** the user scrolls up over a container already at offset (0, 0)
- **THEN** no `scroll` event is sent

### Requirement: Bundled font loading

On a font registration, the binary SHALL read `src` relative to the directory that
contains the loaded bundle and register the font under the descriptor's family, weight
and style. The font SHALL apply to every open window and every window opened later, in
windowed and in `--headless` mode alike.

#### Scenario: Font next to the bundle
- **WHEN** the bundle at `dist/app.js` registers `{ family: "Inter", src: "fonts/Inter.ttf" }`
- **THEN** `dist/fonts/Inter.ttf` is read and paragraphs with `fontFamily: "Inter"` in any window are shaped with it

#### Scenario: Window opened after registration
- **WHEN** a font is registered and a secondary window is opened afterwards
- **THEN** that window's paragraphs can use the registered family

### Requirement: Font loading errors are not fatal

When a registered font file is missing, unreadable, or not a TrueType, OpenType or
font collection file, the binary SHALL log an error naming the family and the resolved
path and SHALL keep running, with text resolved as if the family were not registered.

#### Scenario: Missing file
- **WHEN** the app registers `{ family: "Brand", src: "fonts/missing.ttf" }` and that file does not exist
- **THEN** an error mentioning `Brand` and the path is logged, and the UI is laid out and painted with fallback fonts

#### Scenario: Not a font
- **WHEN** `src` points to a WOFF2 file or a text file
- **THEN** an error is logged and the app keeps running

### Requirement: Selection input

The shell SHALL turn primary pointer input into selection changes for the window it came
from, alongside the normal pointer events. Two primary presses within 500 ms and 4
logical pixels of each other SHALL count as a double click. Shift SHALL be read from the
window's current modifier state.

#### Scenario: Selecting while a button listens
- **WHEN** a selectable paragraph sits inside a `box` with `onClick`, and the user presses, drags and releases over the paragraph
- **THEN** the selection follows the drag and `pointerDown`, `pointerUp` and `click` are still dispatched to the `box`

#### Scenario: Slow second click
- **WHEN** two presses on a word are 800 ms apart
- **THEN** the second press places a collapsed selection instead of selecting the word

### Requirement: Selection drag captures the pointer

While a selection drag is in progress, pointer moves SHALL update that selection even
outside the paragraph and outside scroll containers, SHALL NOT scroll, and the drag SHALL
end on primary release or when the pointer leaves the window.

#### Scenario: Drag over another button
- **WHEN** the user drags a selection over a button that has `onPointerEnter`
- **THEN** the button receives no `pointerEnter` until the drag ends
