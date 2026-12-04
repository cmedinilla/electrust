# Proposal

## Why

When the app throws, every stack frame points into the bundled `dist/app.js`
(`file:///.../dist/app.js:1:48213` in a minified production build), which is unreadable.
Vite already emits `dist/app.js.map` and appends `//# sourceMappingURL=app.js.map`, and
deno_core already rewrites stack frames through its `SourceMapper`, but nothing loads the
external map: `UiRuntime` uses deno_core's default module loader, whose
`load_external_source_map` returns `None`. Readable traces are the last open item of
Phase 1 in `TASKS.md` and a prerequisite for debugging anything in later phases.

## What Changes

- `UiRuntime` installs its own module loader that loads the external source map a bundle
  references with `sourceMappingURL` from the local file system (only `file:` URLs).
- Stack frames in `error.stack` (as printed by `console.error` and the event-listener
  error path) and in errors returned to the host by bundle loading and `tick` name the
  original source file
  (`src/App.tsx`, `react-renderer/src/host-config.ts`, ...) with its line and column.
- A frame keeps the bundle location when the bundle has no map, the map cannot be read
  or parsed, or the original source file the map names does not exist on disk. A
  missing or broken map is never an error.
- Fix: loading a bundle whose top-level code throws now fails, as the existing "Bundle
  loading" requirement already says. Before, deno_core reported the error only on the
  first tick after a successful load.
- No change to the JS⇄Rust protocol, the renderer or the build: the Vite config already
  emits the map next to the bundle.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `js-runtime`: adds a requirement that JS stack traces are mapped through the bundle's
  external source map, with fallback to bundle locations.

## Impact

- `crates/js-runtime`: new module-loader type passed as `RuntimeOptions::module_loader`;
  new tests with a hand-written bundle + map in a temp directory.
- `crates/app-shell`: no code change expected; error output from `--headless` and the
  window becomes source-mapped.
- Dependencies: none new (`deno_core` already depends on `sourcemap`). Tests may need a
  temp-dir helper; prefer `std::env::temp_dir()` over adding `tempfile`.
- `TASKS.md`: tick "Map JS stack traces through the Vite sourcemap".
