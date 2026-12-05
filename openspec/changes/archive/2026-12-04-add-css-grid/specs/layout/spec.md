# Spec Delta

## MODIFIED Requirements

### Requirement: React Native-style defaults

Every node SHALL use flex layout with `flexDirection: column`, `flexGrow: 0` and
`flexShrink: 0` unless its style says otherwise; a node with `display: "grid"` SHALL lay
out its children with CSS Grid instead. Unset sizes SHALL be `auto`.

#### Scenario: Unstyled children stack vertically
- **WHEN** a box contains two boxes without styles
- **THEN** the second child is placed below the first

#### Scenario: Grid container
- **WHEN** a box has `display: "grid"` and `gridTemplateColumns: [50, 50]` and contains three 20px-tall boxes
- **THEN** the first two are side by side at x = 0 and x = 50, and the third starts a new row at y = 20

## ADDED Requirements

### Requirement: Grid track sizing

Grid tracks SHALL be sized as in CSS Grid: fixed and percentage tracks first (percentages
of the grid's content box), then `auto`, `min-content` and `max-content` tracks from
their items, then `fr` tracks share the remaining space in proportion to their
fractions. Tracks SHALL be separated by `columnGap` and `rowGap`.

#### Scenario: Fixed and flexible columns
- **WHEN** a 420px-wide grid has `gridTemplateColumns: [100, "1fr", "2fr"]` and `columnGap: 10`
- **THEN** the columns start at x = 0, 110 and 220 and are 100, 100 and 200px wide

#### Scenario: Implicit rows
- **WHEN** a grid with two columns, no `gridTemplateRows` and `gridAutoRows: [40]` holds five items
- **THEN** the items fill three rows, each 40px tall

### Requirement: Grid item placement

A grid item SHALL be placed on the lines named by `gridColumn` and `gridRow`, spanning
`span` tracks when given. Items without a placement SHALL fill the next free cell, row by
row.

#### Scenario: Spanning header
- **WHEN** a three-column grid's first item has `gridColumn: { start: 1, span: 3 }`
- **THEN** that item spans the full width of the first row, and the next item starts in the first column of the second row

### Requirement: Per-axis gaps

`rowGap` and `columnGap` SHALL set the gap on one axis and take precedence over `gap`,
which sets both, in both flex and grid containers.

#### Scenario: Row override
- **WHEN** a column flex box has `gap: 10` and `rowGap: 4`, and holds two 20px-tall children
- **THEN** the second child is at y = 24
