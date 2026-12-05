# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
