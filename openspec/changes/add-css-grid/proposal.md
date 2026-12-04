# Proposal

## Why

Flexbox lays children out along one axis, so two-dimensional layouts (forms with aligned
labels, dashboards, card galleries) need nested rows and fixed widths that drift out of
alignment. Taffy already implements CSS Grid and is built with it enabled, but the
protocol has no way to ask for it.

## What Changes

- `display` accepts `"grid"`. If `add-display-none` has not landed yet, this change
  introduces `display` with `"flex"` and `"grid"`.
- Container properties: `gridTemplateColumns`, `gridTemplateRows` and `gridAutoRows` as
  JSON arrays of tracks, plus `rowGap` and `columnGap`. A track is a number (px), a
  percentage string, a `"<n>fr"` string, `"auto"`, `"min-content"`, `"max-content"`, or
  `{ min, max }` for `minmax()`. Repetition is done in JS (`Array(3).fill("1fr")`).
- Item properties: `gridColumn` and `gridRow`, each a line number (`2`) or
  `{ start?, end?, span? }`.
- `gap` keeps setting both axes; `rowGap` and `columnGap` override it per axis, in flex
  and in grid.
- Grid items without placement auto-flow row by row, creating implicit rows sized by
  `gridAutoRows` (default `auto`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-protocol`: adds the grid style properties and the `"grid"` display value.
- `layout`: nodes can use grid instead of flex (MODIFIED "React Native-style defaults"),
  and adds grid track sizing, item placement and per-axis gaps.

## Impact

- `crates/core-protocol/src/style.rs` and `packages/react-renderer/src/protocol.ts`
  (new `GridTrack`, `GridLine` types).
- `crates/ui-engine/src/layout.rs` (translation to Taffy grid types).
- No change to painting or hit-testing: grid only produces rects.
- Coordination: `add-display-none` adds `"none"` to the same `display` enum. Whichever
  lands second extends the enum. This is the only change in the set that modifies
  "React Native-style defaults".
