# Spec Delta

## ADDED Requirements

### Requirement: Hidden nodes are not hit

A node with `display: "none"` and its descendants SHALL never be on a hit path, so they
are never the target of an event.

#### Scenario: Hidden button over a visible one
- **WHEN** a clickable box with `display: "none"` would overlap a visible clickable box at the pointer
- **THEN** the click target is the visible box
