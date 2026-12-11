# Tasks

## 1. Vendored `vello_encoding` with a runtime buffer shift

- [x] 1.1 Copy `vello_encoding` 0.12.0 from `~/.cargo/registry/src/*/` into `vendor/vello_encoding` with its license files, add `[patch.crates-io] vello_encoding = { path = "vendor/vello_encoding" }` and `exclude = ["vendor"]` to the root `Cargo.toml`, let cargo regenerate `Cargo.lock`, and verify `cargo tree -i vello_encoding` shows the path source and `pnpm check` passes with no other change
- [x] 1.2 In `vendor/vello_encoding/src/config.rs`, add a process-wide atomic shift with a public setter, applied to the seven bump buffer sizes in `BufferSizes::new` (`default >> shift`, with a floor so no buffer is empty); verify with a unit test in the vendored crate that shift 0 gives the upstream sizes and shift 3 gives one eighth
- [x] 1.3 Write `vendor/README.md` (upstream version, the exact diff, replace on every `vello` bump) and add the rule to `Pinned versions` in `AGENTS.md` and a note in `ARCHITECTURE.md`; verify `diff -r` against the registry copy shows only `config.rs` (patch and test) and `lib.rs` (re-exports)

## 2. Budget and capacity warning in the renderer

- [x] 2.1 Enable `vello`'s `bump_estimate` feature in the workspace manifest and verify `cargo build -p app-shell` and `pnpm bench -- --test` pass; record `pnpm bench` before and after in the PR description to show the encoding cost
- [x] 2.2 In `crates/app-shell/src/gpu.rs`, define `GPU_BUFFER_SHIFT` (default 3) and its line/segment capacity, honor `ELECTRUST_GPU_BUFFER_SHIFT`, and set the shift before the first `Renderer` is created; do the same in `offscreen.rs` through a shared function; verify with a unit test that the env value is parsed and that invalid values fall back to the default with a warning
- [x] 2.3 Add the per-window over-capacity check before each render, warning once per crossing as the `Scene capacity warning` requirement says; verify with unit tests on the check (pure function over an estimate and the previous state): one warning for eleven frames over capacity, a second after dropping back and crossing again, none for the demo's estimate
- [x] 2.5 Add the glyph term to `Work::estimate` (glyph runs from the scene encoding, budget by size in physical pixels, window scale passed by the caller) per design.md; verify with a CPU-only unit test that measures Inter's ASCII outlines at 8 to 256 px and fails if the budget is below 1.5x the measured average, and a unit test that a text-only scene over capacity warns
- [x] 2.4 Update the `rendering` spec scenarios' wording if implementation details forced a change, and verify `pnpm spec:validate` passes

## 3. Stress test and capacity choice

- [x] 3.1 Move the `boxes` and `list` scene builders out of `crates/ui-engine/benches/scene_tree.rs` into a `ui-engine` module behind a `bench-scenes` feature, with a variant that puts the `list` rows in an `overflow: scroll` container; verify `pnpm bench -- --test` still runs every benchmark
- [ ] 3.2 Add an `#[ignore]`d `stress` test in `app-shell` that renders `boxes` 10k, `list` 1k, `list` 10k (scrolled to the middle) and a text-heavy page (plus a CJK line when a CJK font is installed) offscreen at scale factor 2 with shift 0 and with `GPU_BUFFER_SHIFT`, asserts identical pixels for the scenes the spec requires, and prints each estimate against the capacity; verify with `cargo test -p app-shell -- --ignored stress`
- [ ] 3.3 Run the stress test at shifts 2, 3 and 4 and set `GPU_BUFFER_SHIFT` per design.md (largest passing shift, one step back if headroom is under 2x); if shift 3 fails the required scenes, stop and revisit the 24 MiB limit with the user; record the results, the 10k `list` outcome and a 4K-window check in `bench/README.md`

## 4. Integration

- [ ] 4.1 Run `python3 bench/measure.py --only electrust` and verify the 30 s footprint is below 100 MiB; update the results table and the GPU memory paragraph in `bench/README.md`
- [ ] 4.2 Render `--headless --render-png` with the change and with `ELECTRUST_GPU_BUFFER_SHIFT=0` and verify all six PNGs are byte-identical; open a second window in the demo and verify `footprint` grows by less than the budget
- [ ] 4.3 Tick the `Cut GPU memory` item in `TASKS.md`, add a follow-up item for culling off-screen nodes in the painter, and verify `pnpm check && pnpm smoke` pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR, so the `openspec archived` check passes.
