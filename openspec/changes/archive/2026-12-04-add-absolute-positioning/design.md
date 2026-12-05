# Design

## Context

- `to_taffy` never sets `position` or `inset`. Taffy 0.16 supports
  `Position::{Relative, Absolute}` and `inset: Rect<LengthPercentageAuto>`. Like Yoga, an
  absolute child's containing block is its **parent's** padding box, not the nearest
  positioned ancestor as in CSS.
- `collect_rects` accumulates `layout.location`, which Taffy already reports for
  absolute and relatively offset nodes, so absolute rects need no new math.
- `paint` pushes children onto its stack in tree order. `hit_path` walks down from the
  root, entering a child only when it contains the point, so it can never reach content
  outside a parent's rect.
- Paint clips for `overflow: "hidden"` and `"scroll"` (rendering "Overflow clipping" and
  "Scroll containers clip": the padding box, with rounded corners). Scroll containers
  shift their descendants' rects by the scroll offset, but not their own rect, so the clip
  stays where the container is drawn.
- `SceneTree::scroll_by` picks the container to scroll from `hit_path`, so it inherits
  whatever search `hit_path` does.

## Goals / Non-Goals

**Goals:**

- Absolute and relative positioning, sibling-scoped `zIndex`, and hit-testing that
  agrees with what is painted.

**Non-Goals:**

- CSS containing blocks (nearest positioned ancestor), `position: fixed` or `sticky`,
  and CSS stacking contexts (a decision made with the user: `zIndex` is sibling-scoped).
- Hit areas that follow rounded corners: clip tests use the clip rectangle, consistent
  with "Rectangular hit areas".

## Decisions

### Protocol shape: separate edges plus an `inset` shorthand

`Style` gains `position: Option<Position>`, `top`/`right`/`bottom`/`left:
Option<Dimension>`, `inset: Option<Inset>` and `z_index: Option<i32>`. `Inset` decodes
like `Edges` (one value or an object) but holds `Option<Dimension>` per edge, so `%` and
`auto` work. Layout resolves each edge as "edge property, else inset, else auto".
Individual edges are what React Native users write, and `inset` is what the roadmap and
CSS name, so we support both.

*Alternative:* `inset` only. Rejected: `top: 0` is the most common positioning style
in RN code.

### One helper for paint order: `children_in_paint_order`

`SceneTree::children_in_paint_order(id)` returns the children stably sorted by
`zIndex` (default 0). `paint` pushes them onto its stack in reverse, and `hit_test`
iterates them in reverse. A shared helper keeps both orders identical by construction,
which the spec ("what is painted is what is hit") depends on. It returns the children
unsorted when none has a `zIndex`, which is the common case, so there is no allocation
or sort.

### Hit-testing becomes a depth-first search in reverse paint order

`hit_path` recurses from the root, carrying the current clip rect (the intersection of
the padding boxes of clipping ancestors). For each node it first tries its children
from topmost to bottommost; the first one that yields a hit wins and the node is
prepended to that path. If no child hits, the node itself is the hit when its rect
contains the point and the point is inside the clip. The root still has to contain the
point. Paragraph roots remain leaves.

*Alternative:* keep "parent must contain the point" and special-case absolute nodes.
Rejected (decided with the user): overflowing flex children have the same problem.

### Clip area as a rectangle, defined by "clips its content"

The search asks one predicate, `clips_content(style)`: `overflow` is `Hidden` or `Scroll`,
the same rule paint uses. Paint already uses the padding box. Hit-testing intersects plain rectangles (no radii), which also keeps the
"Rectangular hit areas" requirement true.

## Risks / Trade-offs

- [Hit-testing can no longer prune subtrees whose root does not contain the point, so
  it visits every node outside clipping containers] → O(n) per pointer event, like
  painting. The 10k-node benchmark item in Phase 2 will measure it. If it shows up,
  cache each subtree's bounds after layout and prune with them.
- [Relative offsets move a node's paint and hit area but not its siblings, so it can
  overlap them] → That is CSS behavior; documented in the scenario.
- [`zIndex` on inline nodes inside a paragraph has no effect] → Inline nodes are not
  painted or hit-tested on their own; noted in the TS doc comment.
