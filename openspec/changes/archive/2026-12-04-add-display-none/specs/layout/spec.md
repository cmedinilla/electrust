# Spec Delta

## ADDED Requirements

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
