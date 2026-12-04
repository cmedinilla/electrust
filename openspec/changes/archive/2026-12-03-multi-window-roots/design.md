# Design

## Context

Today one window is hard-wired at every layer:

- `react-renderer/host-config.ts` keeps `let activeContainer` and reaches it through
  `container()` from `createInstance`, `createTextInstance`, `detachDeletedInstance` and
  `enqueue`. A second `createRoot` silently replaces it.
- `NativeBridge.commit(batch)` → `op_commit_ui_batch(batch)` → `BatchQueue` of
  `UiBatch`. `UiEvent` has no window. `__electrust` has one listener set.
- `app-shell/app.rs`: `App` owns one `SceneTree`, `Scene`, `Window`, `Gpu`, cursor and
  hovered node; the window is created in `resumed`, and `CloseRequested` exits.
- `headless.rs` drives one `SceneTree`; `offscreen.rs` renders it to PNG.

`ui-engine` needs no change: one `SceneTree` is one window, with root `0`.

## Goals / Non-Goals

**Goals:**
- Several windows, each with its own React root, opened from JS with title and size.
- Existing single-window apps keep working without code changes (`createRoot()`).
- Still one V8→Rust crossing per root commit (invariant 2); functions never cross.
- Clean lifecycle both ways: JS `unmount()` closes the window; a user close unmounts the
  root.
- End-to-end coverage in `pnpm smoke` and renderer tests with several roots.

**Non-Goals:**
- Other window options (position, resizable, modal/parent, frameless, focus APIs).
- Several roots in one window, portals across windows, or moving nodes between windows.
- A configurable quit policy ("quit when the last window closes"): the main window
  keeps owning the app lifetime.
- One JS runtime per window: all roots share the single `UiRuntime` and React instance,
  which is what lets windows share state.
- `--render-png` for secondary windows (it keeps rendering the main window).

## Decisions

### 1. JS allocates window ids; `0` is the main window

`createRoot({ window })` takes the next id from a counter starting at 1, calls
`bridge.openWindow(id, options)` and returns synchronously, so the first render can be
queued in the same tick. The shell creates the main window (id `0`) at startup, exactly
as today. Same pattern as node ids, which JS already allocates.

Alternative: ask Rust for an id. Rejected: it needs a synchronous round trip or an
async `createRoot`, and gains nothing.

### 2. One ordered host queue

`BatchQueue` becomes a queue of `HostMessage`:
`Batch { window, commands } | OpenWindow { id, options } | CloseWindow { id }`.
Ordering across kinds matters (a window must exist before its first batch, and must not
receive batches after its close), and one queue gives that for free. The commit op takes
the window as a separate argument (`op_commit_ui_batch(window, batch)`) rather than
wrapping the batch, so `UiBatch` and its tests stay as they are.

### 3. Trees exist before native windows

On `OpenWindow`, the shell creates the `SceneTree` immediately but can only create the
winit window from an `ActiveEventLoop` callback (and before `resumed` on some
platforms). Pending native windows are created in `about_to_wait` (and `resumed`).
Batches therefore always have a tree to land in, and the first frame of a new window
already shows its content. Headless mode only ever creates the tree.

### 4. Per-window state in the shell, shared GPU

`App` gets `windows: HashMap<core_protocol::WindowId, WindowState>` plus a map from
winit `WindowId` to protocol `WindowId`. `WindowState` holds the tree, its `Scene`, the
optional winit window and surface, cursor, hovered node and painted generation. `Gpu`
splits into a shared part (vello `RenderContext` + one `Renderer`) and a per-window
`RenderSurface`; `RenderContext` reuses the device for compatible surfaces. Redraw is
requested only for windows whose tree generation changed.

GPU memory note: each surface adds its own swapchain and intermediate target. `bench/`
already shows GPU memory dominating the footprint; measuring a second window there is a
follow-up, not part of this change.

### 5. Closing

- User closes the main window: exit, as today.
- User closes a secondary window: drop its surface, window and tree, then
  `dispatch_window_event({ window, kind: "closed" })`. The renderer marks that root
  closed and calls `updateContainer(null)`; the container's `bridge.commit` is skipped
  for closed roots, so the unmount produces no batch. Effect cleanups run, which is how
  apps learn about it (the demo's details component clears its "open" flag in a cleanup).
- JS `unmount()` on a window root: mark closed, unmount React, then
  `bridge.closeWindow(id)`. The shell destroys the window without sending `closed` back.
- Anything for an unknown window id is logged and ignored (invariant 8).

### 6. Renderer without a global container

React passes the root container to `createInstance` and `createTextInstance`, and to
every container method; each instance records its container so
`detachDeletedInstance` needs no global. `enqueue` takes the container explicitly.
Node ids stay on one module-level counter, so they are unique across roots (simpler logs
and harness model). Each root subscribes to events and ignores other windows' events;
the discarded-render tracking (`created`, parent pointers) is already per container.

`NativeBridge` grows to `commit(window, batch)`, `openWindow(id, options)`,
`closeWindow(id)`, `onEvent`, `onWindowEvent`. The test harness's `FakeBridge` keeps one
`SceneModel` per window.

### 7. Demo and smoke

The demo moves the count into a tiny external store (`useSyncExternalStore`) so a second
root can show it. A "Details" button opens `createRoot({ window: { title: "Details",
width: 320, height: 200 } })` rendering a `text` with `testID="details-count"`; clicking
it while open does nothing. Smoke clicks it after the increments, settles, and checks the
new window's tree. Headless leak checking iterates over all trees.

## Risks / Trade-offs

- [Wire format change for ops and events] → Internal only (the bridge is private to
  `react-renderer` and `bootstrap.js`), mirrored in Rust and TS with wire tests
  (invariant 1); `UiBatch` itself is unchanged.
- [Platform differences in multi-window behavior, e.g. Wayland surface timing or
  Windows focus] → CI runs `--headless` on three OSes, which covers protocol, trees and
  routing but not native windows. Native window behavior is checked by hand on macOS;
  the PR notes it.
- [A batch for a window closed in the same tick] → Unknown-window handling logs and
  drops it; the renderer also stops committing for closed roots.
- [Shared device assumption fails (incompatible surface)] → `RenderContext` creates
  another device; the renderer map is keyed by device id, so this degrades to more GPU
  memory, not a failure.

## Migration Plan

No app migration: `createRoot()` keeps its meaning. Embedders of the internal ops (none
outside this repo) must pass a window id. Rollback is reverting the change.
