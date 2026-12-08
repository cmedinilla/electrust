# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Draining batches

The host SHALL be able to take every pending host message (window batches, window open
and close requests, and font registrations), oldest first, leaving the queue empty.

#### Scenario: Drain
- **WHEN** JS opens window 1 and then commits a batch for it, and the host drains the queue
- **THEN** it receives the open request before the batch, and a second drain returns nothing
