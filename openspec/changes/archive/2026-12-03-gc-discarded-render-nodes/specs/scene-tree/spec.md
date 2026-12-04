# Spec Delta

## ADDED Requirements

### Requirement: Detached node count

The tree SHALL report how many nodes are detached: created but not reachable from the
root. A node removed with `removeChild` is destroyed and SHALL NOT count as detached.

#### Scenario: Created but never appended
- **WHEN** `createNode` is applied for ids 1 and 2, and only 1 is appended to the root
- **THEN** the tree reports 1 detached node

#### Scenario: Detached subtree
- **WHEN** node 3 is created with child 4 and neither is appended to an attached node
- **THEN** the tree reports 2 detached nodes
