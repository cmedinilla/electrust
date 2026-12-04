# Tasks

## 1. Protocol

- [ ] 1.1 Add `"grid"` to `Display` (creating `Display { Flex, Grid }` if `add-display-none` has not landed), `GridTrack`, `GridLine` and the `gridTemplateColumns`, `gridTemplateRows`, `gridAutoRows`, `gridColumn`, `gridRow`, `rowGap`, `columnGap` fields in `crates/core-protocol/src/style.rs`; add tests for every scenario in "Grid style properties", "Grid track values" and "Grid placement values"; verify with `cargo test -p core-protocol`
- [ ] 1.2 Mirror the types in `packages/react-renderer/src/protocol.ts` (template-literal type for `` `${number}fr` ``, doc comment about hoisting constant track arrays); verify with `pnpm typecheck`

## 2. Layout

- [ ] 2.1 Translate `display: "grid"` (box only), tracks, placements and the resolved per-axis gap to Taffy in `layout.rs`; add `ui-engine` tests for "Grid container", "Fixed and flexible columns", "Implicit rows", "Spanning header" and "Row override", keeping the existing flex tests passing; verify with `cargo test -p ui-engine`

## 3. Docs and verification

- [ ] 3.1 Tick the CSS Grid item in `TASKS.md` and add the grid properties to the "add a style property" docs or style table in `ARCHITECTURE.md`/`README.md` where styles are listed; verify with `git diff`
- [ ] 3.2 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR.
