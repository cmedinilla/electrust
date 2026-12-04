# Spec Delta

## ADDED Requirements

### Requirement: Overflow clipping

A node with `overflow: "hidden"` SHALL clip everything its descendants draw, and a
paragraph root its own glyphs, to its padding box: its rect inset by `borderWidth`. With
`borderRadius`, the clip SHALL have rounded corners of radius `borderRadius - borderWidth`
(at least 0). The node's own background and border SHALL NOT be clipped by it. Nested
clips SHALL intersect.

#### Scenario: Child larger than its parent
- **WHEN** a 100x100 box with `overflow: "hidden"` contains a 300x300 child with a background
- **THEN** the child's background is visible only inside the parent's 100x100 rect

#### Scenario: Rounded corners clip content
- **WHEN** a box with `overflow: "hidden"` and `borderRadius: 16` contains a child that fills it with a square background
- **THEN** the child's corners are cut along the parent's rounded corners

#### Scenario: Border stays outside the clip
- **WHEN** a box with `overflow: "hidden"`, `borderWidth: 2` and `borderRadius: 8` contains a child that fills its border box
- **THEN** the child is clipped to the area inside the border, with corner radius 6, and the border is drawn in full

#### Scenario: Clipped text
- **WHEN** a `text` with a fixed width, `overflow: "hidden"` and a word longer than that width is painted
- **THEN** glyphs outside its padding box are not drawn

#### Scenario: Nested clips
- **WHEN** a clipping box contains a clipping box that is partly outside it, which contains a child
- **THEN** the child is visible only where both clipping boxes overlap

#### Scenario: Visible overflow
- **WHEN** a node has no `overflow` or `overflow: "visible"`
- **THEN** its children are drawn without a clip, including outside its rect

### Requirement: Clipping with opacity

A node with both `overflow: "hidden"` and 0 < `opacity` < 1 SHALL be faded as one group
that includes its background, border and clipped content.

#### Scenario: Translucent clipping card
- **WHEN** a box with `overflow: "hidden"`, `opacity: 0.5` and a background contains an overflowing child
- **THEN** the box and the clipped part of the child are blended together at 50%, and nothing of the child appears outside the box
