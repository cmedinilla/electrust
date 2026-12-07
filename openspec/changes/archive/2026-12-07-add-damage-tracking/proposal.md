# Proposal

## Why

Every redraw re-encodes the whole scene tree into a fresh `vello::Scene`. Paths, shadows,
gradients and glyph runs are all re-encoded, even when one counter label changed or a
list was only scrolled. That CPU cost grows with the size of the tree, not with the size
of the change, and it gets in the way of the Phase 2 exit criterion (a 1,000-node screen
resizing at 60 fps). This is the open Phase 2 item "Damage tracking: re-encode only dirty
subtrees (a `Scene` per node + `append`)".

## What Changes

- Each node keeps a cached Vello fragment of its own drawing: outer shadows, background
  color, background image, inset shadows, border and, for a paragraph root, its glyphs.
  The fragment is in coordinates relative to the node's top-left corner. It is
  re-encoded only when something it depends on changes: the node's props, its size, its
  paragraph (text, line breaks), an inline span's props, or an inherited `color`.
- Each frame is composed by walking the tree in paint order. The walk opens opacity
  groups and overflow clips, and appends each node's cached fragment at its current
  position and scale. Moving a node (scrolling, layout shifts, `zIndex` changes) or
  changing the DPI scale re-encodes nothing; it only changes where fragments are
  appended.
- `SceneTree::paint` takes `&mut self`, because it updates the cache. A new
  `SceneTree::paint_encodes()` counter reports how many node fragments have been encoded,
  like the existing `text_builds()`.
- Removing a subtree drops its cached fragments.
- The output does not change: a scene built incrementally encodes exactly what a
  from-scratch paint of the same tree encodes, so pixels are identical.

Out of scope: caching whole subtrees, which would skip the composition walk itself;
partial GPU redraws (damage rectangles or scissoring), since Vello still renders the
full frame; skipping work for nodes outside the viewport; and the `criterion` benchmarks
(a separate `TASKS.md` item).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `rendering`: new requirements for incremental scene encoding (which changes re-encode
  a node and which do not) and for incremental output matching a full repaint. The
  "Frame rendered" scenario of "GPU presentation" changes from re-encoding the scene to
  encoding only the nodes that changed.

## Impact

- `crates/ui-engine/src/paint.rs`: split into fragment encoding (per node, local
  coordinates) and frame composition (absolute layers plus `Scene::append`).
- `crates/ui-engine/src/scene_tree.rs`: dirty tracking for paint (props, text, child
  inheritance, sizes found by `collect_rects`) and the per-node fragment cache.
- `crates/app-shell/src/app.rs` and `offscreen.rs`: call `paint` on a mutable tree.
- Paint tests that compare exact encodings build their expected scenes with a helper that
  mirrors composition (a local fragment appended at the node's origin). Tests based on
  draw tags are unaffected.
- CPU memory: one small `Scene` per node with something to draw. Nodes with no drawing
  keep no fragment.
- No protocol, JS or dependency changes.
