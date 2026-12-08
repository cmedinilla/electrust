# Proposal

## Why

Shaping is the most expensive step of text layout. Today every paragraph root owns its
own shaping result, keyed by node id. Two paragraphs with the same text and style (list
rows, table cells, repeated button labels) are shaped twice. A paragraph that React
removes and creates again (a remount, a `key` change, a row that scrolls out of a
future virtualized list and back) is shaped again from scratch. Measurement is also
repeated: Taffy calls the measure function several times per layout pass with the same
available width, and each call re-breaks every line. This is the open Phase 3 item
"Paragraph layout cache keyed by (text, style, max width)".

## What Changes

- **Shared shaping cache.** Shaped paragraphs are cached by their content and their
  resolved shaping styles: text, font size, family list, weight, style, line height and
  letter spacing, together with the byte range of each span. Two paragraphs with the
  same key are shaped once. A paragraph that is destroyed and created again with the same
  key reuses the cached shaping. Paint-only properties (`color`, `opacity`) are not part
  of the key, so two labels that differ only in color still share one shaping pass.
- **Line-break memo per paragraph.** Each paragraph remembers the sizes it measured at
  recent available widths. Measuring again at a width it has already seen returns the
  stored size without re-breaking lines. The final line break at the laid-out width is
  skipped when the lines are already broken at that width.
- **Bounded memory.** The shaping cache holds a fixed number of entries and evicts the
  least recently used one. Evicting an entry never changes what is laid out or painted.
  It only means the next paragraph with that key is shaped again.
- The engine counts line-breaking passes next to the existing shaping counter
  (`text_builds`), so tests can assert that work was skipped.

Out of scope: caching across windows or across runs, caching painted glyph encodings
(that is the "Damage tracking" item in Phase 2), and changes to how fonts are
resolved. The cache must still be cleared when fonts change, but loading fonts belongs
to `add-bundled-fonts`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text`: adds requirements for shaping shared between paragraphs with the same content
  and shaping style, for reusing line breaks at widths already measured, and for a
  bounded cache whose eviction is invisible. "Shaping is reused across widths" keeps its
  meaning.

## Impact

- `crates/ui-engine/src/text.rs`: a `ShapeKey` (text + per-span shaping styles), an LRU
  of shaped `parley::Layout<u32>` values, a per-paragraph width → size memo, and a
  record of the width each layout is currently broken at.
- `crates/ui-engine/src/scene_tree.rs`: a `text_line_breaks()` counter next to
  `text_builds()`. No change to dirty tracking.
- `crates/ui-engine/src/text_tests.rs`: new tests for sharing, remounting, repeated
  measurement and eviction.
- No protocol, renderer or JS change. No new dependencies: a small LRU is written in
  place instead of adding a crate.
