# Spec Delta

## MODIFIED Requirements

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
