# Proposal

## Why

Users cannot select text: not an error message to copy, not a value in a details
panel. More importantly, `<input>` (Phase 4/5) needs the same machinery underneath: a
text position under the pointer, a selection range kept across re-layout, highlight
rectangles and a caret. Building that on read-only paragraphs first keeps the future
input change small and gives apps selectable labels now. This is the open Phase 3 item
"Text selection and caret (groundwork for `<input>`)".

## What Changes

- **`userSelect` style property** (`"none"` default, `"text"`). It is read from the
  paragraph root and inherited from ancestors. Only paragraphs with `userSelect: "text"`
  can be selected. This keeps buttons and labels non-selectable by default, as in
  native toolkits and React Native.
- **Pointer selection** in the shell, within one paragraph: a primary press places a
  collapsed selection at the nearest caret position. Dragging extends it, including when
  the pointer moves past the paragraph's edges. A double click selects a word.
  Shift+press extends the current selection. A press anywhere else in the window clears
  it. There is one selection per window. Pointer events (`pointerDown`, `click`, ...) are
  still dispatched as before.
- **Highlight and caret painting.** Selected ranges are painted as rectangles behind the
  glyphs in `selectionColor` (inherited, default `#3390ff66`). A collapsed selection
  paints a 1 px caret when the paragraph's resolved `caretColor` is set. By default no
  caret is shown, because read-only text has none. `<input>` will set it. The caret does
  not blink yet.
- **`selectionChange` event** and `onSelectionChange` prop on `<text>`. Delivered to the
  paragraph root with `selectionStart`/`selectionEnd` as UTF-16 offsets into the
  paragraph text (JS string indices), or without them when the selection was cleared.
- **`setSelection(instance, { start, end } | null)`** exported from the renderer. It
  queues a new `setSelection` command, sent like `scrollTo` (with the next commit or on a
  microtask). Offsets are UTF-16, clamped to the text and snapped to grapheme boundaries.
  `null` clears the selection.
- **Stability across updates.** When a selected paragraph's text changes, the selection
  is clamped to the new text. When the paragraph is removed or stops being selectable,
  the selection is cleared.

Out of scope: keyboard selection and caret movement (needs the Phase 4 keyboard and
focus work), copy to the clipboard (Phase 5 native APIs), selection across several
paragraphs, triple-click, I-beam cursor (Phase 4 cursors), caret blinking, IME, and
editing.

## Capabilities

### New Capabilities

- `text-selection`: what can be selected, how a selection is created, changed, kept and
  cleared, and its offsets.

### Modified Capabilities

- `ui-protocol`: "Paint and text style properties" adds `userSelect`, `selectionColor`
  and `caretColor`. "UI events" adds the `selectionChange` kind and its fields. Adds the
  `setSelection` command and the `userSelect` values.
- `react-renderer`: "Event props" adds `onSelectionChange`. Adds an "Imperative
  selection" requirement that shares the `scrollTo` queue.
- `rendering`: "Paint order within a node", "Incremental scene encoding" and
  "Incremental output matches a full repaint" include the highlight, the caret and
  selection changes. Adds selection highlight and caret painting.
- `app-shell`: "Hover" pauses during a selection drag. Adds mapping pointer input
  (press, drag, double click, shift+press) to selections, and drag capture.

## Impact

- `crates/core-protocol`: `UserSelect`, `selection_color`, `caret_color` in `Style`.
  `UiCommand::SetSelection { id, start, end }`. `EventKind::SelectionChange` and
  optional `selection_start`/`selection_end` on `UiEvent`. Wire tests. `protocol.ts`
  mirror.
- `crates/ui-engine`: a new `selection.rs` built on parley's `Selection`/`Cursor`
  (`from_point`, `extend_to_point`, `word_from_point`, `geometry`), per-window selection
  state in `SceneTree`, UTF-16 ⇄ UTF-8 offset mapping, clamping on text changes,
  highlight and caret encoding in `paint.rs`, and a `selectable_paragraph_at(x, y)`
  query.
- `crates/app-shell/src/app.rs` and `headless.rs`: drag tracking, double-click timing,
  modifier state, and `selectionChange` dispatch. Selection drag does not scroll.
- `packages/react-renderer`: `host-config.ts` (`EVENT_PROPS`, `HANDLER_PROP`, a shared
  imperative queue for `scrollTo` and `setSelection`), `jsx.ts` (`onSelectionChange` on
  `TextProps`), and `index.ts` export.
- `packages/app-ui`: the details window's count becomes selectable.
- Paint caching (ADR-013): a selection change re-encodes only the selected paragraph's
  root, and the inherited `selectionColor`/`caretColor` add paint marks like `color` does.
- Text caches and bidi (ADR-015, ADR-016): selection is kept as byte offsets and resolved
  against the current layout, so cached clones and re-broken lines need no special
  handling. Highlights follow visual order in mixed-direction lines.
