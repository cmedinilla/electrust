# Proposal

## Why

An Electrust app can only have one window: the renderer keeps a single global
`activeContainer`, the protocol has no notion of a window, and `app-shell` drives one
winit window with one `SceneTree`. Desktop apps need more (preferences, inspectors,
detached panels), and the global container is also a latent correctness problem: any
second `createRoot` silently takes over the first root's commands. This is the TASKS.md
item "Multiple roots / windows (a `Container` per window instead of the global
`activeContainer`)".

## What Changes

- `createRoot({ window: { title, width, height } })` opens a new native window and binds
  the root to it. `createRoot()` without `window` keeps binding to the main window, so
  existing apps keep working unchanged. Only one root per window.
- Windows have ids (`WindowId`, `u32`, allocated by JS; `0` is the main window). Each
  window has its own implicit root node `0` and its own scene tree; node ids stay
  globally unique.
- **BREAKING (internal wire format)**: `op_commit_ui_batch(window, batch)` takes the
  target window; `UiEvent` carries `window`. New ops `op_open_window(id, options)` and
  `op_close_window(id)`. Window requests and batches reach the host in one ordered
  queue.
- New native-to-JS window event `{ window, kind: "closed" }`: when the user closes a
  secondary window, the shell destroys it and its tree and tells JS, which unmounts that
  root without sending commands. Closing the main window still exits the app.
  `unmount()` on a secondary root closes its window.
- The renderer drops the global container: every host config method uses the root
  container React passes in (or the one recorded on the instance), so roots never mix
  commands, instances or discarded-render tracking.
- `app-shell` keeps per-window state (winit window, surface, scene tree, cursor, hover)
  and shares one GPU device and Vello renderer. Input is hit-tested against the window it
  happened in. `--headless` keeps one virtual tree per window.
- The demo gets a "Details" button that opens a second window showing the count; the
  smoke test opens it and checks its tree, and the leak check covers every window.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ui-protocol`: window ids, window options, window events, `window` on `UiEvent`, and
  per-window roots.
- `js-runtime`: window-aware commit op, window open/close ops, one ordered host queue,
  window event dispatch.
- `react-renderer`: `createRoot` window option, one root per window, independent root
  state, routing per window, native close handling, wider `NativeBridge`.
- `app-shell`: several windows with shared GPU, per-window input and redraw, window
  close semantics, headless multi-window, leak check across windows.

## Impact

- `crates/core-protocol` and `packages/react-renderer/src/protocol.ts` (parity,
  invariant 1), with wire-format tests.
- `crates/js-runtime` (`ops.rs`, `lib.rs` queue type, `js/bootstrap.js`, ASCII only).
- `packages/react-renderer` (`host-config.ts`, `index.ts`, `bridge.ts`, tests and the
  test harness's fake bridge).
- `crates/app-shell` (`app.rs`, `gpu.rs`, `headless.rs`; `offscreen.rs` keeps
  rendering the main window only).
- `packages/app-ui` demo, `ARCHITECTURE.md`, `README.md`, `TASKS.md`.
- `ui-engine` is unchanged: a `SceneTree` already models one window.
