# Design

## Context

- Taffy 0.16 is built with its default features, which include `grid`. Its `Style` has
  `grid_template_columns`/`rows: Vec<GridTemplateComponent<S>>`,
  `grid_auto_rows: Vec<TrackSizingFunction>` (`MinMax<Min…, Max…>`) and
  `grid_row`/`grid_column: Line<GridPlacement<S>>`, plus helpers in `taffy::prelude`
  (`length`, `percent`, `fr`, `auto`, `min_content`, `max_content`, `minmax`, `line`, `span`).
- `to_taffy` hard-codes `display: Display::Flex` and sets `gap` on both axes.
- Grid needs no change to rects, paint or hit-testing: `collect_rects` already reads
  whatever locations Taffy computes.
- The JSON-array wire format was chosen with the user over CSS strings.

## Goals / Non-Goals

**Goals:**

- Explicit and implicit grids with px, %, fr, content-based and minmax tracks, line and
  span placement, and per-axis gaps.

**Non-Goals:**

- `repeat()`, `auto-fill`/`auto-fit`, named lines and `gridTemplateAreas` (JS can build
  arrays; named areas can come later as a separate property).
- `gridAutoFlow` (`column`, `dense`), `gridAutoColumns`, `justifyItems`/`justifySelf`/
  `alignSelf` and `alignContent`/`justifyContent` for grid tracks: the existing
  `alignItems` and `justifyContent` still pass through to Taffy, which applies them to
  grids too.
- `fit-content()` tracks.

## Decisions

### Typed track enum in the protocol, translated in `layout.rs`

`core_protocol::GridTrack` is a `MinMax`-free enum: `Points(f32)`, `Percent(f32)`,
`Fr(f32)`, `Auto`, `MinContent`, `MaxContent`, and `MinMax { min: Box<GridTrack>, max:
Box<GridTrack> }`, decoded through an untagged repr (number, string, object). Validation
lives in the decoder: non-negative and finite `fr` values, no `fr` or nested `MinMax` as a
`min`. `layout.rs` maps it to Taffy, keeping Taffy types out of the protocol
(invariant 7).

*Alternative:* reuse `Dimension` for tracks. Rejected: it lacks `fr` and the
content keywords, and widening it would let `width: "1fr"` decode.

### Placement as `GridLine { start, end, span }`

A bare integer decodes to `{ start: Some(n) }`. Translation: with `span`, the side that
is set gets the line and the other side gets `span(n)`; with neither line set, both
sides are `auto` plus span. Line `0` and `span: 0` are decode errors, as CSS treats them
as invalid.

### `rowGap`/`columnGap` override `gap` per axis

The resolved gap is `Size { width: column_gap.or(gap), height: row_gap.or(gap) }`.
Defining it here, not only for grid, avoids a grid-only property that silently does
nothing in flex.

### `display: "grid"` on a `text` node is ignored

`text` nodes are layout leaves (paragraphs), so `to_taffy` keeps them on flex. Grid on a
`box` only.

## Risks / Trade-offs

- [`display` is also being added by `add-display-none`] → Both define it as an enum
  that rejects unknown values; the second change to land adds its variant and
  extends the decoding test. Specs use separate ADDED requirements, so archiving in
  either order keeps both.
- [Tracks are a nested JSON structure inside `style`, so `shallowEqualStyle` in
  `host-config.ts` sees a new array on every render and resends props] → Correct
  but chatty. Note it in the TS doc comment (hoist constant arrays). Deep-comparing
  styles is a separate optimization.
