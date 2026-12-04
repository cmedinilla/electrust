# Proposal

## Why

`opacity` is currently applied by multiplying it into the alpha of every color a node and
its descendants draw. That is not how opacity works in CSS (or any compositor): a
translucent group should be rendered as a whole and then faded once. With per-color
alpha, overlapping content inside a faded subtree shows through itself (a child's
background reveals the parent's background beneath it, a border shows the fill under it),
so a half-transparent card looks like a stack of translucent sheets instead of one faded
card. Vello supports compositing layers (`Scene::push_layer`), so the renderer can do this
correctly now. This is the TASKS.md item "Real opacity with `push_layer`".

## What Changes

- A node whose effective `opacity` is below 1 is painted, together with its whole
  subtree, into a compositing layer that is blended once with that opacity (group
  opacity). Colors inside the layer are drawn at their own alpha.
- Nested translucent nodes nest layers, so the result still multiplies down the tree,
  but each level fades its group as a whole.
- A node with `opacity` 0 (as used by Suspense hiding) and its subtree are skipped by
  painting entirely. Hit-testing is unchanged: hidden nodes stay hittable, as today.
- Out-of-range values keep being clamped to `[0, 1]`.
- Inside a paragraph, an inline `text` span's own `opacity` still fades only that span's
  glyph color, because glyph runs of one paragraph cannot be split into separate layers.
  The paragraph root's opacity and its ancestors' are applied through layers like any box.
- **Visible behavior change**: overlapping content inside a translucent subtree no longer
  shows through itself. Apps that relied on the old look will render differently;
  there is no protocol or API change.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `rendering`: the `Opacity` requirement changes from "scale each color's alpha" to group
  opacity through compositing layers, with opacity 0 skipping the subtree; the
  `Text opacity` requirement is narrowed to inline spans, with paragraph roots and their
  ancestors faded through layers.

## Impact

- `crates/ui-engine/src/paint.rs`: the tree walk opens a Vello layer for translucent
  nodes and closes it after their last descendant; color alpha is no longer scaled by
  inherited opacity.
- `crates/ui-engine/src/scene_tree.rs`: a paint walk with enter/leave hooks (or an
  equivalent) and an opacity helper limited to a paragraph's inline spans.
- Tests in `ui-engine` that inspect the encoded `vello::Scene` (layer count, colors).
- No change to `core-protocol`, `protocol.ts`, `js-runtime`, hit-testing or the React
  renderer. GPU cost grows with the number of simultaneously open translucent layers.
