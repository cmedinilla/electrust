# Tasks

## 1. Protocol

- [x] 1.1 Add `Display::Grid` (updating its doc comment and the `display_values` test), `GridTrack`, `GridLine` (`i16` lines, `u16` span) and the `gridTemplateColumns`, `gridTemplateRows`, `gridAutoRows`, `gridColumn`, `gridRow`, `rowGap`, `columnGap` fields in `crates/core-protocol/src/style.rs`; add tests for every scenario in "Display values", "Grid style properties", "Grid track values" and "Grid placement values"; verify with `cargo test -p core-protocol`
- [x] 1.2 Mirror the types in `packages/react-renderer/src/protocol.ts` (`display?: "flex" | "grid" | "none"`, template-literal type for `` `${number}fr` ``, doc comment about hoisting constant track arrays); verify with `pnpm typecheck`

## 2. Layout

- [x] 2.1 Translate `display: "grid"` (box only; `text` stays flex, `none` stays `None` for every kind), tracks, placements and the resolved per-axis gap to Taffy in `layout.rs`; add `ui-engine` tests for "Grid container", "Fixed and flexible columns", "Implicit rows", "Spanning header" and "Row override", keeping the existing flex tests passing; verify with `cargo test -p ui-engine`

## 3. Docs and verification

- [x] 3.1 Tick the CSS Grid item in `TASKS.md`, add a short note on grid (JSON track arrays, `rowGap`/`columnGap`) to `ARCHITECTURE.md`, and update the style list in `README.md`: add `display` (`"flex"`, `"grid"`, `"none"`), the grid properties and `rowGap`/`columnGap`, and `"scroll"` for `overflow` (the list predates the display-none and scroll changes); verify with `git diff`
- [x] 3.2 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR.
