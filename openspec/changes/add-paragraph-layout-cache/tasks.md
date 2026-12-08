# Tasks

## 1. Line-break memo

- [ ] 1.1 Route every `break_all_lines` call in `crates/ui-engine/src/text.rs` through one helper that increments a `line_breaks` counter and records `broken_at`; expose `SceneTree::text_line_breaks()`; verify existing `text_tests` still pass with `cargo test -p ui-engine text`
- [ ] 1.2 Add the per-paragraph width → size memo (capacity 4, cleared on rebuild) to `measure`, and skip re-breaking in `finalize` when `broken_at` matches (alignment still applied); add tests for "Repeated measurement in one layout pass" and "Layout with nothing changed in the paragraph" using `text_line_breaks()`, and keep `center_alignment_centers_a_short_line` and `resize_rebreaks_without_reshaping` passing; verify with `cargo test -p ui-engine text`

## 2. Shared shaping cache

- [ ] 2.1 Add `ShapeKey` (text, root `SpanStyle`, span ranges + styles) with a manual `Hash`/`Eq` over `f32::to_bits`, built from the same `SpanStyle` values that `properties()` reads; unit-test that changing each shaping field (size, family, weight, italic, line height, letter spacing, span range) gives a different key and that color does not take part; verify with `cargo test -p ui-engine text`
- [ ] 2.2 Add the 1024-entry LRU to `TextEngine` and make `build` clone the cached unbroken layout and content widths on a hit, counting `builds` only on a miss; add `TextEngine::clear_shape_cache()`; add tests for "Repeated list rows", "Same label in two colors" (paint still uses each node's color), "Different span boundaries" and "Key change remount"; verify with `cargo test -p ui-engine text`
- [ ] 2.3 Make the capacity overridable in tests (`#[cfg(test)]` constructor) and add tests for "More distinct paragraphs than the cache holds" (entry count never exceeds the limit) and "Evicted entry is shaped again" (same size and line count as a fresh paragraph); verify with `cargo test -p ui-engine text`

## 3. Docs and verification

- [ ] 3.1 Update the module doc comment in `text.rs` and a new "Text cache" entry under "Decisions (condensed ADRs)" in `ARCHITECTURE.md` to describe the two cache levels, and tick "Paragraph layout cache keyed by (text, style, max width)" in `TASKS.md`; verify with `git diff`
- [ ] 3.2 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR before merging.
