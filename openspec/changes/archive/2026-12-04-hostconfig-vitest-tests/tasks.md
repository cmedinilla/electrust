# Tasks

## 1. Switch the runner to vitest

- [x] 1.1 Run `pnpm add -D vitest --filter @electrust/react-renderer`, which updates `pnpm-lock.yaml` through pnpm. Verify that `pnpm install --frozen-lockfile` succeeds.
- [x] 1.2 Set up vitest:
  - add `packages/react-renderer/vitest.config.ts` with `include: ["test/**/*.test.{ts,tsx}"]` and `environment: "node"`;
  - set the `test` script to `vitest run`;
  - in `test/tsconfig.json`, set `jsxImportSource: "@electrust/react-renderer"`, include `.tsx`, and drop `erasableSyntaxOnly` and its comment.

  Verify with `pnpm --filter @electrust/react-renderer typecheck`.
- [x] 1.3 Port `mount`, `discarded-renders` and `windows` tests from `node:test`/`node:assert` to vitest's `test`/`expect`, keeping the same checks. Verify that `pnpm test` runs 10 passing tests under vitest.
- [x] 1.4 Add a JSX smoke test (`test/jsx.test.tsx`). It renders `<box><text>hi</text></box>` and checks the `createNode` kinds `box`, `text` and `rawText`, which proves the Electrust `jsx-runtime` resolves under vitest. If it does not resolve, apply the `oxc.jsx.importSource` or alias fallback from design.md. Verify that the test passes.
- [x] 1.5 Update the docs that name `node --test`:
  - `README.md`: the `pnpm test` row;
  - `AGENTS.md`: the `pnpm test` command comment;
  - `.github/workflows/ci.yml`: the comment on the `pnpm test` step.

  Verify that `grep -rn "node --test" --exclude-dir=node_modules --exclude-dir=archive .` finds nothing outside `openspec/changes/`.

## 2. Props and wire format tests

- [x] 2.1 In `test/props.test.tsx`, test `toWireProps`:
  - the five event props map to their event kinds;
  - functions never appear in the result;
  - `testID` becomes `testId`;
  - a missing style becomes `{}`.

  Verify with `pnpm test`.
- [x] 2.2 In the same file, test minimal prop updates through a root:
  - re-rendering with a new inline `onClick` sends no `updateProps`, and a dispatched click calls the new function;
  - changing `backgroundColor` sends one `updateProps` with the full wire props;
  - changing `testID` sends `updateProps`;
  - adding or removing a handler sends `updateProps` with the updated `listeners`.

  Verify with `pnpm test`.

## 3. Tree and commit tests

- [x] 3.1 Add `childrenOf(id)` to `SceneModel` in `test/harness.ts`. Verify that the existing tests still pass.
- [x] 3.2 In `test/tree.test.tsx`, cover node ids, host elements and batched commits:
  - two new instances get consecutive ids greater than 0;
  - a string directly inside `<box>` logs `text "..." must be wrapped in <text>` (spied with `vi.spyOn(console, "warn")`) and still creates the run;
  - a state update sends exactly one commit;
  - a re-render that changes nothing sends no commit.

  Verify with `pnpm test`.
- [x] 3.3 In the same file, test reorders and text:
  - moving a keyed item before a sibling sends `insertBefore`;
  - reversing a keyed list moves the existing nodes (React appends them at the end) without recreating them, and `childrenOf` the parent matches the new order with no `SceneModel` errors;
  - removing an item leaves `detachedCount() === 0`;
  - changing a text child sends `setText`.

  Verify with `pnpm test`.

## 4. Event routing and Suspense visibility tests

- [x] 4.1 In `test/events.test.tsx`, test routing through `bridge.dispatch`:
  - a click handler's state update is committed (a `setText` appears in `bridge.commits`) before `dispatch` returns, with no `settle`;
  - an unknown target id and a node with no handler for that kind are ignored without throwing;
  - a click on a child does not call its parent's `onClick`.

  Verify with `pnpm test`.
- [x] 4.2 In `test/suspense.test.tsx`, test Suspense visibility:
  - content that is already shown and then suspends on an update is sent with `opacity: 0`, and its text runs with `""`, while its nodes stay attached;
  - after the data resolves, the real props and text are sent again.

  Verify with `pnpm test`.

## 5. Integration

- [x] 5.1 Tick the `HostConfig` unit tests item in `TASKS.md`. Run `pnpm check && pnpm smoke` and verify that both pass. Confirm that the vitest summary lists every test file and has no skipped or `fails` tests. If a test exposed a renderer bug, record it as a skipped test with a TODO and report it to the user instead.

## Workflow follow-up

- Archive the change with `/openspec-archive-change` before merging, as the `openspec archived` CI check requires.
