# Tasks

## 1. Protocol

- [x] 1.1 Add `Position`, `Inset` (one dimension or an object of optional dimensions), `top`/`right`/`bottom`/`left`, `inset` and `zIndex` (i32) to `crates/core-protocol/src/style.rs`, with tests for the four "Positioning style properties" scenarios; verify with `cargo test -p core-protocol`
- [x] 1.2 Mirror them in `packages/react-renderer/src/protocol.ts` with doc comments (sibling-scoped `zIndex`, parent as containing block); verify with `pnpm typecheck`

## 2. Layout

- [x] 2.1 Translate `position` and the resolved edges (edge, else `inset`, else auto) to Taffy in `layout.rs`; add tests for "Badge in a corner", "Overlay filling its parent", "Percentage offset" and "Nudged item"; verify with `cargo test -p ui-engine`

## 3. Paint order and hit-testing

- [x] 3.1 Add `SceneTree::children_in_paint_order` (stable sort by `zIndex`, no sort when none is set) and use it in `paint.rs`; add paint tests for "Raised sibling" and "zIndex does not escape the parent"; verify with `cargo test -p ui-engine`
- [x] 3.2 Rewrite `hit_path` as a depth-first search in reverse paint order with a clip rect from a `clips_content` predicate (`overflow: "hidden"` or `"scroll"`, shared with `paint.rs`), keeping paragraph roots as leaves; add tests for every "Hit path" and "Content outside its parent" scenario plus a badge clipped by a scroll container, and keep the existing hit-test and scroll tests passing; verify with `cargo test -p ui-engine`

## 4. Docs and verification

- [x] 4.1 Tick the `position: absolute`, `inset`, `zIndex` item in `TASKS.md` and describe sibling-scoped `zIndex` and the new hit-test rule in `ARCHITECTURE.md` where it covers paint and hit-testing; verify with `git diff`
- [x] 4.2 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR.
