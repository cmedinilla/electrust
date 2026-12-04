# Spec Delta

## MODIFIED Requirements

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
and close requests), oldest first, leaving the queue empty.

#### Scenario: Drain
- **WHEN** JS opens window 1 and then commits a batch for it, and the host drains the queue
- **THEN** it receives the open request before the batch, and a second drain returns nothing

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

## ADDED Requirements

### Requirement: Window ops

The runtime SHALL expose `op_open_window(id, options)` and `op_close_window(id)`, which
queue an open or close request in the same ordered queue as batches. Options that fail to
decode SHALL make the op throw in JS.

#### Scenario: Open then commit
- **WHEN** JS calls `op_open_window(1, { title: "Details" })` and then `op_commit_ui_batch(1, ...)`
- **THEN** a drain yields the open request for window 1 followed by its batch

### Requirement: Window event dispatch

The runtime SHALL deliver a window event to JS by calling
`globalThis.__electrust.dispatchWindowEvent` synchronously.

#### Scenario: Native close
- **WHEN** the host dispatches `{ window: 1, kind: "closed" }`
- **THEN** JS window listeners have run before the call returns
