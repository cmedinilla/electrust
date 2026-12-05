# hit-testing Specification

## Purpose

Resolves which node is under a pointer position, using the absolute rectangles produced
by layout. Implemented in `crates/ui-engine/src/hit_test.rs`.

## Requirements

### Requirement: Hit path

The engine SHALL compute the hit path for a point: the path from the root to the
topmost node whose rect contains the point, where "topmost" follows paint order (the
last-painted candidate wins, see the rendering "Paint order" requirement). Points
outside the root produce an empty path. Containment SHALL include the left and top
edges and exclude the right and bottom edges.

#### Scenario: Overlapping siblings
- **WHEN** two sibling boxes with the same `zIndex` overlap at the pointer
- **THEN** the path continues into the sibling that comes later in the children list

#### Scenario: Raised sibling is hit first
- **WHEN** two overlapping siblings are A (`zIndex: 1`) and B (later, no `zIndex`)
- **THEN** the path continues into A

#### Scenario: Outside the window
- **WHEN** the point is outside the root rect
- **THEN** the hit path is empty

### Requirement: Listener-aware target

A hit test for an event kind SHALL return the deepest node on the hit path that has a
listener for that kind, walking up from the deepest node. It SHALL return nothing when no
node on the path listens for it.

#### Scenario: Click on text inside a button
- **WHEN** the pointer is over a text run inside a box with `onClick`
- **THEN** the click target is the box

#### Scenario: Click on empty space
- **WHEN** no node under the pointer has a click listener
- **THEN** there is no target and no event is dispatched

### Requirement: Rectangular hit areas

Hit areas SHALL be the full layout rectangle, regardless of `borderRadius` or opacity.

#### Scenario: Rounded corner
- **WHEN** the pointer is in the transparent corner of a rounded box
- **THEN** the box is still hit

### Requirement: Paragraph content is one hit area

Within a paragraph, the runs and nested `text` nodes SHALL have no hit area of their own.
A point inside a paragraph root's rect SHALL resolve to the paragraph root, and listener
search SHALL walk up from there.

#### Scenario: Click on a button label
- **WHEN** the pointer is over the glyphs of `Increment` inside a clickable `box`
- **THEN** the click target is the `box`

#### Scenario: Listener on a nested span
- **WHEN** a nested `text` inside a paragraph has `onClick` and the pointer is over its glyphs
- **THEN** that nested `text` is not the target; the paragraph root or its nearest listening ancestor is

### Requirement: Hidden nodes are not hit

A node with `display: "none"` and its descendants SHALL never be on a hit path, so they
are never the target of an event.

#### Scenario: Hidden button over a visible one
- **WHEN** a clickable box with `display: "none"` would overlap a visible clickable box at the pointer
- **THEN** the click target is the visible box

### Requirement: Scrolled content

Hit-testing SHALL use the scrolled rects, so a point resolves to the content drawn
under it. Content of a scroll container SHALL NOT be hit outside that container's
rect.

#### Scenario: Clicking a scrolled row
- **WHEN** a list is scrolled so that row 5 is drawn at the pointer
- **THEN** the hit path ends in row 5, not in the row that is at that position when the list is not scrolled

#### Scenario: Scrolled-away row
- **WHEN** row 1 has been scrolled above the container and the pointer is over the area just above the container
- **THEN** row 1 is not on the hit path

### Requirement: Content outside its parent

A node SHALL be a hit candidate even when its parent's rect does not contain the point,
unless an ancestor clips its content (see the rendering overflow requirements) and the
point is outside that ancestor's clip area.

#### Scenario: Child outside its parent
- **WHEN** an absolute badge sticks out of its parent's rect and the pointer is over the part outside it
- **THEN** the path is root, ..., parent, badge

#### Scenario: Clipped child
- **WHEN** the same badge is inside a parent with `overflow: "hidden"`, and the pointer is over the clipped-away part
- **THEN** the badge is not on the path
