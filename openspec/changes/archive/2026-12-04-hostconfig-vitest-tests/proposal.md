# Proposal

## Why

The renderer's tests run on `node --test` with Node's type stripping. That setup cannot
compile JSX, so tests have to build trees with `createElement`, and it has no watch mode
and gives poor failure diffs. The tests that exist (mount, discarded renders, windows)
also leave most `HostConfig` requirements in `openspec/specs/react-renderer/spec.md`
untested: minimal prop updates, event props, node ids, reordering, text handling,
Suspense visibility and event routing details. A bug in any of these would only show up
in `pnpm smoke` or when someone runs the app by hand. This is the last open test item of
Phase 1 before later phases (scroll, `display: none`, `zIndex`) start changing the
host config.

## What Changes

- Replace `node --test` with **vitest** as the test runner of `packages/react-renderer`.
  `pnpm test`, `pnpm check` and CI keep the same entry points.
- Port the 10 existing tests and `test/harness.ts` (the `FakeBridge` and `SceneModel`)
  to vitest. Their assertions stay the same.
- Add `HostConfig` unit tests, written in JSX (`.tsx`), that drive real React roots
  against the `FakeBridge`. Each test checks the batches that cross the bridge and the
  resulting `SceneModel`. Together they cover every `react-renderer` requirement that has
  no test today:
  - Node ids
  - Host elements, including the text-outside-`<text>` warning
  - Batched commits, including no op call when nothing changed
  - Minimal prop updates
  - Event props
  - Event routing: synchronous commit, unknown targets, no bubbling
  - Reordering with `insertBefore`
  - Suspense visibility
- Update the docs that name the runner (`README.md`, `AGENTS.md`, the comment in
  `.github/workflows/ci.yml`) and tick the `TASKS.md` item.
- No runtime code changes. If a test finds a bug, the fix is reported and handled
  separately, not folded into this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. This is test tooling and coverage only. The tests check the existing
`react-renderer` requirements as they are written, and no requirement changes, so the
change sets `skip_specs: true`.

## Impact

- `packages/react-renderer`:
  - `package.json`: the `test` script and a new `vitest` dev dependency, added with
    `pnpm add`. `pnpm-lock.yaml` is updated by pnpm, never by hand.
  - `vitest.config.ts`: new.
  - `test/tsconfig.json`: JSX and `.tsx` support; `erasableSyntaxOnly` is dropped.
  - `test/*`: the ported tests plus the new ones.
- `src/` is untouched, and so are the app bundle, the Rust crates and the wire protocol.
- CI runs the same `pnpm test` step on all 3 OSes. vitest needs Node `^22.12`, and the
  repo already requires Node 22 or later.
