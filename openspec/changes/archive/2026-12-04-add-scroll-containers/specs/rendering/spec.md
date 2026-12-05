# Spec Delta

## ADDED Requirements

### Requirement: Scroll containers clip

A node with `overflow: "scroll"` SHALL clip, and fade with opacity, exactly like a node
with `overflow: "hidden"`. Its content SHALL be drawn at its scrolled position. No
scrollbars SHALL be drawn.

#### Scenario: Scrolled list
- **WHEN** a 100px-tall scroll container scrolled to (0, 150) holds ten 50px-tall rows
- **THEN** only rows 4 to 6 (the ones overlapping y = 150 to 250 in content space) are visible, inside the container's padding box
