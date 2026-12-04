# Tasks

## 1. Protocol

- [ ] 1.1 Add `Overflow::Scroll`, `UiCommand::ScrollTo { id, x: Option<f32>, y: Option<f32> }`, `EventKind::Scroll` and `UiEvent.scroll_x`/`scroll_y` (skipped when `None`) in `crates/core-protocol`, updating the overflow test and adding wire tests for "Scroll on one axis" and "Serializing a scroll"; verify with `cargo test -p core-protocol`
- [ ] 1.2 Mirror them in `packages/react-renderer/src/protocol.ts`; verify with `pnpm typecheck`

## 2. Engine: offsets, rects and input

- [ ] 2.1 Map `Overflow::Scroll` to Taffy `Overflow::Scroll` (scrollbar width 0) in `layout.rs`, and add `ScrollState`, the `rects_dirty` flag and offset-aware `collect_rects` in `scene_tree.rs`; add tests for "Scroll range", "Scrolled child", "Clamped request" and "Content shrinks"; verify with `cargo test -p ui-engine`
- [ ] 2.2 Apply `ScrollTo` as a request resolved after the next layout (missing axis keeps its value; non-scroll nodes ignored), add the `scroll_changes` queue with `take_scroll_changes()`, and drop state when a node stops scrolling or is removed; add tests including a `scrollTo` in the same batch as new content; verify with `cargo test -p ui-engine`
- [ ] 2.3 Add `SceneTree::scroll_by(x, y, dx, dy)` with deepest-first chaining; add tests for "Nested lists" and for input at offset 0 producing no change; verify with `cargo test -p ui-engine`
- [ ] 2.4 Make paint clip scroll containers like hidden ones (and the hit-test clip predicate, if `add-absolute-positioning` has landed); add paint and hit-test tests for "Scrolled list", "Clicking a scrolled row" and "Scrolled-away row"; verify with `cargo test -p ui-engine`

## 3. Shell

- [ ] 3.1 Handle `WindowEvent::MouseWheel` in `app-shell/src/app.rs` (lines × 40, pixels ÷ scale factor, sign conversion), call `scroll_by`, and request a redraw; extract the delta conversion into a function with unit tests for both delta kinds; verify with `cargo test -p app-shell`
- [ ] 3.2 After applying batches/input and layout, drain `take_scroll_changes()` and dispatch `scroll` events (with `scrollX`/`scrollY`, pointer position for input, 0 otherwise) to listening nodes, in both the windowed and headless paths; verify with `cargo test -p app-shell` and a headless run
- [ ] 3.3 Extend headless mode with a check that sends `scrollTo` to a test-only scroll container, or add one to a test bundle, asserting the offset and the `scroll` event round trip end to end; verify with `pnpm smoke`

## 4. Renderer

- [ ] 4.1 Add `onScroll` to `EVENT_PROPS`/`HANDLER_PROP` in `host-config.ts` and `EventProps` in `jsx.ts`; add a vitest for "Scroll handler"; verify with `pnpm test`
- [ ] 4.2 Add `pendingScrolls`, the exported `scrollTo(instance, { x?, y? })` with the microtask flush, and append scrolls after mutations in `resetAfterCommit`; add vitests for "Scroll to top from a click handler", "Scroll with a state update" and an unattached instance; verify with `pnpm test`

## 5. Docs and verification

- [ ] 5.1 Reword invariant 2 in `AGENTS.md` ("one crossing per commit or per imperative flush"), add `onScroll` to the "add an event" recipe's example list if it lists events, document scrolling in `ARCHITECTURE.md`, and tick the scroll-containers item in `TASKS.md`; verify with `git diff`
- [ ] 5.2 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR.
