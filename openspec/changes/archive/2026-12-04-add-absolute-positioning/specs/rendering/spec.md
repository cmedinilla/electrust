# Spec Delta

## MODIFIED Requirements

### Requirement: Paint order

Each parent SHALL be painted before its children. Siblings SHALL be painted in
ascending `zIndex` order, and siblings with equal `zIndex` (0 by default) in tree order,
so later nodes appear on top. `zIndex` SHALL only order a node among its siblings: a
node and its subtree are always painted together, between its siblings.

#### Scenario: Child over parent background
- **WHEN** a box with a background contains a child box with another background
- **THEN** the child's color is drawn over the parent's

#### Scenario: Raised sibling
- **WHEN** a parent has the children A (`zIndex: 1`) and B (no `zIndex`) that overlap
- **THEN** A is drawn over B even though B comes later in the tree

#### Scenario: zIndex does not escape the parent
- **WHEN** a child with `zIndex: 100` is inside box P, and P's later sibling Q overlaps it
- **THEN** Q is drawn over the child, because the child is painted as part of P
