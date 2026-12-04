# Design

## Context

This change builds on `real-opacity-layers` (PR #5, open when this was written).
That change replaced the pre-order `walk` in `SceneTree::paint` with an iterative
traversal whose stack holds `Enter(id)` and `PopLayer` entries: a translucent node pushes
a Vello layer and a `PopLayer` marker below its children, so the layer closes after its
last descendant. It also clamps opacity, skips opacity 0 subtrees, and does not descend
into a paragraph root's inline children. Implementation of this change starts from `main`
after PR #5 is merged.

Vello 0.12 offers `Scene::push_clip_layer(clip_style, transform, shape)` for pure clips
and `Scene::push_layer(clip_style, blend, alpha, transform, shape)` for clipped,
blended groups; both are closed with `pop_layer`. Clip shapes accept any `kurbo::Shape`,
including `RoundedRect`.

Taffy 0.16 has `Style::overflow: Point<Overflow>`; `Overflow::Hidden` sets a flex item's
automatic minimum size to 0 and reserves no scrollbar space (`scrollbar_width` stays 0).

Hit-testing (`hit_path`) only descends into a child whose rect contains the point, and
stops at the first node whose rect does not, so content outside any ancestor's rect is
already never hit. See proposal.md for motivation and the spec deltas for behavior.

## Goals / Non-Goals

**Goals:**
- `overflow: "visible" | "hidden"` end to end: protocol (Rust and TS), Taffy mapping,
  rounded clip at paint time.
- At most one extra layer per clipping node, and none for nodes that do not clip.
- Encoding-level unit tests without a GPU, like the opacity tests.

**Non-Goals:**
- `overflow: "scroll"`, scroll offsets and `overflowX`/`overflowY` (next TASKS.md item).
- Clip-aware hit-testing beyond what `hit_path` already does: a point inside a clipping
  node's border (outside its padding box) can still hit a child drawn under it. Rounded
  hit areas stay out of scope, as the hit-testing spec says.
- Per-corner radii; `borderRadius` is one number today.

## Decisions

### 1. Protocol: an `Overflow` enum with `Visible` and `Hidden`

`Style.overflow: Option<Overflow>` in `core-protocol`, serialized as `"visible"` /
`"hidden"` like the other kebab-case enums, and `overflow?: "visible" | "hidden"` in
`protocol.ts`. An enum (not a bool) leaves room for `Scroll` without a wire change.
Unknown values fail decoding, as for every other enum style value.

### 2. Layout: `Overflow::Hidden` on both axes

`to_taffy` sets `overflow = Point { x: Hidden, y: Hidden }` for `overflow: "hidden"` and
leaves Taffy's default (`Visible`) otherwise. `Hidden` rather than `Clip` because CSS
`hidden` makes the automatic minimum size 0 and `Clip` does not, and the next item
(`scroll`) needs the same min-size behavior.

### 3. Paint: clip after the node's own drawing, pop after its subtree

On `Enter` of a laid-out node with `overflow: "hidden"`:

1. Draw its background and border (unclipped by itself).
2. `push_clip_layer` with the padding-box `RoundedRect`: the border box inset by
   `borderWidth`, radius `max(borderRadius - borderWidth, 0)`, under the same DPI
   `transform` as the drawing.
3. Draw its glyphs if it is a paragraph root, then push a `PopLayer` marker below its
   children so the clip closes after its last descendant.

A zero-size clipping node, or one whose padding box is empty, draws nothing and does not
descend: everything inside would be clipped away. The traversal's stack ordering already
nests clips with opacity layers correctly.

### 4. Opacity + clipping: tighter opacity layer, separate clip layer

A node that is both translucent and clipping keeps two layers: the opacity group (it must
include the unclipped background and border) and the inner clip. Since nothing of such a
node is visible outside its border box, the opacity layer's shape becomes its rounded
border box instead of the viewport. This revises `real-opacity-layers`' note that the
node's own shape could serve as a single combined layer: the background and border lie
outside the padding-box clip, so one layer cannot do both.

Alternative: one `push_layer` with alpha and the padding-box clip, drawing the
background and border before it. Rejected: the background and border would not be part
of the faded group, which breaks the group-opacity requirement.

### 5. `push_clip_layer` rather than `push_layer` with alpha 1

`push_clip_layer` is the cheaper encoding for a pure clip. Vello documents that blend
modes other than normal inside a clip layer are mishandled (linebender/vello#1198);
Electrust only draws with normal source-over blending, so this does not apply today.

### 6. Tests compare encoded scenes

Reuse `paint_tests::draws`, extended with the clip layers (Vello encodes both kinds as
`BEGIN_CLIP`; a pure clip has the `clip` blend mode), and check the clip's path bounds
where needed through the encoding's path data or by encoding an expected scene by hand.
Layout scenarios go through `compute_layout` in `ui-engine`; wire-format tests go in
`core-protocol`.

## Risks / Trade-offs

- [PR #5 changes before merging, or is not merged] → The clip work depends on its
  traversal; re-read `paint.rs` on `main` before task 3 and adjust the tasks if the
  traversal differs.
- [A child under a clipping node's border is still hit-testable although not visible] →
  Accepted; documented as a non-goal, revisited with scroll containers.
- [Text clipping depends on the paragraph root's padding box, while long words today
  overflow their width] → This is the intended fix; the scenario covers it.
- [Clip layers cost GPU work in their bounds] → Bounds are the node's padding box, which is
  tight, and non-clipping nodes pay nothing.

## Migration Plan

No migration: `overflow` is optional and defaults to today's behavior (`visible`).
Rollback is reverting the change's commits.
