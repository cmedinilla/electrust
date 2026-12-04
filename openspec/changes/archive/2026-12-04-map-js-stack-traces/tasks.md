# Tasks

## 1. Bundle loader with source map hooks

- [x] 1.1 Add `crates/js-runtime/src/loader.rs` with `BundleLoader` (`resolve` via `deno_core::resolve_import`, `load` always errors, `load_external_source_map` reads `file:` URLs from disk and returns `None` on any failure, `source_map_source_exists` returns `Some(path.is_file())` for `file:` URLs); verify with `cargo build -p js-runtime`
- [x] 1.2 Pass `Rc::new(BundleLoader)` as `RuntimeOptions::module_loader` in `UiRuntime::new` and update the crate docs in `lib.rs`; verify the existing `cargo test -p js-runtime` tests still pass
- [x] 1.3 Add unit tests in `loader.rs` for the hooks: an existing `file:` map is returned, a missing file, a non-`file:` URL and a directory return `None`/`Some(false)`; verify with `cargo test -p js-runtime loader`

## 2. End-to-end mapping tests

- [x] 2.1 Add a test helper that writes `app.js`, a hand-written `app.js.map` (relative `sources: ["../src/App.tsx"]`, one VLQ segment per line) and optionally `src/App.tsx` into a unique directory under `std::env::temp_dir()`, and loads it with `load_bundle_file`; verify a bundle that does not throw loads with it
- [x] 2.2 Test "Error logged from JS": the bundle catches an error and commits `err.stack` through `op_commit_ui_batch`; assert the stack names `src/App.tsx` at the mapped line and not `app.js`; verify with `cargo test -p js-runtime`
- [x] 2.3 Test "Throwing event listener" (the bundle replaces `console.error` to commit the logged stack), "Uncaught error in a timer" (error text from `tick`) and "Error during bundle evaluation" (error text from `load_bundle_file`); assert each names `App.tsx` and the mapped line; verify with `cargo test -p js-runtime`
- [x] 2.4 Test the fallbacks: map file missing, corrupt map JSON, and `src/App.tsx` absent (bundle file name with mapped line); assert the bundle still loads and the frame location is as specified; verify with `cargo test -p js-runtime`
- [x] 2.5 Make `load_bundle` return the error of a top-level `throw` (one non-blocking event-loop turn after `mod_evaluate`, see design), so "Error during bundle evaluation" fails the load; verify `evaluation_error_is_mapped` passes with `cargo test -p js-runtime`

## 3. Integration and bookkeeping

- [x] 3.1 Manually confirm with the real build: temporarily throw from an `onClick` in `packages/app-ui/src/App.tsx`, run `pnpm build` and `cargo run -p app-shell -- --headless`, check the logged error names `App.tsx` with the right line, then revert the throw
- [x] 3.2 Tick "Map JS stack traces through the Vite sourcemap" in `TASKS.md` and mention source-mapped errors where `ARCHITECTURE.md` describes bundle loading (if it does); verify `git diff` shows both
- [x] 3.3 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR, so `openspec/changes/` holds only `archive/` before merging.
