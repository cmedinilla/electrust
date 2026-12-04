# Spec Delta

## ADDED Requirements

### Requirement: Hidden nodes are not painted

A node with `display: "none"` SHALL draw nothing: no background, border, glyphs or
descendants.

#### Scenario: Hidden card
- **WHEN** a box with a background and children has `display: "none"`
- **THEN** none of its or its descendants' pixels are drawn
