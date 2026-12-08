# Design

## Context

- parley 0.14 ships `editing::{Cursor, Selection}` with `from_point`,
  `extend_to_point`, `word_from_point`, `refresh` and `geometry` (one bounding box per
  line fragment, in visual order). All offsets are UTF-8 byte indices into the layout text.
- Paragraphs live in `TextEngine` keyed by root `NodeId`; hit-testing resolves points
  inside a paragraph to its root ("Paragraph content is one hit area").
- `scrollTo` is queued in `Container.pendingScrolls` and sent with the next commit or on
  a microtask (invariant 2).
- `app.rs` handles `MouseInput` and `CursorMoved` per window and tracks hover.

## Goals / Non-Goals

**Goals:**
- A selection model in `ui-engine` that `<input>` can reuse unchanged (caret position,
  range, geometry, clamping).
- No per-node ops and no new crossing per pointer move beyond the event dispatch that
  already exists.

**Non-Goals:**
- Keyboard navigation, clipboard, cross-paragraph selection, cursor shape.

## Decisions

### Selection state lives in `SceneTree`

`SceneTree` holds `selection: Option<(NodeId, parley::Selection)>`, one per window. Public
API: `selectable_paragraph_at(x, y)`, `select_at(root, x, y)`, `extend_selection_to(x, y)`,
`select_word_at(root, x, y)`, `set_selection(root, Option<(u32, u32)>)` (UTF-16),
`clear_selection()`, `selection() -> Option<(NodeId, u32, u32)>` (UTF-16), and
`take_selection_changes()`, mirroring `take_scroll_changes()`. Points are converted to
paragraph-local coordinates by subtracting the content rect origin (and scroll offsets,
already baked into rects).

Alternative considered: keeping selection in `app-shell`. Clamping on text changes and
painting both need it inside the engine, so it would be pushed back down anyway.

### UTF-16 at the boundary, UTF-8 inside

Offsets cross the bridge as UTF-16 (JS string indices). `selection.rs` converts by
walking `char_indices` and summing `len_utf16`; then snaps with
`Cursor::from_byte_index(..).refresh` so offsets land on cluster boundaries. Linear in
text length, which is fine for paragraphs.

### Clamping and invalidation in `rebuild_dirty_paragraphs`

After a selected paragraph is rebuilt, its byte offsets are clamped to the new text
length and re-snapped (`Selection::refresh`). If the root is no longer a selectable
paragraph root (removed, hidden, `userSelect: "none"`, or no longer a root) the
selection is cleared. Both record a change for `take_selection_changes()` so the shell
sends `selectionChange` after the batch.

### Paint order

In `paint.rs`, for the selected paragraph: background/border → highlight rects from
`Selection::geometry` → glyphs → caret (`Cursor::geometry(layout, 1.0)`, only when
`caretColor` resolves). Highlight sits inside the same clip and opacity groups as the
glyphs.

### Shell input handling

`app.rs` keeps per-window `SelectionDrag { active, last_press: (Instant, x, y) }` and
the current `ModifiersState` (`WindowEvent::ModifiersChanged`). On primary press:
double-click test → `select_word_at`; Shift → `extend_selection_to`; else if
`selectable_paragraph_at` → `select_at` and start the drag; else `clear_selection`.
Normal `pointerDown` dispatch happens unchanged. While dragging, `CursorMoved` calls
`extend_selection_to` and skips hover updates and wheel scroll routing. After each
input event, `take_selection_changes()` is turned into `selectionChange` events for
listening roots.

### Renderer queue

`Container.pendingScrolls` becomes `pendingImperative` (holding `scrollTo` and
`setSelection`), keeping the existing timing, so both commands share one op call in call
order. `setSelection` changes are applied silently (no event), per the spec.

## Risks / Trade-offs

- [Pointer moves during a drag call `extend_selection_to` and repaint every move] →
  repaint is already per-frame coalesced by `request_redraw`; layout is untouched.
- [Selection geometry while layout is dirty] → the shell already brings layout up to
  date before hit-testing on pointer moves; reuse that path.
- [Double-click constants differ from the OS setting] → fixed 500 ms / 4 px for now;
  reading the OS value can replace them without a spec change only if the spec numbers
  are relaxed, so the spec states them explicitly as current behavior.
