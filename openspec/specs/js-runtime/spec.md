# js-runtime Specification

## Purpose

Hosts the React application inside an embedded V8 isolate (`deno_core`): it registers
the `electrust_ui` extension, provides the minimal web-like globals React needs, loads
the app bundle, pumps the JS event loop without blocking, and delivers native events to
JS. Implemented in `crates/js-runtime`.

## Requirements

### Requirement: Batched commit op

The runtime SHALL expose `Deno.core.ops.op_commit_ui_batch(window, batch)`, which
accepts a window id and an array of UI commands and queues them as one batch for that
window. Empty batches SHALL be ignored.

#### Scenario: One commit, one batch
- **WHEN** JS calls `op_commit_ui_batch(0, ...)` with three commands
- **THEN** the host queue contains one batch for window 0 with those three commands, in order

#### Scenario: Empty batch
- **WHEN** JS calls `op_commit_ui_batch(0, [])`
- **THEN** nothing is queued

### Requirement: Draining batches

The host SHALL be able to take every pending host message (window batches, window open
and close requests, and font registrations), oldest first, leaving the queue empty.

#### Scenario: Drain
- **WHEN** JS opens window 1 and then commits a batch for it, and the host drains the queue
- **THEN** it receives the open request before the batch, and a second drain returns nothing

### Requirement: Window ops

The runtime SHALL expose `op_open_window(id, options)` and `op_close_window(id)`, which
queue an open or close request in the same ordered queue as batches. Options that fail to
decode SHALL make the op throw in JS.

#### Scenario: Open then commit
- **WHEN** JS calls `op_open_window(1, { title: "Details" })` and then `op_commit_ui_batch(1, ...)`
- **THEN** a drain yields the open request for window 1 followed by its batch

### Requirement: Console

The runtime SHALL provide `console.debug`, `console.log`, `console.info`,
`console.warn`, `console.error` and `console.trace`, which forward to native logging
(target `js`) at debug, info, info, warn, error and debug level respectively. Strings
SHALL be printed as-is, errors with name, message and stack, and other values as JSON
(falling back to `String(value)`).

#### Scenario: Logging from the app
- **WHEN** the app calls `console.info("[app-ui] mounted")`
- **THEN** the native log shows an info record with target `js` and that message

### Requirement: Timers

The runtime SHALL provide `setTimeout`, `setInterval`, `clearTimeout` and
`clearInterval`, backed by deno_core's native timers, passing extra arguments to the
callback.

#### Scenario: Timer fires while the loop is pumped
- **WHEN** a bundle schedules `setTimeout(cb, 1)` and the host keeps ticking the event loop
- **THEN** `cb` runs and the loop becomes idle afterwards

### Requirement: Performance clock

The runtime SHALL provide `performance.now()` returning milliseconds since runtime start,
when no `performance` global exists.

#### Scenario: Monotonic time for the scheduler
- **WHEN** React's scheduler calls `performance.now()` twice
- **THEN** the second value is greater than or equal to the first

### Requirement: Native event bridge

The runtime SHALL expose a frozen `globalThis.__electrust` object with `version`,
`onEvent(listener)` and `onWindowEvent(listener)` (each returning an unsubscribe
function), and `dispatchEvent(event)` and `dispatchWindowEvent(event)`, which SHALL call
every listener registered for that kind of event. An error thrown by one listener SHALL
be logged and SHALL NOT prevent other listeners from running.

#### Scenario: Round trip from Rust to JS and back
- **WHEN** the host dispatches a click event and a JS listener commits a batch in response
- **THEN** that batch is in the queue by the time `dispatch_event` returns

#### Scenario: Throwing listener
- **WHEN** one listener throws
- **THEN** the error is logged through `console.error` and the remaining listeners still run

### Requirement: Bundle loading

The runtime SHALL load a self-contained ES module bundle from source code or from a file
path, and SHALL drive the event loop until the module's top-level evaluation completes.
Loading SHALL fail with a descriptive error when the file does not exist or evaluation
throws.

#### Scenario: Missing bundle
- **WHEN** the bundle path does not exist
- **THEN** loading fails with an error that names the path

### Requirement: Source-mapped stack traces

When a bundle loaded from a `file:` location references an external source map with
`//# sourceMappingURL=`, the runtime SHALL report JS stack frames from that bundle at
their original source file, line and column. This SHALL apply both to `error.stack`
seen by JS (including errors logged by the event bridge) and to errors returned to the
host by bundle loading and ticking.

#### Scenario: Error logged from JS
- **WHEN** a bundle built from `src/App.tsx` with a map next to it catches an error thrown on line 12 of `App.tsx` and logs it with `console.error`
- **THEN** the logged stack names `src/App.tsx` at line 12 rather than a location in the bundle

#### Scenario: Throwing event listener
- **WHEN** an event listener in a mapped bundle throws during `dispatch_event`
- **THEN** the error logged through `console.error` names the original source file and line

#### Scenario: Uncaught error in a timer
- **WHEN** a timer callback in a mapped bundle throws
- **THEN** the error returned to the host by the tick names the original source file and line

#### Scenario: Error during bundle evaluation
- **WHEN** the top-level code of a mapped bundle throws while the bundle is loading
- **THEN** the load error names the original source file and line

### Requirement: Source map fallback

A frame SHALL keep its bundle location when the bundle has no `sourceMappingURL`, the
map cannot be read or parsed, or the map has no mapping for that location. A frame SHALL
keep the bundle file name, with the mapped line and column, when the original source the
map names does not exist on disk. A missing or invalid source map SHALL NOT make loading
or running the bundle fail.

#### Scenario: Map file missing
- **WHEN** a bundle references `app.js.map` but the file does not exist, and the bundle throws
- **THEN** the bundle still loads, and the error names the bundle file with its original line and column

#### Scenario: Corrupt map
- **WHEN** the map next to the bundle is not valid source map JSON
- **THEN** the bundle loads and runs normally, and stack frames name the bundle file

#### Scenario: Original source not on disk
- **WHEN** the map names `../src/App.tsx` but that file does not exist next to the bundle
- **THEN** the frame names the bundle file, with the line and column mapped through the map

### Requirement: Non-blocking event loop tick

The runtime SHALL offer a tick operation that runs one non-blocking turn of the JS event
loop and reports `Idle` when no work is pending, or `Busy` when timers, promises or ops
are still pending. Errors from JS SHALL be returned to the caller.

#### Scenario: Pending timer
- **WHEN** a timer is scheduled but has not fired
- **THEN** a tick reports `Busy`

### Requirement: Event dispatch

The runtime SHALL deliver a `UiEvent` to JS by serializing it and calling
`globalThis.__electrust.dispatchEvent` synchronously.

#### Scenario: Synchronous delivery
- **WHEN** the host calls `dispatch_event` for a click
- **THEN** JS handlers have run before the call returns

### Requirement: Window event dispatch

The runtime SHALL deliver a window event to JS by calling
`globalThis.__electrust.dispatchWindowEvent` synchronously.

#### Scenario: Native close
- **WHEN** the host dispatches `{ window: 1, kind: "closed" }`
- **THEN** JS window listeners have run before the call returns

### Requirement: Threading and Tokio context

The runtime SHALL be used only from the thread that created it, and SHALL be created
inside a Tokio runtime context so that V8's delayed tasks can be scheduled.

#### Scenario: Creation inside Tokio
- **WHEN** the shell creates the runtime after entering its Tokio runtime
- **THEN** V8 delayed tasks are honored and no warning about a missing Tokio context is printed

### Requirement: ASCII-only extension source

The extension's JavaScript sources SHALL be 7-bit ASCII.

#### Scenario: Non-ASCII character
- **WHEN** `bootstrap.js` contains a non-ASCII character, even in a comment
- **THEN** deno_core panics at startup in debug builds, so the change must not be merged

### Requirement: Font registration op

The runtime SHALL expose `op_register_font(face)`, which queues a font registration in
the same ordered queue as batches and window requests. A descriptor that fails to decode
SHALL make the op throw in JS and queue nothing.

#### Scenario: Font before the first commit
- **WHEN** JS calls `op_register_font` and then commits a batch for window 0
- **THEN** draining the queue returns the font registration before the batch

#### Scenario: Invalid descriptor
- **WHEN** JS calls `op_register_font({ family: "Inter", src: "../x.ttf" })`
- **THEN** the call throws and the queue stays empty
