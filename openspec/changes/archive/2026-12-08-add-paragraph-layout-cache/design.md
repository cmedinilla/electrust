# Design

## Context

`TextEngine` (`crates/ui-engine/src/text.rs`) keeps one `Paragraph` per paragraph root in
`HashMap<NodeId, Paragraph>`. `SceneTree::rebuild_dirty_paragraphs` calls
`TextEngine::build` for every dirty root. `build` always runs parley's ranged builder
(shaping) and then `calculate_content_widths`. `measure` calls `break_all_lines` on every
call. `finalize` calls `break_all_lines` again for each paragraph after layout. Each
`SceneTree` (one per window) owns its own `TextEngine`.

A `parley::Layout<u32>` uses brush *indices* (0 = root, `i + 1` = span `i`), not node
ids. Colors are resolved at paint time through `Paragraph::span_nodes`. That is what lets
two paragraphs with different colors share one shaped layout.

## Goals / Non-Goals

**Goals:**
- One shaping pass per distinct (text, shaping styles) per window while the entry is cached.
- Zero line-breaking passes for repeated measurements at the same width.
- Fixed upper bound on memory held by cached layouts.

**Non-Goals:**
- Sharing a cache between windows. That needs a shared font context, which
  `add-bundled-fonts` introduces. Revisit then.
- Caching across `ellipsis`, truncation or other features that do not exist yet.

## Decisions

### Two levels: a shaping cache and a per-paragraph break memo

The TASKS item asks for a key of (text, style, max width). Shaping does not depend on
width, and line breaking is cheap compared to shaping but still not free. So the key is
split:

1. **`ShapeKey` → shaped `Layout`** in the engine-wide LRU. The key is the paragraph
   text, the root `SpanStyle`, and the list of `(Range<usize>, SpanStyle)` spans, all
   owned and `Hash + Eq`. `SpanStyle` holds `f32`s, so it hashes `f32::to_bits` through
   a manual `Hash` impl. `-0.0` and `0.0` give different keys, which only costs a
   redundant shaping pass.
2. **Width → size memo** inside each `Paragraph`: a small vector (capacity 4) of
   `(width_bits, Size<f32>)`, plus `broken_at: Option<u32>` (the bits of the width the
   layout is currently broken at). `measure` returns the memo hit directly. `finalize`
   skips `break_all_lines` when `broken_at` equals the target width, but still applies
   alignment. Alignment in parley is a separate pass and does not re-break lines.

Alternative considered: one map keyed by (text, style, width) holding broken layouts.
Each width would hold a full layout clone, which multiplies memory, and resizes would
fill the cache with widths that never come back.

### Cache hits clone the shaped layout

Each paragraph needs its own `Layout` because line breaking mutates it. On a hit,
`build` clones the cached, not-yet-broken layout and the cached content widths. Cloning
copies glyph and cluster vectors. That is linear and allocation-heavy, but far cheaper
than shaping, which runs itemization, font selection and HarfRust shaping.

Alternative considered: `Rc<Layout>` shared between paragraphs, with line state kept
outside. parley stores lines inside `Layout`, so this would need a parley fork.

### LRU size and eviction

Capacity: 1024 entries per window, a constant in `text.rs`. Entries are stored in a
`HashMap<ShapeKey, (Layout, (f32, f32), u64)>` with a monotonically increasing "last
used" stamp. When an insert overflows the capacity, the entry with the smallest stamp is
evicted. That is an O(n) scan, but it only runs on overflow, and 1024 is small. This
avoids a new dependency (`lru`). Live paragraphs own their clone, so eviction never
invalidates anything on screen.

### Invalidation

The cache is cleared:
- when the font collection changes (hook left for `add-bundled-fonts`: a
  `TextEngine::clear_shape_cache()` method that it calls);
- never on content or style changes, because those produce a different key.

The width memo is dropped whenever the paragraph is rebuilt, which already happens on
every content or shaping style change (`dirty_paragraphs`).

### Observability for tests

`TextEngine` gets a `line_breaks: u64` counter incremented inside the single helper that
calls `break_all_lines`. `SceneTree::text_line_breaks()` exposes it next to
`text_builds()`. `text_builds()` keeps counting only real shaping passes. Cache hits do
not increment it.

## Risks / Trade-offs

- [A hash collision or a missing field in `ShapeKey` reuses wrong shaping] → derive
  `Eq` from the same fields the builder reads, building the parley properties and the
  key from one `SpanStyle` source of truth. Add a test that changes each shaping property
  in turn and asserts a re-shape.
- [Hashing long texts on every rebuild] → hashing is linear in text length, which is
  still far below shaping cost. Measure with the planned `criterion` benches when they
  land.
- [Memory: 1024 cached layouts of large paragraphs] → acceptable for UI labels. If
  long documents become common, switch to a byte-size budget. That changes no spec,
  since eviction is invisible.
- [Float width keys miss near-equal widths (199.99 vs 200.0)] → a miss only costs one
  break pass, the current behavior. No rounding, so results stay exact.
