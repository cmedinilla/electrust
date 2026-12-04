# Design

## Context

`host-config.ts` enqueues a command for every host operation, render phase included:
`createInstance` → `createNode`, `createTextInstance` → `createNode` + `setText`,
`appendInitialChild` → `appendChild`. `resetAfterCommit` sends the whole `pending` list in
one bridge call. `createInstance` also stores the instance in `container.instances`
(text instances are not stored); only `detachDeletedInstance`, which React calls for
committed instances it deletes, removes entries.

React builds host instances bottom-up in `completeWork`, during the render phase. When a
render is thrown away, React does not tell the host config. With one root, the next
commit always comes from a render that started after the discarded one was abandoned
(React restarts from a fresh stack on interruption), so by the time `resetAfterCommit`
runs, every instance of the committed tree is connected to the root container through
the commands of that same batch, and any instance created since the previous commit that
is not connected belongs to a discarded render.

On the native side, `SceneTree` only destroys nodes through `removeChild`, so a node that
is created and never attached lives forever. The proposal has the motivation; the spec
deltas define the behavior.

## Goals / Non-Goals

**Goals:**
- Native nodes from discarded renders are never created.
- The JS instance map holds only instances of the committed tree.
- Cost proportional to the instances created since the last commit, not the tree size.
- Real React tests of the behavior, plus a native guard in `pnpm smoke`.

**Non-Goals:**
- Multiple roots or windows (a separate TASKS.md item); the reasoning above assumes one.
- A native "destroy detached node" command or periodic native GC.
- `display: none` for Suspense hiding (separate item; hidden committed trees stay attached).

## Decisions

### 1. Drop discarded work in JS, before the bridge

At `resetAfterCommit`, compute the set of orphans: instances created since the previous
commit that are not reachable from the container. Remove from the batch every command
whose node ids are all orphans, delete those instances from `instances`, then send what
is left (or nothing).

Alternatives:
- A `destroyNode` protocol command for orphan roots. Works, but the native side would
  create and immediately destroy every discarded subtree, and it needs a protocol change
  mirrored in Rust and TS.
- Native GC: destroy every detached node after each batch. Simple, but it moves a
  React-specific rule (detached at the end of a batch means garbage) into `ui-engine`,
  which by design knows nothing about React, and it would hide renderer bugs.

### 2. Parent pointers in JS

`Instance` and `TextInstance` gain a mutable `parent: NodeId | null`. It is set by
`appendInitialChild`, `appendChild`, `appendChildToContainer`, `insertBefore` and
`insertInContainerBefore`, and cleared by `removeChild` / `removeChildFromContainer`. An
instance is reachable when following `parent` leads to `ROOT_NODE_ID`. A lookup table
from id to instance covers text instances too (a separate `created` list for the current
commit window holds the candidates; text instances are not added to the event map).

Only instances created since the previous commit are checked, each in O(depth), and the
window is cleared after every commit.

### 3. Command filtering rule

A command is dropped when every node id it names (`id`, or `parent`/`child`/`before`) is
an orphan. A command that mixes an orphan with a non-orphan id would mean the reasoning in
Context is wrong; it is kept and logged with `console.error` so the problem is visible in
the native log and caught by the leak check (Decision 5) instead of silently corrupting
the tree. The container's id is never an orphan.

### 4. Test harness: `node --test` with a fake bridge

Tests live in `packages/react-renderer/test/*.test.ts`, outside `src/`, so `src/` stays
free of Node types (invariant 9). They run with `node --test`, which strips TypeScript
types natively on Node ≥ 22.18 (the repo requires Node ≥ 22; CI's `setup-node` with `22`
resolves the latest 22.x). A `test/tsconfig.json` extends the base config with
`types: ["node"]` and `@types/node` as a dev dependency, and `pnpm typecheck` covers it.

Each test calls `createRoot({ bridge })` with a fake bridge that records batches and
replays them into a minimal JS model of the scene tree (create, append, insert, remove),
so a test can assert both "no command for X" and "no detached node". Async React work is
settled by awaiting macrotasks until no new batch arrives. A root `pnpm test` script runs
the package tests and is added to `pnpm check`; CI's `lint` job gets a `pnpm test` step.

### 5. Native guard: `SceneTree::detached_count` + headless check

`detached_count()` returns the number of nodes minus those reachable from the root (one
walk). `--headless` checks it after the clicks and fails with the count. It costs one walk
per smoke run and catches leaks from any future renderer bug end to end, including the
mixed-command case of Decision 3. `debug_dump` stays limited to attached nodes.

## Risks / Trade-offs

- [The assumption that orphans at commit time are garbage is wrong in some React path,
  for example a future reconciler that reuses instances from an abandoned render] → A
  wrongly dropped node would make a later command reference an unknown id, which
  `apply_batch` logs as an error; the React tests cover mount-time suspension and
  resolution, and pinning `react-reconciler` 0.34 keeps behavior stable. Bumps re-run the
  tests.
- [Node's type stripping rejects TS-only syntax such as enums or parameter properties] →
  Tests use plain types only; `src/` already avoids those constructs.
- [Scheduler timing in Node differs from deno_core's loop] → Tests settle by waiting for
  quiescence rather than counting ticks.

## Migration Plan

No migration. Ids stay monotonic; discarded ids are simply never sent. Rollback is
reverting the change's commits.
