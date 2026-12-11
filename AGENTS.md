# AGENTS.md

Guide for coding agents (and people) working in this repository.
Product context: [`README.md`](./README.md) · Design: [`ARCHITECTURE.md`](./ARCHITECTURE.md) · Backlog: [`TASKS.md`](./TASKS.md).

## Overview

Electrust is a desktop runtime. The pipeline is: React + TS (Vite bundle) → embedded V8
(`deno_core`) → mutation batches → Rust scene tree → Taffy layout → Vello/WGPU rendering
in a winit window. Monorepo: Cargo workspace (`crates/`) + pnpm workspace (`packages/`).

## Commands

```bash
pnpm install                         # JS dependencies
pnpm build                           # bundle → packages/app-ui/dist/app.js (the binary needs it)
pnpm check                           # fmt --check + clippy -D warnings + cargo test + tsc + pnpm test + spec validation
pnpm test                            # React renderer tests (vitest, fake bridge in packages/react-renderer/test)
pnpm smoke                           # e2e without a GPU: build + `electrust --headless`
pnpm bench                           # Criterion benchmarks of ui-engine (`pnpm bench -- --test` runs each once)
cargo test -p <crate>                # one crate's tests
cargo run -p app-shell               # window (run `pnpm build` first)
ELECTRUST_DUMP_TREE=1 cargo run -p app-shell   # prints the scene tree
```

**Before calling a task done**, `pnpm check && pnpm smoke` must pass. If you change the
protocol, the renderer or the event loop, you must run `pnpm smoke`. It is the only test
that goes all the way through JS → Rust → layout → hit-test → JS.

## Specs (OpenSpec)

Behavior is specified with [OpenSpec](https://github.com/Fission-AI/OpenSpec) in
`openspec/`. `openspec/specs/<capability>/spec.md` describes how the system behaves
**today**: `ui-protocol`, `js-runtime`, `scene-tree`, `layout`, `hit-testing`,
`rendering`, `react-renderer`, `app-shell` and `app-bundle`.

- Any change in behavior goes through an OpenSpec change. Run `/openspec-propose`
  (proposal, delta specs, design, tasks), then `/openspec-apply-change`, then
  `/openspec-archive-change`, which merges the deltas into `openspec/specs/`.
- **A PR cannot be merged until its change is archived.** Propose, apply and archive in
  the same PR: nothing may be left under `openspec/changes/` except `archive/`. The
  required CI check `openspec archived` fails otherwise, and the `main` ruleset blocks the
  merge. Commit the archive (moved change + synced `openspec/specs/`) before merging.
- Specs describe observable behavior (requirements with `SHALL` + scenarios), not
  implementation details. Keep them true: if the code and a spec disagree, either the
  code is wrong or the change was missing a spec update.
- Pure refactors, docs-only edits and tests that add no behavior need no change.
- `pnpm spec` lists specs; `pnpm spec:validate` (also part of `pnpm check`) validates them strictly.
- `TASKS.md` is the roadmap; OpenSpec changes are how its items get built.

## Responsibilities

| Path | Does | Must not |
|---|---|---|
| `crates/core-protocol` | JS⇄Rust contract types (`UiCommand`, `UiEvent`, `Style`) | Depend on anything but `serde`/`thiserror` |
| `crates/ui-engine` | `SceneTree`, Taffy sync, hit-testing, `vello::Scene` encoding | Know about V8, winit or the GPU device |
| `crates/js-runtime` | `JsRuntime`, ops, `bootstrap.js`, bundle loading, `tick()`, `dispatch_event()` | Know about Taffy, Vello or winit |
| `crates/app-shell` | Window, GPU (`gpu.rs`), event loop (`app.rs`), `--headless`, `--render-png` (`offscreen.rs`) | Contain layout or protocol logic |
| `packages/react-renderer` | `HostConfig`, batching, event routing, JSX runtime | Call `Deno.*` outside `bridge.ts` |
| `packages/app-ui` | Example app | Use DOM/Node APIs |

`ui-engine` and `js-runtime` do not know about each other; `app-shell` connects them.

## Invariants (do not break)

1. **The protocol lives in two places.** Any change to `crates/core-protocol` must be
   mirrored in `packages/react-renderer/src/protocol.ts` (and vice versa), with the wire
   format tests in `core-protocol/src/lib.rs` updated. Wire format: camelCase, with enums
   tagged by `"op"`.
2. **One V8→Rust crossing per commit or per imperative flush.** Mutations are queued in
   `Container.pending` and sent only from `resetAfterCommit`. Imperative commands issued
   outside a commit (`scrollTo`) are queued in `Container.pendingScrolls` and go with the
   next commit, after its mutations, or together in one op call on the next microtask.
   Do not add per-node ops.
3. **Functions never cross the bridge.** Handlers stay in JS; Rust only receives
   `listeners: EventKind[]`.
4. **`bootstrap.js` must be 7-bit ASCII.** deno_core panics on any non-ASCII character
   in extension code, including arrows or accents in comments.
5. **Create the `JsRuntime` inside the Tokio context** (`tokio.enter()` in `main.rs`).
   Everything runs on the main thread because `JsRuntime` is `!Send`.
6. **Never add `wgpu` as a direct dependency.** Use `vello::wgpu` so the versions cannot drift.
7. **No Taffy/Vello types in the protocol.** `ui-engine/src/layout.rs` does the translation.
8. **Invalid batches are not fatal.** `apply_batch` logs the error and continues. Do not
   turn command errors into `panic!`.
9. **There is no DOM.** `tsconfig.base.json` uses `lib: ["ES2023"]` without DOM types.
   JSX uses `jsxImportSource: "@electrust/react-renderer"`, where only `<box>` and `<text>` exist.
10. **Node id `0` is reserved** for each window's root container (`ROOT_NODE_ID`), and
    window id `0` for the main window (`MAIN_WINDOW_ID`). Node ids are unique across windows.
11. **The bundle is one self-contained ES module.** There is no native module loader.
    `process.env.NODE_ENV` is replaced via `define` in `vite.config.ts`.

## Recipe: add a style property

1. `core-protocol/src/style.rs`: add an `Option<T>` field with `skip_serializing_if`.
2. `react-renderer/src/protocol.ts`: add the same field to `Style`.
3. `ui-engine/src/layout.rs` (`to_taffy`) for layout properties, or `paint.rs` for paint properties.
4. Add tests in `core-protocol` (deserialization) and `ui-engine` (layout/paint).

## Recipe: add an event

1. Add a variant to `EventKind` (Rust) and to `protocol.ts`.
2. Add the prop to `EVENT_PROPS` / `HANDLER_PROP` (`host-config.ts`) and to `EventProps` (`jsx.ts`).
3. Emit it in `app-shell/src/app.rs` from the `WindowEvent` + `tree.hit_test`.

## Code style

- **Language: English everywhere.** Documentation (`*.md`), code, identifiers, comments,
  log messages and commit messages are all in English.
- **Rust:** edition 2024, `cargo fmt`, zero clippy warnings. Binaries use `anyhow` and
  libraries use `thiserror`. No `unwrap()` on runtime paths (tests are fine).
- **TypeScript:** `strict`, `noUncheckedIndexedAccess`, `verbatimModuleSyntax`. Relative
  imports carry the `.ts` extension, and types use `import type`.
- Comments explain *why*, not *what*. TODOs carry a phase: `TODO(phase-4): ...`.

## Pinned versions

deno_core 0.413 · winit 0.30 · taffy 0.16 · vello 0.12 (wgpu 30) · React 19.3 ·
react-reconciler 0.34 · Vite 8 · TypeScript 7 · parley 0.14 · Rust ≥ 1.96.
Before a major bump, check the real API in `~/.cargo/registry/src/` or
`node_modules/@types/*`. These libraries change often and online docs tend to lag behind.
`vello_encoding` is vendored and patched in `vendor/` (see `vendor/README.md`): replace
it on every `vello` bump.

## Git

- Never commit `target/`, `node_modules/` or `dist/`.
- Keep commits small, written in the imperative and prefixed with the area: `ui-engine: ...`, `renderer: ...`.
- When you finish an item in `TASKS.md`, tick it (`[x]`) in the same commit.
