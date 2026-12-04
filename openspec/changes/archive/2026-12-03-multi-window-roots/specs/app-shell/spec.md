# Spec Delta

## MODIFIED Requirements

### Requirement: Window

The main window SHALL be titled "Electrust", with an initial logical size of 800x600 and
a minimum of 240x160. Closing it SHALL exit the application.

#### Scenario: Close button
- **WHEN** the user closes the main window
- **THEN** the process exits cleanly

### Requirement: Same-iteration updates

After handling any window event, the shell SHALL apply committed batches and window
requests, and request a redraw of every window whose tree changed.

#### Scenario: Click feedback
- **WHEN** a click handler updates state
- **THEN** the change is painted on the next frame, without waiting for a timer

#### Scenario: Update in another window
- **WHEN** a click in the main window changes state shown in a details window
- **THEN** only the details window and the main window, if their trees changed, are redrawn

### Requirement: Headless leak check

After the clicks of headless smoke mode, `--headless` SHALL exit with an error that
reports the count when the scene tree of any window still has detached nodes.

#### Scenario: Leaked native nodes
- **WHEN** the renderer sent nodes that were never attached to the root
- **THEN** `--headless` prints how many nodes are detached and exits with an error instead of printing the `OK` line

#### Scenario: Clean demo
- **WHEN** `pnpm smoke` runs against the demo app
- **THEN** no node is detached and the run still ends with the `OK` line

## ADDED Requirements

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

### Requirement: Per-window input

Pointer and hover handling SHALL be per window: positions SHALL be relative to the window
the input came from, hit-testing SHALL use that window's tree, each window SHALL track
its own hovered node, and dispatched events SHALL carry that window's id.

#### Scenario: Click in a secondary window
- **WHEN** the user clicks a button in window 1
- **THEN** the events carry `window: 1` and target a node of window 1's tree

### Requirement: Unknown windows

Batches and close requests for a window that does not exist (never opened or already
closed) SHALL be logged and ignored, not treated as fatal. A second open request for an
existing window id SHALL be logged and ignored.

#### Scenario: Batch after close
- **WHEN** a batch arrives for window 1 after the user closed it
- **THEN** a warning is logged and the app keeps running

### Requirement: Headless windows

With `--headless`, every opened window SHALL get its own scene tree laid out at its
requested size, without a native window. After the increment clicks, smoke mode SHALL
click `testID="button:Details"`, and SHALL exit with an error unless a new window's tree
contains a node with `testID="details-count"`.

#### Scenario: Details window in smoke
- **WHEN** `pnpm smoke` runs against the demo app
- **THEN** it reports the details window's tree and still ends with the `OK` line
