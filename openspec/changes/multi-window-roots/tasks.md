# Tasks

## 1. Protocol

- [x] 1.1 In `core-protocol`, add `WindowId`, `MAIN_WINDOW_ID`, `WindowOptions` (defaults "Electrust", 800x600; reject non-positive sizes), `WindowEvent` (`kind: closed`) and `window` on `UiEvent`; verify with wire-format tests for a click with `window`, partial options, an invalid size and a close event (`cargo test -p core-protocol`)
- [x] 1.2 Mirror the same types in `react-renderer/src/protocol.ts`; verify with `pnpm typecheck`

## 2. JS runtime

- [x] 2.1 Replace the batch queue with an ordered `HostMessage` queue (`Batch`, `OpenWindow`, `CloseWindow`), change `op_commit_ui_batch` to take `(window, batch)` and add `op_open_window` and `op_close_window`; verify with `js-runtime` tests that open-then-commit drains in order and an empty batch queues nothing
- [x] 2.2 Add `onWindowEvent` / `dispatchWindowEvent` to `bootstrap.js` (7-bit ASCII) and `UiRuntime::dispatch_window_event`; verify with a test whose listener receives a `closed` event synchronously, and that bootstrap stays ASCII

## 3. React renderer

- [x] 3.1 Widen `NativeBridge` (`commit(window, batch)`, `openWindow`, `closeWindow`, `onWindowEvent`) in `bridge.ts`, and make the harness's `FakeBridge` record window requests and keep one `SceneModel` per window; verify the existing tests still pass with window 0
- [x] 3.2 Remove `activeContainer`: use the container React passes in, record it on each instance for `detachDeletedInstance`, and pass it to `enqueue`; verify with a test that two roots rendering in the same tick send separate batches naming only their own nodes
- [x] 3.3 Add the `window` option to `createRoot` (id counter from 1, `openWindow` before the first batch, error on a second main-window root) and per-window event routing; verify with tests for opening a window, a second main root throwing, and an event whose target id belongs to another window being ignored
- [x] 3.4 Handle closing: `unmount()` of a window root sends `closeWindow` and no `removeChild`; a native `closed` event unmounts the root with no batch or close request, runs effect cleanups and stops routing; verify with tests for both paths

## 4. App shell

- [x] 4.1 Split `Gpu` into a shared context (vello `RenderContext` + `Renderer`) and per-window surfaces; verify the main window still renders with `--render-png` output unchanged
- [x] 4.2 Move per-window state into `WindowState` keyed by protocol `WindowId`, apply `HostMessage`s in order (trees on open, native windows created in `about_to_wait`/`resumed`, unknown ids logged), and redraw only changed windows; verify with `cargo test -p app-shell` and `pnpm smoke`
- [ ] 4.3 Route pointer and hover per window (positions, hit-test tree, hover state, `window` on events) and handle closes (main exits; secondary drops window and tree and sends `closed`; JS close sends nothing back); verify by hand on macOS: open the details window, click in both, close it by hand and from JS, and note it in the PR
- [x] 4.4 Make `--headless` keep a tree per window at its requested size and run the leak check over every tree; verify with `pnpm smoke`

## 5. Demo and smoke

- [x] 5.1 Move the demo's count into a small external store and add a "Details" button that opens a 320x200 "Details" window showing the count in `testID="details-count"` (no-op while open, flag cleared in an effect cleanup); verify with `pnpm build` and `pnpm typecheck` (the demo is `.tsx`, which `node --test` cannot run, so its end-to-end check is the smoke step in 5.2)
- [x] 5.2 Extend smoke mode to click `button:Details`, settle, print the new window's tree and fail unless it contains `details-count`; verify `pnpm smoke` ends with the `OK` line, and fails if the button handler is temporarily removed (then restore it)

## 6. Docs, roadmap and integration

- [x] 6.1 Update `ARCHITECTURE.md` (window ids, host queue, per-window shell state, closing), `README.md` (multi-window `createRoot` example) and the `AGENTS.md` invariants that mention a single root or `op_commit_ui_batch(batch)`; verify by reading the changed lines
- [x] 6.2 Tick "Multiple roots / windows" in `TASKS.md`; verify the line reads `- [x]`
- [x] 6.3 Run `pnpm check && pnpm smoke`; verify both pass
- [ ] 6.4 Archive the change with `/openspec-archive-change` in the same PR; verify `openspec/changes/` holds only `archive/`
