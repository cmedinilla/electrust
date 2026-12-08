# Design

## Context

- `SceneTree::paint(&self, scene, scale)` (in `ui-engine/src/paint.rs`) walks the tree
  in paint order with an explicit stack. For each laid-out node it:
  1. pushes the opacity group: the viewport rect, or the border box if the node clips
     and has no outer shadows;
  2. draws its outer shadows, `backgroundColor`, `backgroundImage`, inset shadows and
     border;
  3. pushes its padding-box clip;
  4. draws a paragraph root's glyphs;
  5. visits its children;
  6. pops its layers.

  Everything is encoded in absolute logical coordinates under `Affine::scale(scale)`.
- `app-shell` calls `scene.reset()` and `tree.paint(...)` on every redraw, and redraws
  only when `tree.generation()` moved. `offscreen.rs` paints a fresh `Scene` per PNG.
- `Scene::append(&other, Some(t))` (vello 0.12, `vello_encoding::Encoding::append`) is
  an O(n) copy of the other encoding. It multiplies every transform of the fragment,
  including glyph-run transforms, by `t`, and rebases gradient ramps, glyph runs and
  patches. A fresh `Scene` always encodes its first transform, so a fragment encoded with
  `Affine::IDENTITY` moves correctly when appended with a translation.
- The tree already tracks paragraph work: `dirty_paragraphs`, `mark_paragraph_of`,
  `mark_paragraphs_within`, `paragraph_root_of` and the `text_builds()` counter. Rects
  are recomputed by `collect_rects` (on scroll, or after Taffy runs).
- Paint tests compare exact encodings (`same_encoding`) against scenes built by hand in
  absolute coordinates; there are about 33 such assertions. Other tests decode draw tags
  (`draws()`), which are independent of transforms.

## Goals / Non-Goals

**Goals:**

- Encoding cost proportional to what changed. Scrolling, moving a node and changing the
  scale factor re-encode nothing.
- A scene identical to a full repaint, checked by tests, so the cache can never show stale
  pixels without a test failing.

**Non-Goals:**

- Caching composed subtrees. Each subtree level would copy all of its descendants'
  encodings, so memory would grow as O(nodes × depth); the per-frame walk stays O(n).
- GPU-side damage (scissor or partial present), and culling nodes outside the viewport.

## Decisions

### A fragment per node, in local coordinates

`SceneTree` gets
`paint_cache: HashMap<NodeId, CachedPaint { size: (f32, f32), content: Option<LayoutRect>, fragment: Option<Scene> }>`,
plus `paint_dirty: HashSet<NodeId>` and a `paint_encodes: u64` counter.

A node's fragment holds everything the node draws itself, in coordinates relative to its
border-box origin, at scale 1:

- its outer shadows (with their even-odd clip layer), `backgroundColor`,
  `backgroundImage`, inset shadows (with their padding-box clip) and border;
- for a paragraph root, its own padding-box clip (if it clips), its glyphs and the pop.
  A paragraph root has no layout children, so that clip never needs to stay open past
  the fragment.

A node that draws nothing stores `fragment: None`, so layout-only boxes keep only a small
cache entry.

*Alternative:* fragments in absolute coordinates. Rejected: every scroll or layout shift
would re-encode everything that moved, which is the common case.

### Frame composition

`paint(&mut self, scene, scale)` keeps the same traversal, but per node it:

1. pushes the opacity group as today (shapes in absolute coordinates under
   `Affine::scale(scale)`, computed from the rect and the fitted radii, which is cheap);
2. refreshes the node's fragment if needed (see below);
3. appends the fragment with `Affine::scale(scale) * Affine::translate(origin)`;
4. for a box that clips, pushes its padding-box clip;
5. schedules its children and the pops.

Layers whose shapes depend on absolute position or the viewport (opacity groups, box
clips) are never cached. They are re-encoded each frame, which costs one path per
translucent or clipping node.

`paint_encodes()` returns the counter. `paint` needs `&mut self`: app-shell already owns
each window's tree mutably, and `offscreen::write` changes to take `&mut SceneTree`.

*Alternative:* keep `&self` with a `RefCell` cache. Rejected: it hides mutation for no
gain, and `!Sync` is irrelevant here.

### When a fragment is re-encoded

A fragment is re-encoded when the node is in `paint_dirty`, has no cache entry, or its
cached `size` or `content` (the paragraph content rect, relative to the node) differs
from the current layout. Nodes are added to `paint_dirty` by:

- `updateProps` on the node. If the node is inline, its paragraph root is marked instead,
  through `paragraph_root_of`.
- `updateProps` that changes `color`: every node in the subtree, since they inherit it
  (paragraph glyphs and shadows without a color).
- `rebuild_dirty_paragraphs`: every re-shaped paragraph root. This covers `setText`,
  inserting or removing spans, and text style changes.
- `insert` of an existing subtree under a new parent: every node in the moved subtree,
  since its inherited color may differ.

Size and content checks happen in `paint` itself, so `collect_rects` needs no new
bookkeeping. Position changes are absorbed by the append transform. `destroy_subtree`
removes cache entries and dirty marks. Nodes skipped by paint (`display: none`,
opacity 0) keep their marks until they are painted again.

*Alternative:* hash each node's paint-relevant inputs. Rejected: hashing `Style` (floats,
gradients) and paragraph state on every frame costs about as much as re-encoding a
simple box.

### Tests

- Add a test helper, `node(expected, origin, |s| …)`, that encodes a local fragment and
  appends it at `origin` the same way composition does. Expected scenes in the
  `same_encoding` tests are rewritten with it. Their local shapes become relative to each
  node's origin, which keeps them easy to read.
- Equivalence test: apply a scripted sequence (prop updates, inserts and removes,
  `setText`, `color` changes, scrolls, viewport and scale changes) to tree A, painting
  after each step; build tree B straight in the final state; assert
  `same_encoding(A, B)`. If a test needs the full-repaint baseline independently of the
  cache, it can call a debug-only `clear_paint_cache()`.
- Counter tests for each scenario in the spec, using `paint_encodes()` deltas.

## Risks / Trade-offs

- [A missed invalidation leaves stale pixels] → The equivalence test covers each
  invalidation path. Future style properties that are read across nodes (like `color`)
  must add a mark; this is noted in the `paint_dirty` doc comment and in
  `ARCHITECTURE.md`.
- [Memory for one `Scene` per drawing node: about 10 small vectors each] → Acceptable
  for thousands of nodes. Nodes that draw nothing store no fragment. `bench/measure.py`
  reports the effect on the demo before and after, as a note in the PR.
- [Composition is still O(n) memcpy per changed frame] → Far cheaper than encoding
  (no path building, no glyph-run setup). Subtree caching remains possible later.
- [Encodings change shape (extra transform tags per fragment), so encoding-exact tests
  must be rewritten] → One-time cost, covered by the helper.

## Migration Plan

None: internal to `ui-engine` and its callers. Rollback means reverting the PR.
