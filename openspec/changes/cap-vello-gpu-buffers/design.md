# Design

## Context

See proposal.md (Why) for the measurements. The relevant facts about Vello 0.12:

- `vello_encoding::BufferSizes::new` sizes seven "bump" buffers with constants: `lines`,
  `segments`, `tiles` and `seg_counts` at 2^21 elements, `ptcl` at 2^23, `blend_spill`
  at 2^20 and `bin_data` at 2^18. With 24, 24, 8, 8, 4, 4 and 4 bytes per element that is
  165 MiB. `Render::render_encoding_coarse` calls it on every frame, and the renderer's
  `ResourcePool` keeps the buffers between frames, so they stay resident for the
  lifetime of the `Renderer`.
- The window path (`render_to_texture`) does not read back the bump allocators. When a
  buffer overflows, the GPU stages skip the work that did not fit and the frame shows
  missing content. Nothing reports it to the CPU.
- Vello's flatten stage does not cull to the viewport (`TODO: aggressively cull to
  viewport` in `flatten.wgsl`), and `ui-engine`'s painter appends every node, including
  rows of a scroll container that are off-screen. So the off-screen rows of a long list
  use `lines` and `segments` space too.
- The `bump_estimate` feature keeps a running `BumpEstimator` in each `Scene`, merged by
  `Scene::append`, and `Scene::bump_estimate()` tallies it cheaply. It only estimates
  `lines` and `segments`, not `ptcl`, `tiles` or binning, and it overestimates when
  content is clipped, because clips are not taken into account.
- One `Renderer` exists per GPU device in `gpu.rs` (windows on the same device share
  it), and one in `offscreen.rs`.

## Goals / Non-Goals

**Goals:**

- Size the bump buffers from one scene capacity that Electrust controls, at a default
  that keeps the rasterization budget within the spec's 24 MiB.
- Make a possible overflow visible in the logs.
- Pick the capacity from measurements, and keep a test that renders the stress scenes
  and catches regressions when Vello or the painter changes.

**Non-Goals:**

- Culling off-screen nodes in `ui-engine`'s painter. It would let long lists fit with
  less memory, but it changes the paint path and its incremental-encoding guarantees,
  so it gets its own change (added to `TASKS.md`).
- Robust dynamic memory (reading back the bump allocators and re-rendering with bigger
  buffers). Vello is building this upstream. Copying it into the fork would make the
  fork much bigger.
- Reducing the swapchain or intermediate texture memory (a few MiB).

## Decisions

### Vendor `vello_encoding` with a runtime buffer scale

Copy `vello_encoding` 0.12.0 into `vendor/vello_encoding`, keep its license files, and
apply it with `[patch.crates-io]`. The only code change: the seven constants are
multiplied by a process-wide scale read from an atomic, set through a new public
function (for example `vello_encoding::set_bump_buffer_shift(u32)`, where each buffer
gets `default >> shift` elements, with a floor). The default shift stays 0, so the fork
behaves exactly like upstream until Electrust sets it.

- *Why a runtime value instead of edited constants:* the stress test can render the
  same scene at the stock size and at the reduced size in one process and compare
  pixels, which is what the "same pixels as with an unbounded budget" scenario needs.
  It also lets `ELECTRUST_GPU_BUFFER_SHIFT` override the shift for diagnosis without a
  rebuild.
- *Alternatives:* a git fork of the whole `vello` repo (heavier to keep up to date, and
  the patch is in `vello_encoding` only); constants edited in place (simpler, but not
  testable against the stock size); waiting for upstream (keeps 165 MiB for an unknown
  time).
- The vendored crate sits inside the workspace directory, so cargo would treat it as a
  workspace member and run `fmt` and `clippy -D warnings` on it. The root manifest adds
  `exclude = ["vendor"]`.
- A short `vendor/README.md` records the upstream version, the diff, and the rule that
  the copy is replaced on every `vello` bump.

### Capacity lives in `app-shell`

`gpu.rs` defines `GPU_BUFFER_SHIFT` (default 3, the measured 8x reduction: about 20.6 MiB)
and the matching capacity in lines and segments, and sets the shift once before it
creates the first `Renderer`. `offscreen.rs` uses the same function, so `--render-png`
output reflects the shipped budget. The stress test chooses the final value: the largest
shift whose stress scenes stay pixel-identical to shift 0, then one step back for
headroom if the margin is under 2x. If even shift 3 does not fit the benchmark scenes
named in the spec, implementation stops and the spec's 24 MiB limit is revisited with
the user before going on.

### Warning from `bump_estimate`

Enable `vello`'s `bump_estimate` feature in the workspace manifest. Before each render,
`gpu.rs` tallies `scene.bump_estimate(None)` (the scene is already in physical pixels)
and compares `lines` and `segments` with the capacity. A per-window flag keeps the
warning to one per crossing, as the spec requires. The message names the estimate, the
capacity and `ELECTRUST_GPU_BUFFER_SHIFT`.

- *Why only lines and segments:* those are what the estimator counts (plus the glyph
  term below). `ptcl` and `tiles`
  scale with covered screen area, which a window bounds. The stress test covers them.
- *Why accept the overestimate:* a false warning costs a log line. A missed overflow
  costs missing pixels with no trace. Clipped content overestimating is the safe
  direction.
- *Alternative:* reading back the bump allocators after each frame. It is exact but
  needs a GPU→CPU sync per frame or a fork of Vello's render path.

### Glyph term added to the estimate

Vello's estimator ignores text: `DrawGlyphs::draw` only records glyph runs, whose
outlines are resolved later, and `estimate.rs` has no glyph code. So `Work::estimate`
adds a term for glyphs. It reads the glyph runs from `scene.encoding().resources` (each
run has its glyph count, font size and transform) and charges every glyph a budget
that depends on its size in physical pixels: the font size times the run transform's
scale times the window scale, which the caller passes in, because `Scene::append` keeps
the HiDPI scale in the transform stream rather than in the runs.

- *Calibration:* flattening Inter's printable ASCII glyphs with kurbo at Vello's
  0.25 px tolerance gives about 20 lines per glyph up to 16 px, 30 at 64 px and 45 at
  256 px (the most complex glyph: 66 to 188). The budget is about twice the average
  (lines: `40 + 3 * sqrt(max(px - 16, 0))`), so mixed scripts and complex glyphs fit,
  and segments add the tile crossings of larger glyphs (`px / 4`). A CPU-only unit
  test, which runs in CI, re-measures Inter at several sizes and fails if the budget
  drops below 1.5x the measured average. The GPU stress test checks the term on a
  text-heavy scene.
- *Why not Vello's own estimator on the outlines:* it charges about 69 lines per glyph
  at any size (max 285), 3x the flattened count. With that, a page of 4,000 glyphs
  would warn while it fits, and outlining every glyph per frame would cost CPU time.
- *Known gap:* scripts with much more complex glyphs than Latin (CJK, for example) can
  exceed twice the Latin average. The stress test includes a CJK line when a CJK
  font is installed.

### Stress test

An `#[ignore]`d test in `app-shell` (CI runners have no GPU) that builds the
`ui-engine` benchmark scenes (`boxes` 10k, `list` 1k scrolled to the middle, `list` 10k
scrolled to the middle), renders each offscreen at scale factor 2 with shift 0 and with
the chosen shift, and asserts identical pixels. It also prints each scene's estimate
against the capacity, which is the headroom figure recorded in `bench/README.md`. The
scene builders move from `benches/scene_tree.rs` into a small module that both the
benchmarks and the test can use, so the scenes stay the same. Run it with
`cargo test -p app-shell -- --ignored stress`.

## Risks / Trade-offs

- [A real app exceeds the capacity and loses content] → the warning names the env
  override; culling off-screen nodes (follow-up) removes the most likely cause, long
  scrolled lists.
- [The `ptcl` or `tiles` buffer overflows without a warning, because the estimator does
  not count them] → both are bounded by the window's area, and the stress test renders
  full-window scenes at scale factor 2; a 4K window is the case to check during the
  stress run.
- [The vendored crate drifts from upstream on a `vello` bump] → `vendor/README.md` and
  the `Pinned versions` note in `AGENTS.md` say to replace it with each bump. The diff is
  a few lines in `config.rs`.
- [The 10k `list` does not fit even at shift 0, because every off-screen glyph uses line
  space] → it is then recorded as a known limit in `bench/README.md` and left to the
  culling follow-up. The spec only requires the 10k `boxes` and the 1k `list`.
- [`bump_estimate` adds CPU work to encoding] → measure `pnpm bench` before and after;
  it counts path elements that are already being encoded.

## Migration Plan

No data or API migration. Rollback is removing the `[patch.crates-io]` entry, the
feature and the call in `gpu.rs`.
