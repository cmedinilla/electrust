# Design

## Context

- `to_taffy` always sets `display: Display::Flex`. Taffy already supports
  `Display::None`: the node and its subtree get a zero-size layout at (0, 0) and are
  skipped by their parent's algorithm.
- `collect_rects` gives every node reachable from the root a rect, and `paint` and
  `hit_path` treat "has a rect" as "is visible". A zero-size rect at (0, 0) would still
  be in the tree, so hidden nodes must get **no** rect at all.
- Paragraph text comes from `paragraph_source` / `collect_inline`, which walks every
  nested `text`. A paragraph is rebuilt only when runs change or
  `Style::text_shaping_differs` reports a shaping change on a span.
- `hideInstance` in `host-config.ts` spreads `opacity: 0` into the style, and
  `test/suspense.test.tsx` asserts that.

## Goals / Non-Goals

**Goals:**

- `display: "none"` behaves like CSS for layout, paint and hit-testing, and Suspense uses it.

**Non-Goals:**

- `display: "grid"` (change `add-css-grid`), `display: "contents"`, `visibility: hidden`.
- Accessibility-tree semantics for hidden nodes (Phase 5).

## Decisions

### `Display` as an enum with `Flex` as the default

`core_protocol::Display { Flex, None }`, serialized kebab-case, in `Style` as
`Option<Display>`. TS: `display?: "flex" | "none"`. An enum (not a `hidden: bool`)
matches CSS and lets `add-css-grid` add `Grid` without a wire break.

### No rect for hidden subtrees, decided in `collect_rects`

`to_taffy` maps `Display::None` to `taffy::Display::None`. `collect_rects` stops at a
node whose style has `display: "none"`: no rect for it, and its children are never
pushed. `paint` and `hit_path` already skip nodes without a rect, so neither needs a
special case. Testing the protocol style, not Taffy's zero size, keeps a genuinely
zero-size visible node distinct from a hidden one.

*Alternative:* keep the zero-size rect and check `display` in paint and hit-test.
Rejected: every future consumer of rects (scrolling, accessibility, damage tracking)
would need the same check.

### Hidden spans are skipped in `collect_inline`, and `display` triggers a rebuild

`collect_inline` returns early for a nested `text` with `display: "none"` (the
paragraph root itself is handled by layout: it gets no rect and is not painted).
`Style::text_shaping_differs` also reports a change in `display`, so toggling a span
rebuilds its paragraph.

### `hideInstance` adds `display: "none"`, keeping everything else

Same shape as today with `display` instead of `opacity`, so `unhideInstance` (which
resends the real props) needs no change. `hideTextInstance` keeps setting an empty
string: raw runs have no style.

## Risks / Trade-offs

- [Hiding now changes layout where opacity did not, so a Suspense boundary can make
  siblings jump] → That is the CSS and React DOM behavior the spec asks for; fallbacks
  are expected to reserve their own space.
- [Opacity-based hiding also kept the hidden subtree's paragraphs shaped; now they are
  still kept, just unlaid-out] → No cost change: paragraph data lives in the scene tree.
