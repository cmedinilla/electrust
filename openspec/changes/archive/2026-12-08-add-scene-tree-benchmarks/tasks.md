# Tasks

## 1. Setup

- [x] 1.1 Add `criterion = { version = "0.8", default-features = false, features = [...] }` to `[workspace.dependencies]` in the root `Cargo.toml`. Keep only the features needed to run `cargo bench` with console output, checked against `~/.cargo/registry/src/*/criterion-0.8.*/Cargo.toml`. Verify that `cargo tree -p ui-engine -e dev` lists it and that `Cargo.lock` was updated by cargo
- [x] 1.2 Add `criterion.workspace = true` under `[dev-dependencies]` and a `[[bench]] name = "scene_tree", harness = false` target in `crates/ui-engine/Cargo.toml`. Create `crates/ui-engine/benches/scene_tree.rs` with an empty `criterion_group!`/`criterion_main!`. Verify that `cargo bench -p ui-engine --no-run` succeeds

## 2. Fixtures

- [x] 2.1 In `benches/scene_tree.rs`, write `boxes(n)` and `list(n)` builders that return a typed `Vec<UiCommand>` creating exactly `n` nodes (ids from 1, `rawText` counted) and attaching them under `ROOT_NODE_ID`, as described in design.md: fixed row widths, a row width that wraps the `list` labels, and distinct ASCII `"Row {i}"` labels with `fontFamily: "Inter"`. Add a doc comment on each shape. Verify with an assertion in the setup helper: after `apply_batch` the errors are empty and `tree.len() == n + 1` (root included)
- [x] 2.2 Write a `new_tree()` helper that returns `SceneTree::new()` with `../testdata/fonts/InterSubset-Regular.ttf` (`include_bytes!`) registered as `Inter`. Verify that a laid-out `list(1000)` tree gives a non-zero, identical height for two labels of the same length, so text really is shaped with Inter

## 3. Benchmarks

- [x] 3.1 Add the `apply_batch/{boxes,list}/{1000,10000}` group with `iter_batched` (setup: fresh tree + cloned batch, timed: `apply_batch` only). Verify that `cargo bench -p ui-engine -- --test apply_batch` runs every case once and passes
- [x] 3.2 Add the `layout_cold` group (setup: fresh tree + batch applied, timed: the first `compute_layout(800×600)`), with a reduced `sample_size` and `BatchSize::PerIteration` for 10k. Verify with `cargo bench -p ui-engine -- --test layout_cold`
- [x] 3.3 Add the `layout_resize` group (one laid-out tree, viewport width moving 1 px per iteration across 200 widths). Add a debug assertion in setup that `compute_layout` returns `Ok(true)` for an alternating call, so the early return never makes the benchmark a no-op. Verify with `cargo bench -p ui-engine -- --test layout_resize`
- [x] 3.4 Add the `layout_update` group (one middle row's width toggled through `updateProps`, then `compute_layout` at a fixed viewport, both timed). Verify with `cargo bench -p ui-engine -- --test layout_update`
- [x] 3.5 Add the `resize_frame` group (resize as in 3.3, then `paint` into a reused `vello::Scene` reset each iteration, at scale 2). Verify with `cargo bench -p ui-engine -- --test resize_frame`
- [x] 3.6 Run the full `cargo bench -p ui-engine` once and confirm that it finishes within a few minutes. If the per-tree system font scan in setup makes it much slower, stop and raise the fallback from design.md (a public constructor without system fonts) as a separate OpenSpec change rather than adding it here

## 4. Tooling and documentation

- [x] 4.1 Add a `"bench": "cargo bench -p ui-engine"` script to the root `package.json`. Verify that `pnpm bench -- --test` runs every benchmark once
- [x] 4.2 Add a "Scene tree benchmarks" section to `bench/README.md`: what each group measures, the two shapes, how to compare against a saved baseline (`--save-baseline` / `--baseline`), and the first results (machine, date, median per case) from 3.6. List `pnpm bench` in the commands block of `AGENTS.md` and `README.md`. Verify that the documented commands run as written
- [x] 4.3 Tick "Benchmarks (`criterion`): `apply_batch` + layout of 10k nodes" in `TASKS.md`

## 5. Verification

- [x] 5.1 Run `pnpm check && pnpm smoke` and verify that both pass, including `cargo clippy --workspace --all-targets -- -D warnings` on the bench target and `openspec validate --all --strict`

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR before merging (the `openspec archived` CI check requires it).
