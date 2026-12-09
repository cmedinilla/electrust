# Benchmarks

Two kinds: [Electrust vs Electron](#electrust-vs-electron) (memory and size of the same
app) and [scene tree benchmarks](#scene-tree-benchmarks) (CPU time of the engine).

## Electrust vs Electron

Electrust aims to be much lighter than Electron. `measure.py` checks that claim with the
same app on both runtimes: the demo in `packages/app-ui/src/App.tsx`, rendered in an
800x600 window.

- **Electrust** runs `target/release/electrust` with `packages/app-ui/dist/app.js`.
- **Electron** runs `electron-baseline/`, which imports the same `App.tsx` with React
  DOM. `src/dom-jsx-runtime.ts` maps `<box>` to a flex `div` (column by default, like
  Electrust) and `<text>` to a `div`.

```bash
python3 bench/measure.py                # build both, sample at 5 s and 30 s
python3 bench/measure.py --at 5 15 60   # other sample times
python3 bench/measure.py --skip-build --json results.json
```

The first run installs Electron in `bench/electron-baseline` (a separate pnpm root, so
the main workspace and CI never download it). The script opens each app's window, so it
needs a desktop session: it is not part of `pnpm check` or CI.

### What is measured

- **Memory** of the whole process tree, summed: Electron runs a main, GPU, network and
  renderer process; Electrust runs one.
  - macOS: physical footprint (`footprint`), the "Memory" column of Activity Monitor.
    GPU allocations count, because Apple Silicon has unified memory.
  - Linux: PSS (`/proc/<pid>/smaps_rollup`), which splits shared pages fairly.
  - Windows: not implemented yet.
- **Runtime size**: the release binary vs `Electron.app` (or Electron's `dist/`).
- **App bundle**: `app.js` vs the Vite output loaded by Electron.

Electron's `chrome_crashpad_handler` detaches from the process tree and is not counted
(a few MiB), which slightly favors Electron.

### First results

macOS, Apple Silicon, Electron 45.6, 2026-12-03, idle after 15 s:

| App | Memory | Processes | Runtime size | App bundle |
|---|---|---|---|---|
| Electrust | 216.7 MiB | 1 | 50.2 MiB | 203 KiB |
| Electron | 88.0 MiB | 4 | 251.9 MiB | 217 KiB |

Electrust is 5x smaller on disk but uses about 2.5x the memory today. `footprint -p
<pid>` shows why: about 173 MB of Electrust's footprint is GPU memory owned by
Vello/wgpu ("Owned physical footprint (graphics)"); the rest (V8, React, scene tree,
Taffy, fonts) is roughly 45 MB. Cutting that GPU memory is tracked in `TASKS.md`.

## Scene tree benchmarks

`crates/ui-engine/benches/scene_tree.rs` measures the engine's CPU work with
[Criterion](https://crates.io/crates/criterion), through its public API, on
generated trees of 1,000 and 10,000 nodes (`rawText` nodes included).

```bash
pnpm bench                                       # = cargo bench -p ui-engine (about 4 min)
pnpm bench -- --test                             # run every benchmark once (a quick check)
pnpm bench -- layout_resize                      # only the groups matching a filter
pnpm bench -- --save-baseline main               # save a baseline...
pnpm bench -- --baseline main                    # ...and compare a later run against it
```

Two tree shapes, both a column of rows under the window root:

- `boxes`: each row is a horizontal box with 9 cells that share its width. No text, so
  it measures Taffy and the tree alone.
- `list`: each row holds an icon box, a `text` label and a trailing box, like a real list.
  Labels are distinct ASCII sentences in a box 25% of the row wide, so they wrap and their
  line breaks follow the window width. Text uses the Inter fixture
  (`crates/ui-engine/testdata/fonts`), registered as `Inter`, so shaping does not depend on
  the machine's fonts.

| Group | Timed |
|---|---|
| `apply_batch` | One batch creating and attaching the whole tree, on a fresh `SceneTree` |
| `layout_cold` | The first `compute_layout` of a freshly built tree (includes the first shaping) |
| `layout_resize` | `compute_layout` at a new window width (1 px more each call, 200 widths) |
| `layout_update` | One `updateProps` changing a middle row's width, then `compute_layout` |
| `resize_frame` | A resize plus `paint` of the whole tree at scale 2: the CPU side of a resize frame |

Setup (building the batch, the system font scan, the first layout) is never timed.
CI only compiles the benchmarks (`clippy --all-targets`). Shared runners are too noisy to
gate on timings.

### First results

Apple M4, macOS, rustc 1.100.1, 2026-12-08. Median of each Criterion estimate:

| Group | `boxes` 1k | `boxes` 10k | `list` 1k | `list` 10k |
|---|---|---|---|---|
| `apply_batch` | 0.47 ms | 6.2 ms | 2.8 ms | 275 ms |
| `layout_cold` | 0.35 ms | 6.5 ms | 4.6 ms | 48.5 ms |
| `layout_resize` | 0.24 ms | 2.6 ms | 0.39 ms | 14.8 ms |
| `layout_update` | 0.13 ms | 3.6 ms | 0.24 ms | 3.5 ms |
| `resize_frame` | 2.0 ms | 29.4 ms | 2.6 ms | 35.6 ms |

A 1,000-node resize frame takes 2–3 ms of CPU, well inside a 60 fps frame (16.7 ms).
`apply_batch` on the 10k `list` is about 100x its 1k time, not 10x: every `appendChild`
scans all dirty paragraphs (`SceneTree::insert`), which is quadratic in a batch that
creates many paragraphs. It is tracked in `TASKS.md`.
