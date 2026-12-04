# Design

## Context

`SceneTree::paint` (`crates/ui-engine/src/paint.rs`) walks the tree with
`SceneTree::walk`, which is pre-order only: it calls `visit(node, depth)` on entry and has
no hook after a node's last descendant. Opacity is tracked on a `(depth, opacity)` stack
and folded into colors by `to_vello(color, opacity)`. Glyphs use
`SceneTree::effective_opacity(span_node)`, the product over the span and all its
ancestors.

Vello 0.12 offers `Scene::push_layer(clip_style, blend, alpha, transform, clip)` and
`Scene::pop_layer()`. A layer needs a clip shape; the transform only applies to that
shape. Layers nest. `push_layer` clamps `alpha` to [0, 1].

Inline `text` spans are tree nodes without a layout rect. Their glyphs are drawn by the
paragraph root, interleaved in glyph runs (a run's brush is an index into the
paragraph's `span_nodes`).

See proposal.md for motivation and the spec delta for the required behavior.

## Goals / Non-Goals

**Goals:**
- Group opacity with one Vello layer per translucent laid-out node, balanced exactly
  (every push has its pop, also for the last nodes of the tree).
- Zero added cost for opaque trees: no layer when opacity is 1.
- Unit tests that check the encoded scene without a GPU.

**Non-Goals:**
- Clipping (`overflow: hidden`). It is the next TASKS.md item and will reuse the same
  enter/leave traversal, but nothing here clips content.
- Tight layer bounds per subtree (see Decisions).
- Changing hit-testing: opacity, including 0, still has no effect on hit areas.
- Blend modes other than normal source-over.

## Decisions

### 1. Paint with an explicit enter/leave traversal

`paint` gets its own iterative traversal with an explicit stack of `Enter(id)` and
`Leave` entries. On `Enter`, a translucent node pushes a layer and also pushes a `Leave`
marker below its children; on `Leave`, the layer is popped. The traversal is iterative so
deep trees cannot overflow the call stack, like the current `walk`.

Alternatives: a recursive painter (simpler, but stack depth equals tree depth), or keeping
`walk` and popping layers when the depth decreases, as the opacity stack does now (it
needs an extra flush at the end of the walk, which is easy to get wrong). `walk` itself
stays as it is for `debug_dump` and other callers.

### 2. Layer only for laid-out nodes with 0 < opacity < 1

- Opacity 1 (or unset): no layer.
- Opacity 0: skip the node and its subtree (no `Enter` for children). This also avoids
  allocating a layer for every node hidden by Suspense.
- Inline spans (no layout rect) never open layers; they are handled by glyph color
  (Decision 4). The painter does not descend into a paragraph's inline children at all,
  since the paragraph root draws them.
- A zero-size laid-out node with 0 < opacity < 1 still opens a layer: its own box draws
  nothing, but its children may overflow it and must be faded.

### 3. Layer clip = the viewport

The clip shape of each layer is the viewport rect (physical px, from the tree's last
layout viewport). Opacity must not clip: children can overflow their parent's rect, and
there is no `overflow: hidden` yet. The viewport is the smallest shape that is always
correct.

Alternative: the union of the subtree's rects (tighter, cheaper on the GPU, but needs an
extra pass over the subtree for every translucent node). Deferred until profiling shows
layer cost matters; when `overflow: hidden` lands, a node that both clips and is
translucent will use its own rounded rect as the layer shape, which is tight for free.

### 4. Inline span opacity stays in glyph color

A paragraph's glyph runs from different spans are interleaved in one layout, so a span
cannot be isolated in its own layer without splitting the paragraph. The glyph color's
alpha is multiplied by the opacities of the span and of each inline ancestor up to, but
not including, the paragraph root. The root and its ancestors are faded by layers. This
replaces `effective_opacity` in painting with a helper bounded by the paragraph root.
`effective_opacity` keeps its current meaning; it is removed only if nothing else uses it.

### 5. Tests compare encoded scenes

`vello::Scene::encoding()` exposes `draw_tags` (`BEGIN_CLIP`/`END_CLIP` per layer),
`n_clips` and `draw_data` (colors as packed premultiplied RGBA). Tests build a small tree,
paint it, and compare with a scene encoded by hand with the expected
`push_layer`/`fill`/`pop_layer` calls, or count tags and check balanced layers. This runs
in `cargo test` without a GPU. A visual check of the demo through `--render-png` is a
manual step, since CI has no GPU adapter.

## Risks / Trade-offs

- [Many translucent nodes open many viewport-sized layers, each costing GPU work over
  the whole screen] → Opaque nodes pay nothing and opacity 0 subtrees are skipped; tight
  bounds (Decision 3) are the follow-up if profiling shows a problem.
- [Deep nesting of translucent nodes could exceed Vello's blend stack and spill to
  slower memory] → Rare in UI trees; noted, not mitigated.
- [Visible change for existing apps: overlapping content in faded subtrees renders
  differently] → Intended (it now matches CSS); called out in the proposal.
- [Unbalanced push/pop corrupts the whole scene] → The `Leave` marker is pushed in the
  same step as the layer, and a test asserts `BEGIN_CLIP` and `END_CLIP` counts match for
  trees whose last nodes are translucent.

## Migration Plan

No data or protocol migration. Rollback is reverting the `ui-engine` commit.
