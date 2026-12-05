# layout Specification

## Purpose

Computes the position and size of every node with Taffy (Flexbox), translating protocol
styles into Taffy styles and producing absolute rectangles in window coordinates.
Implemented in `crates/ui-engine/src/layout.rs`, `text.rs` and `scene_tree.rs`.

## Requirements

### Requirement: React Native-style defaults

Every node SHALL use flex layout with `flexDirection: column`, `flexGrow: 0` and
`flexShrink: 0` unless its style says otherwise; a node with `display: "grid"` SHALL lay
out its children with CSS Grid instead. Unset sizes SHALL be `auto`.

#### Scenario: Unstyled children stack vertically
- **WHEN** a box contains two boxes without styles
- **THEN** the second child is placed below the first

#### Scenario: Grid container
- **WHEN** a box has `display: "grid"` and `gridTemplateColumns: [50, 50]` and contains three 20px-tall boxes
- **THEN** the first two are side by side at x = 0 and x = 50, and the third starts a new row at y = 20

### Requirement: Inline text runs

A paragraph root (see the `text` capability) SHALL be a single layout leaf. Its runs and
nested `text` nodes SHALL NOT take part in flex layout; their content flows inline inside
the paragraph.

#### Scenario: Interpolated text
- **WHEN** `<text>Clicks: {count}</text>` produces the runs `"Clicks: "` and `"3"`
- **THEN** both runs are on the same line, the second starting where the first ends

#### Scenario: Flex styles on a nested text
- **WHEN** a nested `text` inside a paragraph has `padding` or `flexDirection`
- **THEN** those layout styles have no effect on the paragraph's layout

### Requirement: Style translation

Protocol style properties SHALL map to Taffy: sizes and min sizes as length, percent or
auto; `padding`, `margin` and `gap` as lengths; `borderWidth` as a border on all edges;
`alignItems` and `justifyContent` as the matching alignment; `overflow: "hidden"` as
hidden overflow on both axes, which makes a flex item's automatic minimum size 0.

#### Scenario: Padding and gap
- **WHEN** a row box has `padding: 10` and `gap: 5`, and its first child is 50x20
- **THEN** that child is at (10, 10) and the next child starts at x = 65

#### Scenario: Hidden overflow lets a flex item shrink below its content
- **WHEN** a 100px-wide row holds an item with `flexShrink: 1` and `overflow: "hidden"` whose only child is 300px wide
- **THEN** the item is laid out 100px wide, while the same item with visible overflow stays at least 300px wide

### Requirement: Root fills the viewport

The root container SHALL always be sized to the window's logical viewport.

#### Scenario: Window resize
- **WHEN** the window's logical size becomes 400x300
- **THEN** the root's rect is (0, 0, 400, 300) after the next layout

### Requirement: Absolute rectangles

After layout, every attached node SHALL have an absolute rectangle (x, y, width, height)
in logical window pixels, computed by accumulating Taffy's parent-relative positions.
The descendants of a scroll container SHALL additionally be shifted by minus that
container's scroll offset.

#### Scenario: Nested offset
- **WHEN** a child is at (5, 5) inside a parent at (10, 10)
- **THEN** the child's absolute rect starts at (15, 15)

#### Scenario: Scrolled child
- **WHEN** a child is at (0, 200) inside a scroll container at (10, 10) whose scroll offset is (0, 150)
- **THEN** the child's absolute rect starts at (10, 60)

### Requirement: Layout only when needed

Layout SHALL run only when a batch was applied since the last layout or the viewport
changed. The call SHALL report whether layout ran.

#### Scenario: Nothing changed
- **WHEN** layout is requested twice with the same viewport and no batches in between
- **THEN** the second call reports that no layout ran

### Requirement: Shaped text measurement

A paragraph's size SHALL be its shaped size: width is the widest line after line breaking
at the available width, and height is the sum of its line heights. Padding and border on
the paragraph root SHALL be added around it.

#### Scenario: Unconstrained label
- **WHEN** a single-line paragraph has unlimited available width
- **THEN** its width equals the advance width of its shaped glyphs and its height equals one line height

#### Scenario: Padded paragraph
- **WHEN** a paragraph root has `padding: 8` and its shaped text is 100 × 20
- **THEN** its layout box is 116 × 36

### Requirement: Intrinsic text widths

When Taffy asks for a paragraph's min-content width, the answer SHALL be the width of its
widest unbreakable segment. When it asks for the max-content width, the answer SHALL be
the width with no soft wrapping.

#### Scenario: Shrink-to-fit row
- **WHEN** a paragraph sits in a row whose remaining width is below its max-content width
- **THEN** it wraps, and it never becomes narrower than its min-content width

### Requirement: Text relayout triggers

A change in a paragraph's content or text style SHALL mark its layout dirty, including
inherited text style changes on an ancestor. Layout SHALL then run on the next frame.

#### Scenario: Ancestor font size change
- **WHEN** an ancestor `box` changes `fontSize` from 14 to 20
- **THEN** every paragraph inheriting it is re-measured on the next layout

### Requirement: Hidden nodes take no space

A node with `display: "none"` SHALL be removed from layout together with its whole
subtree: it SHALL take no space, SHALL NOT affect its siblings' positions, and neither it
nor any descendant SHALL have a rect. Setting `display` back SHALL restore its layout on
the next layout pass.

#### Scenario: Hidden sibling
- **WHEN** a column holds three 20px-tall boxes and the middle one has `display: "none"`
- **THEN** the third box is placed directly below the first, at y = 20, and the middle box and its children have no rect

#### Scenario: Shown again
- **WHEN** that middle box's `display` is removed with `updateProps`
- **THEN** after the next layout it has a rect again and the third box moves back to y = 40

### Requirement: Scroll containers

A node with `overflow: "scroll"` SHALL be laid out like one with `overflow: "hidden"`
(its automatic minimum size is 0), with no space reserved for scrollbars. Its scrollable
range on each axis SHALL be the extent of its laid-out content beyond its padding box,
floored at 0.

#### Scenario: Scroll range
- **WHEN** a 100px-tall scroll container without padding holds children totaling 400px in height
- **THEN** its vertical scroll range is 300 and its horizontal range is 0

### Requirement: Scroll offsets

Each scroll container SHALL have a scroll offset, starting at (0, 0) and always within
its scrollable range. Changing the offset SHALL update rects without recomputing Taffy
layout. After a layout that shrinks the range, the offset SHALL be clamped into it. A
node that stops being a scroll container SHALL lose its offset.

#### Scenario: Clamped request
- **WHEN** a container with a vertical range of 300 is scrolled to y = 1000
- **THEN** its offset becomes (0, 300)

#### Scenario: Content shrinks
- **WHEN** a container scrolled to (0, 300) loses children so that its range becomes 100
- **THEN** after the next layout its offset is (0, 100)

### Requirement: Grid track sizing

Grid tracks SHALL be sized as in CSS Grid: fixed and percentage tracks first (percentages
of the grid's content box), then `auto`, `min-content` and `max-content` tracks from
their items, then `fr` tracks share the remaining space in proportion to their
fractions. Tracks SHALL be separated by `columnGap` and `rowGap`.

#### Scenario: Fixed and flexible columns
- **WHEN** a 420px-wide grid has `gridTemplateColumns: [100, "1fr", "2fr"]` and `columnGap: 10`
- **THEN** the columns start at x = 0, 110 and 220 and are 100, 100 and 200px wide

#### Scenario: Implicit rows
- **WHEN** a grid with two columns, no `gridTemplateRows` and `gridAutoRows: [40]` holds five items
- **THEN** the items fill three rows, each 40px tall

### Requirement: Grid item placement

A grid item SHALL be placed on the lines named by `gridColumn` and `gridRow`, spanning
`span` tracks when given. Items without a placement SHALL fill the next free cell, row by
row.

#### Scenario: Spanning header
- **WHEN** a three-column grid's first item has `gridColumn: { start: 1, span: 3 }`
- **THEN** that item spans the full width of the first row, and the next item starts in the first column of the second row

### Requirement: Per-axis gaps

`rowGap` and `columnGap` SHALL set the gap on one axis and take precedence over `gap`,
which sets both, in both flex and grid containers.

#### Scenario: Row override
- **WHEN** a column flex box has `gap: 10` and `rowGap: 4`, and holds two 20px-tall children
- **THEN** the second child is at y = 24

### Requirement: Absolute positioning

A node with `position: "absolute"` SHALL be taken out of its parent's flex flow: it
SHALL NOT take space or move its siblings. It SHALL be placed against its parent's
padding box using its offsets. With both offsets set on an axis and no size on that
axis, it SHALL stretch between them. Without offsets on an axis it SHALL keep its flow
position on that axis.

#### Scenario: Badge in a corner
- **WHEN** a 100x50 box with `padding: 10` holds an absolute 16x16 child with `top: 0, right: 0`
- **THEN** the child's rect is at x = 84, y = 0 relative to the box (the top-right corner of its padding box, not of the padding-inset content box), and the box's other children are laid out as if the child were not there

#### Scenario: Overlay filling its parent
- **WHEN** an absolute child with `inset: 0` and no size is inside a 200x100 box without padding
- **THEN** the child's rect is the box's full 200x100 area

#### Scenario: Percentage offset
- **WHEN** an absolute child has `left: "50%"` inside a box whose padding box is 200px wide
- **THEN** its left edge is 100px from the padding box's left edge

### Requirement: Relative offsets

A node with `position: "relative"` (or no `position`) and offsets SHALL be shifted from
its flow position by them (`left`/`top` move right/down, `right`/`bottom` move left/up),
without changing its siblings' positions.

#### Scenario: Nudged item
- **WHEN** the first of two stacked 20px-tall boxes has `top: 5`
- **THEN** it is drawn at y = 5 and the second box stays at y = 20
