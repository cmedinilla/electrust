# Spec Delta

## ADDED Requirements

### Requirement: Positioning style properties

The style SHALL support `position` (`"relative"`, the default, or `"absolute"`), the
offsets `top`, `right`, `bottom` and `left` (each a style dimension), the shorthand
`inset` (a dimension for all four edges, or an object with optional `top`, `right`,
`bottom`, `left` dimensions) and `zIndex` (an integer, default 0).

#### Scenario: Pinned to a corner
- **WHEN** a style has `"position": "absolute", "top": 0, "right": "10%", "zIndex": 2`
- **THEN** it decodes to absolute positioning with a top offset of 0, a right offset of 10% and z-index 2

#### Scenario: Inset shorthand
- **WHEN** a style has `"inset": 0`
- **THEN** all four offsets decode to 0

#### Scenario: Edge overrides the shorthand
- **WHEN** a style has `"inset": 0, "left": 20`
- **THEN** the left offset is 20 and the other three are 0

#### Scenario: Invalid values
- **WHEN** a style has `"position": "fixed"` or `"zIndex": 1.5`
- **THEN** decoding fails
