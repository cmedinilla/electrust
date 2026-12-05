# Spec Delta

## ADDED Requirements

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
