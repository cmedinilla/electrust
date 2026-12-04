# Tasks

## 1. Renderer test harness

- [x] 1.1 Add `@types/node` as a dev dependency of `@electrust/react-renderer` with `pnpm add -D` (never edit the lockfile by hand) and create `packages/react-renderer/test/tsconfig.json` extending the base config with `types: ["node"]`; verify `pnpm typecheck` covers it and `src/` still compiles without Node types
- [x] 1.2 Write `test/harness.ts`: a fake bridge that records batches and replays them into a minimal JS scene-tree model (create, append, insert, remove, detached count), plus a helper that waits until no new batch arrives; verify with a test that mounting a 3-node tree yields one batch and 0 detached nodes (`node --test packages/react-renderer/test/`)
- [x] 1.3 Add a `test` script to `@electrust/react-renderer` and a root `pnpm test`, include it in `pnpm check`, and add a `pnpm test` step to the CI `lint` job; verify `pnpm check` runs the tests

## 2. Drop discarded render work

- [x] 2.1 Write the failing test first: a new `Suspense` boundary whose primary content is a `box` next to a child that suspends on mount; verify it fails on the current renderer (a command for that `box` is sent and the model reports detached nodes)
- [x] 2.2 Track `parent` on `Instance` and `TextInstance` in every attach/insert/remove host method, and keep the instances created since the last commit; verify with a test that a committed tree's instances are all reachable after mount and after a move and a removal
- [x] 2.3 In `resetAfterCommit`, compute orphans, drop commands whose node ids are all orphans, log commands that mix orphan and non-orphan ids, delete orphans from `instances`, and skip the op when nothing is left; verify the 2.1 test passes and a test where only discarded work is pending makes no op call
- [x] 2.4 Verify with a test that resolving the suspended promise commits the primary content with new ids, all reachable, and that events still reach committed instances (instance map intact)
- [x] 2.5 Replace the "leaked natively for now" note in the `host-config.ts` header with the new rule; verify by reading it against the spec delta

## 3. Native leak guard

- [x] 3.1 Add `SceneTree::detached_count()`; verify with `ui-engine` tests for a never-appended node (1), a detached subtree (2), and a removed subtree (0)
- [x] 3.2 Make `--headless` fail with the detached count after the clicks; verify `pnpm smoke` still prints the `OK` line, and that a temporary extra unattached `createNode` in the headless path makes it fail (then revert it)

## 4. Docs, roadmap and integration

- [x] 4.1 Document `pnpm test` in `README.md` (commands table) and `AGENTS.md` (Commands); update the `ARCHITECTURE.md` notes on discarded renders if any; verify by reading the changed lines
- [x] 4.2 Tick "GC native *detached* nodes created by discarded renders" in `TASKS.md`; verify the line reads `- [x]`
- [x] 4.3 Run `pnpm check && pnpm smoke`; verify both pass
- [ ] 4.4 Archive the change with `/openspec-archive-change` in the same PR, as required by the `openspec archived` check; verify `openspec/changes/` holds only `archive/`
