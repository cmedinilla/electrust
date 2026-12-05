# Spec Delta

## ADDED Requirements

### Requirement: Scrolled content

Hit-testing SHALL use the scrolled rects, so a point resolves to the content drawn
under it. Content of a scroll container SHALL NOT be hit outside that container's
rect.

#### Scenario: Clicking a scrolled row
- **WHEN** a list is scrolled so that row 5 is drawn at the pointer
- **THEN** the hit path ends in row 5, not in the row that is at that position when the list is not scrolled

#### Scenario: Scrolled-away row
- **WHEN** row 1 has been scrolled above the container and the pointer is over the area just above the container
- **THEN** row 1 is not on the hit path
