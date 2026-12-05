# Proposal

## Why

Every node is placed by its parent's flex flow, so overlays, badges, floating buttons
and anything else pinned to a corner cannot be built. Paint and hit-test order is always
tree order, so a node cannot be brought to the front without reordering children. And
the hit-tester only descends into a child when the parent's rect contains the pointer,
so content drawn outside its parent (an overflowing child today, an absolutely
positioned badge or dropdown tomorrow) is visible but cannot be clicked.

## What Changes

- New style properties: `position` (`"relative"`, the default, or `"absolute"`), the
  offsets `top`, `right`, `bottom`, `left`, the `inset` shorthand, and `zIndex`.
- An absolutely positioned node leaves its parent's flex flow and is placed against its
  parent's padding box using the offsets. A relatively positioned node with offsets is
  shifted from its flow position without moving its siblings.
- `zIndex` reorders a node among its siblings only (React Native semantics). Higher
  values paint later and are hit-tested first; equal values keep tree order. A node
  never escapes above its parent's siblings.
- Hit-testing finds content outside its parent's rect, unless an ancestor clips it with
  `overflow: "hidden"` or `"scroll"`. So whatever is painted at a point is what gets hit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-protocol`: adds the positioning and `zIndex` style properties.
- `layout`: adds absolute and relative positioning.
- `rendering`: paint order takes `zIndex` into account (MODIFIED "Paint order").
- `hit-testing`: the hit path follows paint order and reaches content outside its
  parent's rect unless it is clipped (MODIFIED "Hit path").

## Impact

- `crates/core-protocol/src/style.rs` and `packages/react-renderer/src/protocol.ts`.
- `crates/ui-engine`: `layout.rs` (Taffy `position` and `inset`), `paint.rs` (child
  order), `hit_test.rs` (rewritten search), and a shared "children in paint order" helper.
- Coordination: `add-scroll-containers` has landed, so scroll containers clip hit-testing
  too, and wheel input (`SceneTree::scroll_by`, which walks the hit path) picks up the new
  search. Its "Scrolled content" requirement stays true: a scroll container is a clip.
