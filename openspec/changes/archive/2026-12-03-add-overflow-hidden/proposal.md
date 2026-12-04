# Proposal

## Why

Content in Electrust can never be clipped: a child larger than its parent, or a square
image-like box inside a rounded card, always paints past the parent's edges and rounded
corners. Clipping is a basic building block for cards, avatars, progress bars and, next,
scroll containers (the following TASKS.md item, which needs a clip to scroll inside).
This change adds CSS `overflow: hidden`, painted with Vello clip layers that follow
`borderRadius`. It is the TASKS.md item "`overflow: hidden` / clipping with Vello layers
and radii".

## What Changes

- New style property `overflow` with the values `"visible"` (default) and `"hidden"`,
  in `core-protocol` and mirrored in `protocol.ts`. One value for both axes; no
  `overflowX`/`overflowY`. `"scroll"` is not accepted yet (next item).
- Painting: a node with `overflow: "hidden"` clips its children, and a paragraph root
  its glyphs, to its padding box (inside the border). With `borderRadius`, the clip has
  rounded corners with the inner radius (`borderRadius - borderWidth`, at least 0), as in
  CSS. The node's own background and border are not clipped by it. Clips nest.
- Layout: `overflow: "hidden"` makes the node's automatic minimum size 0 when it is a flex
  item, as in CSS, so a shrinking item can become smaller than its content.
- Combined with opacity: a node that both clips and is translucent fades as one group,
  as today; its group no longer needs to cover the whole viewport.
- Hit-testing does not change. It already stops at the first ancestor whose rect does not
  contain the point, so content outside a node's rect is never hit; it stays rectangular
  and ignores `borderRadius`, as the hit-testing spec says.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ui-protocol`: the paint style properties gain `overflow` with values `visible` and `hidden`.
- `layout`: style translation maps `overflow: "hidden"` to a zero automatic minimum size for flex items.
- `rendering`: new requirement for clipping children and text to the rounded padding box.

## Impact

- `crates/core-protocol/src/style.rs` (+ wire-format tests) and
  `packages/react-renderer/src/protocol.ts` (protocol parity invariant).
- `crates/ui-engine/src/layout.rs` (`to_taffy`) and `crates/ui-engine/src/paint.rs`
  (clip layers in the enter/leave traversal added by the opacity change).
- Tests in `core-protocol` and `ui-engine`; `README.md` style list and `ARCHITECTURE.md`
  status table.
- No change to `js-runtime`, hit-testing, the React host config or `app-shell`.
