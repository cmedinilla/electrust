# Tasks

## 1. Fragments and composition

- [x] 1.1 Split node drawing in `crates/ui-engine/src/paint.rs` into a function that encodes one node's fragment in local coordinates at scale 1 (outer shadows, backgrounds, inset shadows, border, and for a paragraph root its clip, glyphs and pop), and make `paint` compose frames by appending fragments with `scale * translate(origin)` while keeping opacity groups and box clips in absolute coordinates; change `paint` to `&mut self` and update `app-shell` (`app.rs`, `offscreen.rs`) and the test helpers; verify with `cargo build --workspace`
- [x] 1.2 Add the `node(expected, origin, |s| …)` helper to `paint_tests.rs` and rewrite the `same_encoding` expectations in `paint_tests.rs`, `decoration_tests.rs`, `scroll_tests.rs` and `position_tests.rs` with it, without changing what each test checks; verify with `cargo test -p ui-engine`

## 2. Cache and invalidation

- [x] 2.1 Add `paint_cache`, `paint_dirty` and the `paint_encodes()` counter to `SceneTree`, plus a `cached_paint_len()` accessor for tests. Re-encode a fragment only when the node is dirty, has no entry, or its size or paragraph content rect changed; store `None` for nodes that draw nothing. Add tests for "Nothing changed" and "One box changes color"; verify with `cargo test -p ui-engine`
- [x] 2.2 Mark nodes dirty on `updateProps` (inline spans mark their paragraph root), on `color` changes (whole subtree), on re-shaped paragraphs in `rebuild_dirty_paragraphs`, and on re-parenting an existing subtree. Clear entries in `destroy_subtree`, and document in the `paint_dirty` doc comment that a style property read across nodes must add a mark. Add tests for "Text changes", "Inherited color changes" and "Removing a list"; verify with `cargo test -p ui-engine`
- [x] 2.3 Add tests for "Scrolling a list", "Sibling pushed down" and "Moving to a HiDPI display", asserting the `paint_encodes()` deltas and the new append positions; verify with `cargo test -p ui-engine`
- [x] 2.4 Add the equivalence test: a scripted sequence (prop and `color` updates, inserts, moves and removes, `setText`, `zIndex` changes, `display: none` toggles, opacity 0 and back, scrolls, viewport and scale changes) applied to one tree with a paint after each step must give the same encoding as a tree built straight in the final state; verify with `cargo test -p ui-engine`

## 3. Docs and verification

- [x] 3.1 Tick the damage-tracking item in `TASKS.md`, and add an ADR to `ARCHITECTURE.md` covering local fragments, composition, the invalidation rules and the rule for new cross-node style properties; verify with `git diff`
- [x] 3.2 Run `pnpm check && pnpm smoke`, compare `python3 bench/measure.py` memory before and after for the PR notes, and render `--headless --render-png` to confirm the demo looks unchanged; verify that both commands pass and the PNGs match the previous ones

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR before merging.
- This branch is based on `feat/radii-shadows-gradients`; open its PR after that one merges, or rebase it onto `main` once it has.
