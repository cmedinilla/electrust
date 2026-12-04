# Proposal

## Why

There is no way to take a node out of the layout. React's Suspense hides a subtree by
calling `hideInstance`, and the renderer fakes it with `opacity: 0`: the hidden subtree
still takes up space, still pushes its siblings around, and is still hit-tested (the
"Rectangular hit areas" requirement ignores opacity), so an invisible fallback can steal
clicks. CSS and React DOM use `display: none` for exactly this.

## What Changes

- New style property `display` with the values `"flex"` (the default) and `"none"`.
- A node with `display: "none"`, and its whole subtree, takes no space in layout, has no
  rect, is not painted and is not hit-tested. Its nodes stay in the scene tree and keep
  their props, so showing it again is one `updateProps`.
- A nested `text` with `display: "none"` inside a paragraph contributes no text to it.
- `hideInstance` sends `display: "none"` instead of `opacity: 0`; `unhideInstance` keeps
  resending the real props.
- The value set is an enum so `"grid"` (change `add-css-grid`) can join it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-protocol`: adds the `display` style property and its values.
- `layout`: adds that hidden nodes take no space and have no rect.
- `rendering`: adds that hidden nodes are not painted.
- `hit-testing`: adds that hidden nodes are never hit.
- `text`: adds that hidden nested text contributes no runs.
- `react-renderer`: Suspense hiding uses `display: "none"` instead of opacity.

## Impact

- `crates/core-protocol/src/style.rs` and `packages/react-renderer/src/protocol.ts`
  (new `Display` enum, kept in parity).
- `crates/ui-engine`: `layout.rs` (`Display::None`), `scene_tree.rs` (no rects for
  hidden subtrees, paragraph source skips hidden spans).
- `packages/react-renderer/src/host-config.ts` (`hideInstance`) and its Suspense test.
- Coordination: `add-css-grid` adds `"grid"` to the same enum. Whichever lands second
  extends it. Both changes only ADD requirements, so archiving either first is safe.
