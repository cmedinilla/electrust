# Proposal

## Why

Content taller than its box can only be clipped (`overflow: "hidden"`), never scrolled,
so lists, logs and long forms are impossible. Taffy already computes each node's
scrollable overflow, and the overflow enum was added with `scroll` in mind ("An enum so
`scroll` can join it later").

## What Changes

- `overflow` accepts `"scroll"`. A scroll container clips its content like `"hidden"`
  and lays out the same way, and its content can be moved by a scroll offset `(x, y)`
  in logical px.
- The offset is owned by the native side. It starts at (0, 0), is clamped to the
  scrollable range (content extent minus the padding box, floored at 0), and is
  re-clamped when layout changes. Its rects, paint and hit-testing all follow it.
- Mouse wheel and trackpad input scrolls the deepest scroll container under the pointer
  that can still move in that direction, chaining to outer containers at the edges.
- New event kind `scroll` (`onScroll` in JSX). It is sent whenever a container's offset
  actually changes, from input, from JS or from clamping, and carries `scrollX` and
  `scrollY`.
- New command `scrollTo` (`id`, optional `x`, optional `y`), exposed to React as
  `scrollTo(ref.current, { x, y })` from `@electrust/react-renderer`. A call outside a
  commit is flushed in its own batch on the next microtask.
- No visible scrollbars in this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-protocol`: `overflow: "scroll"`, the `scrollTo` command, and the `scroll` event
  (MODIFIED "Paint and text style properties", "UI mutation commands", "UI events").
- `layout`: scroll containers, scroll offsets, and rects shifted by them (MODIFIED
  "Absolute rectangles").
- `rendering`: scroll containers clip like hidden overflow.
- `hit-testing`: scrolled content is hit where it is drawn.
- `app-shell`: wheel and trackpad input scrolls, and scroll events are dispatched.
- `react-renderer`: `onScroll` (MODIFIED "Event props") and imperative `scrollTo`.

## Impact

- Protocol on both sides: `Overflow::Scroll`, `UiCommand::ScrollTo`, `EventKind::Scroll`,
  `UiEvent.scroll_x/scroll_y`, with wire-format tests (invariant 1).
- `crates/ui-engine`: scroll state in `SceneTree`, offset-aware `collect_rects`, a
  `scroll_by` entry point for input, and a queue of offset changes for the shell.
- `crates/app-shell/src/app.rs`: `WindowEvent::MouseWheel`, redraws, and dispatching
  `scroll` events.
- `packages/react-renderer`: `onScroll`, `scrollTo`, and a microtask flush for
  commands sent outside a commit. This widens invariant 2 ("one crossing per commit") to
  "one crossing per commit or per imperative flush" in `AGENTS.md`.
- Coordination: if `add-absolute-positioning` lands first, its `clips_content`
  predicate gains `Scroll`. Otherwise the current hit-path rule already confines hits
  to the container.
