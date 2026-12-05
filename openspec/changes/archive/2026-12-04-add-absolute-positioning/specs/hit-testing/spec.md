# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
