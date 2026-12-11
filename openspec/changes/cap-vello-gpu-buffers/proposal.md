# Proposal

## Why

On macOS the demo's physical footprint is about 220 MiB, and 165 MiB (173 MB) of that is
seven GPU buffers that Vello 0.12 allocates at a fixed size for every frame, however
simple the scene. `vello_encoding`'s `BufferSizes::new` hard-codes them ("hand picked to
accommodate the vello test scenes as well as paris-30k"), and Vello offers no API to
change them. They make Electrust use 2.5x the memory of the same app in Electron
(`bench/README.md`). In a test build with the seven buffers made 8x smaller, the demo
measured 70.3 MiB at 30 s, and every `--headless --render-png` frame was byte-identical
to the stock build.

## What Changes

- Vendor `vello_encoding` 0.12.0 under `vendor/` and use it through `[patch.crates-io]`,
  with the fixed bump buffers sized from one documented scene capacity instead of
  Vello's stress-test constants.
- Choose that capacity from a stress test (the 1k and 10k `list` and `boxes` scenes from
  the benchmarks, including a scrolled list whose rows are mostly off-screen), so it
  covers those scenes with headroom.
- Turn on Vello's `bump_estimate` feature and log a warning when a frame's estimated
  line or segment count goes over the capacity, once each time it crosses over, so an
  overflow that would draw missing content shows up in the logs.
- Add a GPU stress test, opt-in because CI runners have no GPU, that renders the stress
  scenes offscreen and checks that every row was drawn.
- Update `bench/README.md` with the new measurements and tick the `TASKS.md` item.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `rendering`: adds a requirement that bounds the GPU memory reserved for rasterization
  and defines what happens when a frame may exceed the scene capacity (a logged warning,
  never a crash).

## Impact

- **Dependencies:** a vendored copy of `vello_encoding` (Apache-2.0 OR MIT, license files
  kept), a `[patch.crates-io]` entry and a workspace `exclude` in the root `Cargo.toml`.
  `Cargo.lock` changes because cargo regenerates it. The vendored crate must be updated
  together with every `vello` bump.
- **Code:** `crates/app-shell/src/gpu.rs` (estimate check before each render) and
  `offscreen.rs` (shares it), plus the `vello` feature list in the workspace manifest.
- **Behavior:** a scene above the capacity can render with missing content where stock
  Vello would have drawn it. This trade-off is accepted in exchange for about 150 MiB
  less memory, and the warning makes it visible.
- **Docs:** `bench/README.md`, `TASKS.md`, `ARCHITECTURE.md` (a note on the vendored
  crate).
