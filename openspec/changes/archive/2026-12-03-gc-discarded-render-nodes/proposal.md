# Proposal

## Why

The React renderer queues `createNode`, `setText` and `appendChild` during the render
phase. When React throws a render away instead of committing it (a sibling that suspends
on mount, an interrupted transition, React 19's prerendering of suspended siblings),
those commands are still sent with the next commit. The scene tree then holds native
nodes that are never attached and never freed, and the renderer's `instances` map keeps
their JS instances alive. Apps that use Suspense or transitions leak a little on every
discarded render. This is the TASKS.md item "GC native *detached* nodes created by
discarded renders (concurrent mode / Suspense)".

## What Changes

- The renderer tracks, in JS, the parent of every host instance it creates. At
  `resetAfterCommit`, an instance created since the previous commit that is not reachable
  from the root container belongs to a discarded render.
- Commands that only concern such instances are dropped from the batch before it crosses
  the bridge, so the native side never creates those nodes. Their instances are removed
  from the `instances` map.
- The scene tree can report how many nodes are detached (created but not reachable from
  the root), and `--headless` fails if any remain once the JS loop settles, so the smoke
  test guards against regressions end to end.
- A JS test harness for the renderer (`node --test`, with a fake bridge) runs real React
  renders, including a Suspense boundary that suspends on mount, and is part of
  `pnpm check`.
- No change to the wire protocol: no new command is needed, because discarded nodes never
  reach the native side.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `react-renderer`: `Batched commits` no longer sends commands for instances of discarded
  renders; new requirement for discarding those instances.
- `scene-tree`: new requirement to report detached nodes.
- `app-shell`: new requirement: `--headless` fails when detached nodes remain.

## Impact

- `packages/react-renderer/src/host-config.ts` (parent tracking, filtering in
  `resetAfterCommit`), and `index.ts` only if the container shape changes.
- New `packages/react-renderer/test/` with its own `tsconfig.json`; `@types/node` as a dev
  dependency of `@electrust/react-renderer` (tests only, never in `src/`); a `test`
  script wired into `pnpm check`. CI already runs `pnpm check`'s steps through `lint`;
  the new script is added there.
- `crates/ui-engine/src/scene_tree.rs` (detached count) and
  `crates/app-shell/src/headless.rs` (smoke check).
- No change to `core-protocol`, `protocol.ts`, `js-runtime` or painting.
