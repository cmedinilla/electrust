# Benchmarks: Electrust vs Electron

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

## What is measured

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

## First results

macOS, Apple Silicon, Electron 45.6, 2026-12-03, idle after 15 s:

| App | Memory | Processes | Runtime size | App bundle |
|---|---|---|---|---|
| Electrust | 216.7 MiB | 1 | 50.2 MiB | 203 KiB |
| Electron | 88.0 MiB | 4 | 251.9 MiB | 217 KiB |

Electrust is 5x smaller on disk but uses about 2.5x the memory today. `footprint -p
<pid>` shows why: about 173 MB of Electrust's footprint is GPU memory owned by
Vello/wgpu ("Owned physical footprint (graphics)"); the rest (V8, React, scene tree,
Taffy, fonts) is roughly 45 MB. Cutting that GPU memory is tracked in `TASKS.md`.
