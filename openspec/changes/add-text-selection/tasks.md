# Tasks

## 1. Protocol

- [ ] 1.1 Add `UserSelect`, `selection_color`, `caret_color` to `Style`, `UiCommand::SetSelection { id, start, end }` (both-or-neither via `try_from`), `EventKind::SelectionChange` and optional `selection_start`/`selection_end` on `UiEvent` in `crates/core-protocol`; add tests for "Selection styles", "Serializing a selection change", "Serializing a cleared selection", "Select a range", "Clear" and "Half a range"; verify with `cargo test -p core-protocol`
- [ ] 1.2 Mirror every new type and field in `packages/react-renderer/src/protocol.ts`; verify with `pnpm typecheck`

## 2. Engine selection model

- [ ] 2.1 Add `crates/ui-engine/src/selection.rs` (UTF-16 ⇄ UTF-8 mapping, grapheme snapping) and the `SceneTree` selection API and `userSelect` inheritance; add tests for "Default label", "Selectable container", "Emoji boundary", "Backward drag", "Drag across a word", "Drag past the edge", "Double click", "Shift-click" and "Selecting a second paragraph" using point coordinates from layout; verify with `cargo test -p ui-engine selection`
- [ ] 2.2 Clamp/clear selections in `rebuild_dirty_paragraphs` and on removal/hide/`userSelect` change, with `take_selection_changes()`; add tests for "Shorter text" and "Selectable turned off"; verify with `cargo test -p ui-engine selection`

## 3. Painting

- [ ] 3.1 Paint highlight rects (default `#3390ff66`, inherited `selectionColor`) before glyphs and the caret after glyphs when `caretColor` resolves; add paint tests for "Two-line selection", "Custom color", "Caret after a click" and "Read-only label"; verify with `cargo test -p ui-engine paint`

## 4. Shell input

- [ ] 4.1 Track modifiers, double clicks (500 ms / 4 px) and drag capture per window in `crates/app-shell/src/app.rs`, dispatch `selectionChange` from `take_selection_changes()` to listening roots, and skip hover while dragging; mirror the event plumbing in `headless.rs`; add unit tests for the double-click detector ("Slow second click") and verify "Selecting while a button listens" and "Drag over another button" with a headless input test; verify with `cargo test -p app-shell`

## 5. Renderer

- [ ] 5.1 Add `onSelectionChange` to `EVENT_PROPS`/`HANDLER_PROP` and `TextProps`, rename `pendingScrolls` to a shared imperative queue, and export `setSelection`; add vitest cases for "Selection handler", "Select all from a handler" and "Scroll and select together", keeping the `scrollTo` tests green; verify with `pnpm test`

## 6. Demo, docs and verification

- [ ] 6.1 Make the details window count selectable with an `onSelectionChange` log; document `userSelect`, `selectionColor`, `caretColor`, `onSelectionChange` and `setSelection` in `README.md`, add a "Text selection" ADR entry in `ARCHITECTURE.md`, and tick "Text selection and caret" in `TASKS.md`; verify with `pnpm build` and `git diff`
- [ ] 6.2 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR before merging.
- If `add-international-text` is archived first, rebase the MODIFIED "Paint and text style properties" block onto the archived text.
