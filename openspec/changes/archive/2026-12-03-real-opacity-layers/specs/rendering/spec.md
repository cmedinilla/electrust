# Spec Delta

## MODIFIED Requirements

### Requirement: Opacity

A node's `opacity` (default 1, clamped to [0, 1]) SHALL apply to the node and its whole
subtree as a group: the subtree is composited at full alpha and then blended once with
that opacity. Nested translucent nodes SHALL nest groups, so their opacities multiply.
Colors inside a group SHALL be drawn at their own alpha. A node with opacity 0 SHALL draw
nothing, nor SHALL any of its descendants.

#### Scenario: Nested opacity
- **WHEN** a parent has opacity 0.5 and its child has opacity 0.5
- **THEN** the child's colors appear at 25% of their alpha over what is behind the parent

#### Scenario: Overlapping content in a faded group
- **WHEN** a box with opacity 0.5 and an opaque white background contains an opaque red child box
- **THEN** inside the child's rect the result is red blended at 50% over what is behind the parent, with no white showing through

#### Scenario: Opaque colors stay opaque inside the group
- **WHEN** a node with opacity 0.5 has a background color with alpha 255
- **THEN** that background is drawn at alpha 255 within the group, and the group is faded as a whole

#### Scenario: Fully transparent subtree
- **WHEN** a node has opacity 0, as when Suspense hides it
- **THEN** neither it nor any descendant is drawn, and it remains in the tree for layout and hit-testing

#### Scenario: Opaque node
- **WHEN** a node has no `opacity` or `opacity: 1`
- **THEN** it and its subtree are painted without an extra group

### Requirement: Text opacity

A paragraph's glyphs SHALL be faded by the groups of the paragraph root and its
ancestors, like any box. Inside a paragraph, the glyphs of an inline `text` span SHALL
additionally have their color's alpha multiplied by the opacity of that span and of every
inline span between it and the paragraph root.

#### Scenario: Faded label
- **WHEN** a paragraph's parent `box` has `opacity: 0.5`
- **THEN** the paragraph's glyphs are drawn at their own alpha inside the parent's group, which is blended at 50%

#### Scenario: Faded inline span
- **WHEN** a paragraph contains an inline `text` span with `opacity: 0.5`
- **THEN** that span's glyphs are drawn at half of their color's alpha and the rest of the paragraph at full alpha
