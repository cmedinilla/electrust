# Proposal

## Why

Phase 2 ends when "a 1,000-node screen resizes at 60 fps without artifacts", but nothing
measures how long the engine's CPU work takes. Today the only signals are the work
counters in tests (`text_builds`, `text_line_breaks`, `paint_encodes`), which show that
work was skipped but not what it costs. Damage tracking and the paragraph cache have
landed, and a spatial index is coming. Each of these needs numbers to show that it helps
and that nothing later makes it slower. This is the open Phase 2 item "Benchmarks
(`criterion`): `apply_batch` + layout of 10k nodes".

## What Changes

- **Criterion benchmarks for `ui-engine`.** A `benches/` target measures the
  engine's public API on generated trees of 1,000 and 10,000 nodes:
  - `apply_batch`: one batch that creates and attaches the whole tree, applied to a
    fresh `SceneTree`.
  - Cold layout: the first `compute_layout` of a freshly built tree, including the first
    shaping of its paragraphs.
  - Resize: `compute_layout` at a new viewport size on a tree that is already laid out,
    with no text change (lines are re-broken, nothing is re-shaped).
  - Incremental update: one `updateProps` (a width change on a single node) followed by
    `compute_layout`.
  - Paint: a full `paint` of the laid-out tree after a resize, together with the resize
    workload. This is the CPU side of a resize frame and backs the 60 fps exit criterion.
- **Two tree shapes.** One has only boxes and measures Taffy and the tree without text.
  The other is a list whose rows hold boxes and a text label, so text and flex work are
  measured together, as in a real app.
- **Deterministic text.** Benchmarks register the existing Inter fixture
  (`testdata/fonts/InterSubset-Regular.ttf`) and name it in `fontFamily`. Shaping then
  does not depend on the fonts installed on the machine.
- **A way to run them.** `cargo bench -p ui-engine` (also `pnpm bench`). The README
  explains how to run them and the first results are recorded in `bench/README.md` next to
  the Electron comparison.

Out of scope: regression gating in CI (shared runners are too noisy for timing checks),
benchmarks of `js-runtime` (V8 and JSON decoding of batches) and of GPU work in
`app-shell`, and any optimization of the engine itself. Hit-testing benchmarks belong to
the future spatial index item.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. Benchmarks are developer tooling and change no runtime behavior, so this change
sets `skip_specs: true`.

## Impact

- `crates/ui-engine/benches/scene_tree.rs` (new): fixtures and Criterion groups.
- `crates/ui-engine/Cargo.toml`: `criterion` dev-dependency and a `[[bench]]` target with
  `harness = false`.
- Root `Cargo.toml`: `criterion` in `[workspace.dependencies]`. `Cargo.lock` is updated by
  cargo, never by hand.
- Root `package.json`: a `bench` script.
- `bench/README.md`, `README.md`: how to run the benchmarks and first results.
- `TASKS.md`: tick the item.
- No change to the protocol, the renderer, `ui-engine`'s public API or runtime behavior.
  `cargo clippy --all-targets` in `pnpm check` and CI also compiles the bench target.
