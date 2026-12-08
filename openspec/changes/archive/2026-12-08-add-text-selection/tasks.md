# Tasks

## 1. Protocol

- [x] 1.1 Add `UserSelect`, `selection_color`, `caret_color` to `Style`, `UiCommand::SetSelection { id, start, end }` (both-or-neither via `try_from`), `EventKind::SelectionChange` and optional `selection_start`/`selection_end` on `UiEvent` in `crates/core-protocol`; add tests for "Selection styles", "Serializing a selection change", "Serializing a cleared selection", "Select a range", "Clear" and "Half a range"; verify with `cargo test -p core-protocol`
- [x] 1.2 Mirror every new type and field in `packages/react-renderer/src/protocol.ts`; verify with `pnpm typecheck`

## 2. Engine selection model

- [x] 2.1 Add `crates/ui-engine/src/selection.rs` (UTF-16 ⇄ UTF-8 mapping, grapheme snapping) and the `SceneTree` selection API and `userSelect` inheritance; add tests for "Default label", "Selectable container", "Emoji boundary", "Backward drag", "Drag across a word", "Drag past the edge", "Double click", "Shift-click" and "Selecting a second paragraph" using point coordinates from layout; verify with `cargo test -p ui-engine selection`
- [x] 2.2 Clamp/clear selections in `rebuild_dirty_paragraphs` and on removal/hide/`userSelect` change, with `take_selection_changes()`; add tests for "Shorter text" and "Selectable turned off"; verify with `cargo test -p ui-engine selection`

## 3. Painting

- [x] 3.1 Paint highlight rects (default `#3390ff66`, inherited `selectionColor`) before glyphs and the caret after glyphs when `caretColor` resolves, inside the paragraph root's cached fragment; add paint tests for "Two-line selection", "Custom color", "Selection across a direction change", "Caret after a click" and "Read-only label"; verify with `cargo test -p ui-engine paint`
- [x] 3.2 Mark the paragraph root in `paint_dirty` on every selection change (and the previously selected root when a selection moves), and mark paragraph subtrees on `selectionColor`/`caretColor` changes; add tests for "Selection moves" and "Inherited selection color changes" (`paint_encodes()`), and add select, drag, ancestor `selectionColor` change and clear steps to the equivalence session in `damage_tests.rs`; verify with `cargo test -p ui-engine damage`

## 4. Shell input

- [x] 4.1 Track modifiers, double clicks (500 ms / 4 px) and drag capture per window in `crates/app-shell/src/app.rs`, dispatch `selectionChange` from `take_selection_changes()` to listening roots, skip hover and wheel scrolling while dragging, and recompute hover when the drag ends; mirror the event plumbing in `headless.rs`; add unit tests for the double-click detector ("Slow second click") and verify "Selecting while a button listens", "Drag over another button" and "Drag ends over another button" with a headless input test; verify with `cargo test -p app-shell`

## 5. Renderer

- [x] 5.1 Add `onSelectionChange` to `EVENT_PROPS`/`HANDLER_PROP` and `TextProps`, rename `pendingScrolls` to a shared imperative queue, and export `setSelection`; add vitest cases for "Selection handler", "Select all from a handler" and "Scroll and select together", keeping the `scrollTo` tests green; verify with `pnpm test`

## 6. Demo, docs and verification

- [x] 6.1 Make the details window count selectable with an `onSelectionChange` log; document `userSelect`, `selectionColor`, `caretColor`, `onSelectionChange` and `setSelection` in `README.md`, add a "Text selection" ADR entry in `ARCHITECTURE.md`, and tick "Text selection and caret" in `TASKS.md`; verify with `pnpm build` and `git diff`
- [x] 6.2 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR before merging.
- Before archiving, check that the MODIFIED blocks (ui-protocol "Paint and text style properties" and "UI events", react-renderer "Event props", rendering "Paint order within a node", "Incremental scene encoding" and "Incremental output matches a full repaint", app-shell "Hover") still match the main specs apart from this change's additions.
