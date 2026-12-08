# Spec Delta

## ADDED Requirements

### Requirement: Selection highlight

A non-collapsed selection SHALL be painted as one rectangle per line fragment it covers,
in the paragraph root's resolved `selectionColor` (inherited, default `#3390ff66`), after
the paragraph root's background and border and before its glyphs. In mixed-direction
lines, it SHALL cover the visual fragments of the selected range.

#### Scenario: Two-line selection
- **WHEN** a selection starts in the middle of line 1 and ends in the middle of line 2
- **THEN** two highlight rectangles are drawn, one per line, under the glyphs

#### Scenario: Custom color
- **WHEN** the paragraph root has `selectionColor: "#ffcc0080"`
- **THEN** the highlight is drawn in that color

### Requirement: Caret

A collapsed selection in a paragraph whose resolved `caretColor` is set SHALL be painted
as a 1 logical pixel wide bar, as tall as its line, at the caret position, in that
color, after the glyphs. Without a `caretColor`, a collapsed selection SHALL paint
nothing.

#### Scenario: Caret after a click
- **WHEN** the user presses inside a selectable paragraph whose root has `caretColor: "#000000"`
- **THEN** a black 1 px bar is drawn at the pressed position

#### Scenario: Read-only label
- **WHEN** the user presses inside a selectable paragraph with no `caretColor`
- **THEN** no caret is drawn
