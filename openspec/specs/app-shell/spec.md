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

The window SHALL be titled "Electrust", with an initial logical size of 800x600 and a
minimum of 240x160. Closing it SHALL exit the application.

#### Scenario: Close button
- **WHEN** the user closes the window
- **THEN** the process exits cleanly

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
one. When the pointer leaves the window, it SHALL dispatch `pointerLeave` to the hovered node.

#### Scenario: Moving between buttons
- **WHEN** the pointer moves from button A to button B
- **THEN** A receives `pointerLeave` and B receives `pointerEnter`

### Requirement: Same-iteration updates

After handling any window event, the shell SHALL apply committed batches and request a
redraw if any were applied.

#### Scenario: Click feedback
- **WHEN** a click handler updates state
- **THEN** the change is painted on the next frame, without waiting for a timer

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
reports the count when the scene tree still has detached nodes.

#### Scenario: Leaked native nodes
- **WHEN** the renderer sent nodes that were never attached to the root
- **THEN** `--headless` prints how many nodes are detached and exits with an error instead of printing the `OK` line

#### Scenario: Clean demo
- **WHEN** `pnpm smoke` runs against the demo app
- **THEN** no node is detached and the run still ends with the `OK` line

### Requirement: Logging

Logging SHALL use `RUST_LOG` when set, and otherwise default to `info`, with `wgpu_core`,
`wgpu_hal` and `naga` at `warn`.

#### Scenario: Verbose logs
- **WHEN** `RUST_LOG=debug` is set
- **THEN** every applied batch is logged with its command count
