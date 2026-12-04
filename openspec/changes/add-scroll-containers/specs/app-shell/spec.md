# Spec Delta

## ADDED Requirements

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
