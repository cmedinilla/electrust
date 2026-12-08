# Spec Delta

## ADDED Requirements

### Requirement: Color glyphs

Glyphs from color fonts (COLR and embedded bitmap formats) SHALL be drawn with the
font's own colors instead of the span's `color`. They SHALL be faded by the opacity of
the paragraph's groups and of their inline spans, like other glyphs, and SHALL be drawn
at the window's physical resolution.

#### Scenario: Emoji next to colored text
- **WHEN** a white paragraph contains `Done ✅` and a color emoji font is installed
- **THEN** `Done` is drawn white and the check mark keeps the emoji font's colors

#### Scenario: Faded emoji span
- **WHEN** an inline span with `opacity: 0.5` contains an emoji
- **THEN** the emoji is drawn at half opacity
