# Design

## Context

deno_core 0.413 already does the mapping work:

- At compile time V8 reports each module's `sourceMappingURL`; deno_core resolves it
  against the module URL and stores it, undecoded, in its `SourceMapper`.
- `SourceMapper` is used by the isolate's `prepareStackTrace` callback (installed by
  default), so `error.stack` is mapped, and by `JsError` construction, so errors returned
  from `load_main_es_module_from_code`, `mod_evaluate`, `poll_event_loop` and
  `execute_script` are mapped too.
- Decoding is lazy and LRU-cached (`source_map.rs`): a map is only read and parsed the
  first time a frame from that file is formatted.

What is missing is the I/O. For an external (non-`data:`) URL, `SourceMapper` calls
`ModuleLoader::load_external_source_map`, and to rewrite the file name it calls
`ModuleLoader::source_map_source_exists`. `UiRuntime::new` sets no `module_loader`, so
deno_core uses `NoopModuleLoader`, whose hooks return `None`: frames stay in
`dist/app.js`.

The Vite build already emits `dist/app.js.map` with relative `sources`
(`../src/App.tsx`, `../../../node_modules/.pnpm/react@.../react.production.js`) and
`sourcesContent`.

## Goals / Non-Goals

**Goals:**

- Map frames from the app bundle through `app.js.map` in both `error.stack` and
  host-side errors, with no cost until an error is actually formatted.
- Never let source-map trouble break or slow down startup.

**Non-Goals:**

- Loading modules: the bundle stays one self-contained ES module (invariant 11). The
  new loader does not resolve or load imports; `load_main_es_module_from_code` keeps
  passing the code in directly.
- Source lines in `JsError` output (`get_source_mapped_source_line`), inline
  `data:` maps from Vite (deno_core already handles those), and remote maps.
- Mapping `ext:` frames from `bootstrap.js` (they are not transpiled).
- Hot reload or re-reading a map after it changes on disk.

## Decisions

### A dedicated `BundleLoader` instead of `FsModuleLoader`

Add a small `ModuleLoader` in `crates/js-runtime/src/loader.rs` and pass it as
`RuntimeOptions::module_loader`. It implements:

- `resolve` / `load`: behave like `NoopModuleLoader`: `resolve` delegates to
  `deno_core::resolve_import` (deno_core may resolve the main module's own specifier)
  and `load` always errors. The bundle never imports anything, so this keeps "no module
  loader" true and makes an accidental import fail loudly.
- `load_external_source_map(url)`: only for `file:` URLs, read the file into bytes;
  `None` on any error (missing file, permission, non-file URL).
- `source_map_source_exists(url)`: for `file:` URLs, `Some(path.is_file())`; `None`
  otherwise.

*Alternative:* `deno_core::FsModuleLoader`. It would also resolve and load imports
from disk, quietly breaking invariant 11, and in 0.413 it does not implement
`load_external_source_map` anyway.

### Original file names only when the source exists

deno_core rewrites the frame's file name only if `source_map_source_exists` returns
`Some(true)`; otherwise it keeps the bundle name with the mapped line and column. We
keep that behavior (it is what the "Original source not on disk" scenario describes):
a shipped app without its sources still gets correct line numbers, and paths into
`node_modules` resolve normally during development.

*Alternative:* always rewrite from the map. Rejected because it would print paths to
files that do not exist on the user's machine.

### No new dependencies

Reading a file needs only `std::fs`; `deno_core` already depends on `sourcemap` and does
the parsing. Tests write a small bundle and a hand-written map (a few VLQ segments, one
per line) into a unique directory under `std::env::temp_dir()`, and load it with
`load_bundle_file` so the specifier is a real `file:` URL.

*Alternative:* `tempfile` and `sourcemap` as dev-dependencies to build maps
programmatically. Not worth two dependencies for three fixtures.

### Surface top-level throws from `load_bundle`

Found while implementing: deno_core treats a top-level `throw` as an unhandled promise
rejection, so `mod_evaluate` resolves `Ok` and the error only comes out of the next
`poll_event_loop`. `load_bundle` therefore succeeded for a throwing bundle, which broke
the existing "Bundle loading" requirement, and the shell only saw the error on its
first tick. `load_bundle` now runs one non-blocking event-loop turn after evaluation and
returns its error (already source-mapped). It does not wait for pending work, so React's
timers and promises still run from the shell's `tick`.

*Alternative:* `run_event_loop` until idle. Rejected because it would block loading on
timers the app schedules at startup.

## Risks / Trade-offs

- [The first error pays to read and parse a ~1 MB map on the main thread] → It happens
  once (cached), only on the error path, never at startup.
- [deno_core changes the `ModuleLoader` source-map hooks in a later version] → The
  tests assert on mapped output end to end, so a silent regression fails `cargo test`.
- [`file:` maps let a bundle read arbitrary local files as source maps] → The bundle is
  trusted app code that already runs with native ops; we only read, never expose, the
  bytes, and only parse them as a source map.
- [Production builds are minified, so frame function names stay mangled] → Lines,
  columns and files are what this change promises; mapping names via `names` is out of
  scope.

## Migration Plan

None: the runtime API (`UiRuntime::new`, `load_bundle`, `load_bundle_file`) does not
change. Rolling back is removing the loader from `RuntimeOptions`.
