# Design

## Context

`packages/react-renderer` runs its tests today with:

```
node --test 'test/**/*.test.ts'
```

Node 22 strips the types but transforms nothing else. That is why `test/tsconfig.json`
sets `erasableSyntaxOnly`, and why the tests build trees with `createElement`.

`test/harness.ts` holds the test doubles:

- `FakeBridge` records commits per window and window requests, and dispatches events.
- `SceneModel` replays batches structurally and reports invalid commands and detached
  nodes.
- `settle()` waits until no new commit arrives for 500 ms.

The renderer keeps state at module level, and tests share it unless each file gets its
own module graph:

- `nextId` and `currentUpdatePriority` in `host-config.ts`;
- the `mainRootTaken` `WeakSet` in `index.ts`.

The requirements under test are the existing ones in
`openspec/specs/react-renderer/spec.md`. This change does not modify any of them.

## Goals / Non-Goals

**Goals:**
- vitest is the runner, and test files can be `.ts` or `.tsx`.
- Every `react-renderer` requirement that is testable without V8 has at least one test
  through a real root and the `FakeBridge`. "Electrust JSX runtime" is excluded: it is a
  type-level check that `pnpm typecheck` already covers.
- `pnpm test` stays the one entry point for local runs, `pnpm check` and CI.

**Non-Goals:**
- No browser or jsdom environment. The renderer has no DOM.
- No coverage thresholds or coverage reporting in CI.
- No fake timers: React's scheduler is left on real time (see Risks).
- No changes to `src/`. A test that exposes a bug is marked `test.fails` or skipped with
  a TODO, and the bug is reported to the user rather than fixed here.

## Decisions

### Test the host config through `createRoot`, not by calling `hostConfig` methods

The tests render JSX into a root built with `createRoot({ bridge: fakeBridge })` and
assert on `bridge.commits` and `bridge.model`.

- *Alternative:* call `hostConfig.createInstance`, `commitUpdate` and the other methods
  directly with a hand-built container. That pins the call sequence the tests assume,
  not the one React actually produces. The real bugs here (discarded renders, ordering,
  container routing) only show up with the real reconciler driving the calls.
- `toWireProps` is a pure exported function, so it gets direct unit tests for the event
  prop mapping.

### vitest 5 with a package-local `vitest.config.ts`

- `test.include: ["test/**/*.test.{ts,tsx}"]`
- `environment: "node"`
- the default `isolate: true`, so each file gets fresh module state (`nextId`, the main
  root lock).

vitest reuses the Vite 8 toolchain already used by `packages/app-ui`, so there is no
second transformer to keep aligned.

*Alternative:* `tsx`/`esbuild-register` on top of `node --test`. That adds JSX but keeps
the weak diffs and the missing watch mode, and the roadmap explicitly asks for vitest.

### JSX in tests via `jsxImportSource: "@electrust/react-renderer"`

`test/tsconfig.json` sets `jsx: "react-jsx"` (inherited) and
`jsxImportSource: "@electrust/react-renderer"`, so tests type-check against the same
`JSX` namespace as apps: only `<box>` and `<text>`. The import resolves through the
package's own `exports` (self-reference).

If Vite's transform does not pick up `jsxImportSource` from `test/tsconfig.json`, the
setting is repeated in `vitest.config.ts` (`oxc.jsx.importSource`). A
`resolve.alias` for `@electrust/react-renderer/jsx-runtime` → `src/jsx-runtime.ts`
covers the case where self-reference does not resolve.

### Assertions with `expect`; port existing tests in place

The new tests use vitest's `expect`. The existing files switch `node:test` to `vitest`
and their `node:assert/strict` calls to `expect`, with the same checks. They stay `.ts`
files built with `createElement`, to keep the port reviewable: same assertions, smaller
diff.

### New test files, grouped by requirement

Each file below lists the requirements it covers.

- `test/props.test.tsx`:
  - Minimal prop updates: an inline handler replaced, a style change, a `testID`
    change, a handler added or removed.
  - Event props: `toWireProps` listeners, and functions never on the wire.
- `test/tree.test.tsx`:
  - Node ids: consecutive and greater than 0.
  - Host elements: the warning for text outside `<text>`, checked with `vi.spyOn`.
  - Batched commits: one commit per update, and no commit when a re-render changes
    nothing.
  - Keyed reorders produce `insertBefore`, and the `SceneModel` order matches.
  - Text updates produce `setText`.
- `test/events.test.tsx`, for event routing:
  - The resulting batch is committed before `dispatch` returns.
  - Unknown targets and nodes without a handler are ignored.
  - There is no bubbling to a parent's handler.
- `test/suspense.test.tsx`, for Suspense visibility:
  - Already-shown content that suspends is sent with `opacity: 0`, and text runs set to
    `""`.
  - When it resolves, the real props and text are sent again.

`SceneModel` gains a small `childrenOf(id)` accessor so the reorder tests can check
order. Nothing else in the harness changes behavior.

## Risks / Trade-offs

- [Real-time `settle()` makes the suite slow (≥ 500 ms per await)] → Synchronous paths
  (events, which flush synchronously) assert without `settle`. Files run in parallel
  under vitest. Fake timers stay out of scope because React's scheduler also uses
  `MessageChannel`/`setImmediate` in Node, and faking only some of them makes tests
  hang.
- [Module-level state leaks between tests in one file] → Each test unmounts its root
  and settles, as the existing tests do. Assertions on ids are relative (consecutive,
  greater than 0), never absolute values.
- [vitest or Vite resolves the JSX runtime differently than the app bundle] → Tests
  import the package's own `jsx-runtime`, the file the app bundle uses. One test
  renders JSX and checks the `createNode` kinds, which fails loudly if the wrong
  runtime is picked.
- [A new dev dependency] → It goes only in `packages/react-renderer` devDependencies
  and never into the app bundle.

## Migration Plan

All in one PR:

1. Add the dependency.
2. Port the existing tests and confirm they pass.
3. Add the new tests.
4. Update the docs.

Rollback is reverting the PR. Nothing outside the test tooling depends on the runner.
