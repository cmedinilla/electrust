# Design

## Context

`ui-engine` has no benchmark target and no benchmark dependency. Everything a benchmark
needs is public: `SceneTree::new`, `apply_batch(&[UiCommand])`,
`compute_layout(Viewport)`, `paint(&mut Scene, scale)` and `register_font`. A bench
target is compiled as a separate crate, so it cannot use the `pub(crate)` constructor the
unit tests use (`with_font_source(FontSource::Empty)`).

`SceneTree::new()` uses `FontSource::System`. The font collection is created lazily by
`TextEngine::ensure_fonts`, with `shared: false`, the first time text is shaped or a font
is registered. Each new tree therefore scans the system fonts once. The scan costs tens
to hundreds of milliseconds and is unrelated to what we want to measure.

`compute_layout` returns early when neither the tree nor the viewport changed. A
benchmark has to change one of them on every iteration, or it measures a no-op.

## Goals / Non-Goals

**Goals:**
- Stable, comparable numbers for the four workloads in the proposal at 1k and 10k nodes,
  on any machine, with no changes to `ui-engine`'s public API.
- Each benchmark times exactly one workload: setup such as the font scan, building the
  batch or the first layout stays outside the timed closure.

**Non-Goals:**
- Fail CI when a benchmark gets slower.
- Measure batch decoding from JSON, the V8 crossing or GPU submission.

## Decisions

**Criterion 0.8 as a workspace dev-dependency, `harness = false`.** This is the de facto
standard for stable Rust, which has no `#[bench]`. It comes with warm-up, outlier
detection and comparison against a saved baseline (`--save-baseline` / `--baseline`).
We add it to `[workspace.dependencies]` like every other dependency. We turn off default
features we don't need, such as plotting and the HTML report, if the 0.8 feature list
allows it, so the bench target builds faster under `clippy --all-targets`. Alternatives:
`divan` is lighter but adds a new tool to the project when the roadmap names Criterion.
`iai-callgrind` gives deterministic instruction counts but needs Valgrind, which does not
run on macOS, the main development machine.

**Build batches as typed `UiCommand`s, not JSON.** The bench measures `apply_batch`,
not serde. Building the commands directly in Rust (`UiCommand::CreateNode { .. }`,
`Props`/`Style` with `..Default::default()`) keeps decoding out of the numbers. It also
means a protocol change shows up as a compile error, not as a silently broken string.
Batch construction runs once per benchmark, or in the untimed setup, and the timed
closure only borrows the batch.

**Deterministic text with a registered font on a system-font tree.** Benchmarks use
`SceneTree::new()` and register `testdata/fonts/InterSubset-Regular.ttf` (Latin
U+0020–007E) as `Inter`. Every text node sets `fontFamily: "Inter"`, and every label
is ASCII. Registered families win over system ones and no character needs a fallback, so
shaping and metrics are the same on every machine. The system scan still happens, but in
`register_font` during setup, never in the timed closure. Alternative: expose a public
`SceneTree::without_system_fonts()`. That changes the library API and the `text` spec
just for tooling. It stays a fallback in case the per-tree scan makes cold benchmarks
unworkably slow (see Risks).

**Two generated shapes, sized by node count.** Node ids start at 1 (0 is the root),
and every count includes `rawText` nodes, so "10k nodes" means 10,000 entries in
`SceneTree`, the same number `len()` reports.
- `boxes`: a column of rows, each row a horizontal flex box of fixed-size cells with
  padding and gap. No text, so it isolates Taffy and the tree. It never touches fonts.
- `list`: a column of rows, each row = row box + icon box + `text` + `rawText` +
  trailing box (5 nodes). Labels are `"Row {i}"` with distinct numbers, so the shaping
  cache does not reduce the cold cost to a single shape. Rows wrap their label in a fixed
  width, so resize re-breaks lines.

Both shapes get a fixed `width` per row, not just `flex: 1`, so the layout depends on the
viewport width and resize does real work.

**Workload mechanics.**
- `apply_batch/{shape}/{n}`: `iter_batched` with setup = a fresh `SceneTree` (fonts
  registered for `list`) and a clone of the prebuilt batch. Timed: `apply_batch`.
- `layout_cold/{shape}/{n}`: setup = fresh tree + `apply_batch`. Timed: the first
  `compute_layout(800×600)`.
- `layout_resize/{shape}/{n}`: one tree laid out once outside the loop. Each iteration
  moves the viewport width 1 px across 200 widths (800 to 999 px, height fixed), like a
  window being dragged. The early return never triggers, and there are more widths than
  the per-paragraph line-break memo holds, so lines are re-broken every time. Alternating
  between two widths would hit that memo and measure a cache lookup instead. Timed:
  `compute_layout`.
- `layout_update/{shape}/{n}`: same tree. Each iteration sends an `updateProps` that
  toggles one middle row's width, then `compute_layout` at the same viewport. Both steps
  are timed, because that pair is what a small React commit costs.
- `resize_frame/{shape}/{n}`: resize as above plus `paint` into a reused
  `vello::Scene` (reset each iteration) at scale 2. Paint re-encodes only nodes whose size
  changed, which is the real per-frame cost on HiDPI.

Every timed result passes through `std::hint::black_box`. `apply_batch` errors are
checked to be empty once during setup, so a fixture bug fails loudly and does not
benchmark error paths.

**Running and recording.** `pnpm bench` runs `cargo bench -p ui-engine`. A quick check
that every benchmark still runs is `cargo bench -p ui-engine -- --test`. It runs each
benchmark once and is documented, but not added to `pnpm check`, because of the
font-scan setup cost. The first results (machine, date, median per benchmark) go in a
new section of `bench/README.md`.

## Risks / Trade-offs

- [Each fresh `list` tree scans the system fonts during setup, so cold benchmarks run
  slowly even though the scan is not timed] → Lower `sample_size` for the 10k cold
  groups and use `BatchSize::PerIteration`. If a full run still takes more than a few
  minutes, switch to the fallback constructor in Decisions through an OpenSpec change
  to the `text` spec.
- [Timings on shared CI runners are noisy] → No timing gates. CI only compiles the target
  (`clippy --all-targets`). Comparisons use Criterion baselines on one machine.
- [Fixtures drift from real apps] → The shapes are documented in the bench file. The
  `list` shape mirrors the demo's rows. A new shape is a cheap follow-up when a real
  workload, such as the Pomatez migration, shows a different profile.
- [Criterion adds build time to `clippy --all-targets`] → Default features are turned
  off where possible. It is a dev-dependency, so release binaries are unaffected.

## Open Questions

- Whether `cargo test --workspace` also builds the bench target on every OS. It does not
  change the plan, only how much extra CI build time the target adds.
