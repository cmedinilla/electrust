# Tasks

## 1. Protocol

- [x] 1.1 Add `Display { Flex, None }` (kebab-case, default `Flex`) and `Style::display` in `crates/core-protocol/src/style.rs`, with tests for decoding `"none"`, round-tripping it and rejecting `"inline"`; verify with `cargo test -p core-protocol`
- [x] 1.2 Mirror it in `packages/react-renderer/src/protocol.ts` (`display?: "flex" | "none"`); verify with `pnpm typecheck`

## 2. Layout, paint and hit-testing

- [x] 2.1 Map `Display::None` to `taffy::Display::None` in `layout.rs` and make `collect_rects` skip hidden nodes and their subtrees; add the "Hidden sibling" and "Shown again" scenarios as `scene_tree` tests; verify with `cargo test -p ui-engine`
- [x] 2.2 Add a paint test (hidden box with a background and children draws nothing) and a hit-test test (hidden clickable box over a visible one); verify with `cargo test -p ui-engine`
- [x] 2.3 Skip hidden nested `text` in `collect_inline` and include `display` in `Style::text_shaping_differs`; add the "Hidden span" test, plus a toggle back to visible; verify with `cargo test -p ui-engine`

## 3. Renderer

- [x] 3.1 Make `hideInstance` add `display: "none"` instead of `opacity: 0` in `host-config.ts`, and update `test/suspense.test.tsx` for both Suspense scenarios; verify with `pnpm test`
- [x] 3.2 Update the comment and docs that mention the opacity workaround (`host-config.ts`, `ARCHITECTURE.md` if present) and tick the `display: none` item in `TASKS.md`; verify with `git grep -n "opacity 0\|opacity: 0" packages crates ARCHITECTURE.md`

## 4. Verification

- [x] 4.1 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR.
