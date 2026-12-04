# Design

## Context

- `Overflow` is `{ Visible, Hidden }`. `to_taffy` maps `Hidden` to Taffy
  `Overflow::Hidden`, and paint clips with it. Taffy's `Overflow::Scroll` reserves
  `scrollbar_width` (we keep it at 0, so it behaves like `Hidden` in layout) and, with
  the default `content_size` feature, `Layout::scroll_width()`/`scroll_height()` give the
  reachable range.
- `compute_layout` returns early when nothing is dirty and the viewport is the same, and
  only then calls `collect_rects`. Paint and hit-testing read `rects`.
- The shell handles pointer input in `app.rs` (`CursorMoved`, `MouseInput`) and has no
  `MouseWheel` arm. Events go through `UiRuntime::dispatch_event`.
- Host mutations are queued in `Container.pending` and sent only from
  `resetAfterCommit` (invariant 2). Public instances are the `Instance` objects
  (`getPublicInstance: (i) => i`), so a ref already holds the node id.
- The user chose native ownership plus `onScroll` and `scrollTo`.

## Goals / Non-Goals

**Goals:**

- Smooth native scrolling with no JS round trip per wheel event, observable from React,
  and controllable with `scrollTo`.

**Non-Goals:**

- Drawn scrollbars, scrollbar dragging, `overflowX`/`overflowY`, momentum or
  overscroll, smooth (animated) `scrollTo`, keyboard scrolling (Phase 4 focus), and
  reading the offset synchronously from JS (`onScroll` delivers it).

## Decisions

### Scroll state lives in `SceneTree`, separate from Taffy

`SceneTree` keeps `scroll: HashMap<NodeId, ScrollState { offset, range, requested }>`.
After Taffy layout, `collect_rects` reads each scroll container's range from
`scroll_width/height`, clamps its offset, and subtracts the accumulated offset when
pushing children (the container's own rect is not shifted). A separate `rects_dirty`
flag lets `compute_layout` re-run only `collect_rects` (and bump `generation`) when only
an offset changed, which covers "without recomputing Taffy layout".

### `scrollTo` is a request applied after the next layout

`apply(ScrollTo)` records `requested` (per axis; a missing axis keeps the current
value), and the request is resolved and clamped at the end of the next
`compute_layout`. So a `scrollTo` in the same batch as the mutations that grow the
content scrolls into the new content. `scrollTo` on a node that is not a scroll
container is ignored; one on an unknown id is the usual non-fatal `EngineError`
(invariant 8).

### Offset changes are queued for the shell

Every place that changes an offset (input, request, clamp) records
`(NodeId, offset)` in a `scroll_changes` list, keeping the last value per node.
`SceneTree::take_scroll_changes()` drains it. The shell drains it after
`compute_layout` and dispatches `scroll` to nodes that listen, which gives exactly one
event per change and none when nothing moved.

### Wheel input: `SceneTree::scroll_by(x, y, dx, dy)`

The engine walks the hit path at (x, y) from deepest to root and applies the delta to
the first scroll container that can move in the delta's direction on either axis,
returning its id. The selection is testable in `ui-engine` without a window. The shell
only converts winit's `MouseScrollDelta` (lines × 40 px; pixels ÷ scale factor; sign
flipped, because winit reports "content moves down" as positive), calls `scroll_by`,
re-runs layout and requests a redraw.

### Renderer: a separate scroll queue flushed with the commit or on a microtask

`Container` gains `pendingScrolls`. `scrollTo(instance, opts)` pushes onto it and, if no
flush is scheduled, schedules `queueMicrotask(flush)`. `resetAfterCommit` appends
`pendingScrolls` **after** the mutations, so the ordering scenario holds. The
microtask sends whatever is still queued in one `op_commit_ui_batch`. `AGENTS.md`
invariant 2 is reworded to "one crossing per commit or per imperative flush".

*Alternative:* send `scrollTo` immediately from `scrollTo()`. Rejected: one crossing
per call, and it could arrive before the commit that adds the target content.

## Risks / Trade-offs

- [`collect_rects` re-runs on every wheel event] → Linear in the number of nodes and
  far cheaper than Taffy layout; damage tracking (Phase 2) can narrow it later.
- [Wheel deltas arrive faster than frames, so JS can get several `scroll` events per
  frame] → The change list keeps one entry per node per drain, and the shell drains it
  once per input event. Coalescing to once per frame is a later optimization, if needed.
- [The fixed 40 px line height differs from platform settings] → Matches common
  browser defaults; it is one constant.
- [Hit-testing relies on rects only] → Content scrolled outside a container is excluded
  because the current hit path requires the parent to contain the point. If
  `add-absolute-positioning` lands first, its `clips_content` predicate must include
  `Scroll`; task 3.3 covers both orders.
