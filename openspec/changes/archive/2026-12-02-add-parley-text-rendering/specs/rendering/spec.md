# Spec Delta

## REMOVED Requirements

### Requirement: Placeholder text

**Reason**: Real glyphs are drawn now.
**Migration**: See "Glyph rendering" below. Nothing depends on the placeholder bars.

## ADDED Requirements

### Requirement: Glyph rendering

Every paragraph SHALL draw its shaped glyphs inside the content box of its paragraph root
(inside padding and border), in each span's resolved `color`. Glyph outlines SHALL be
rendered at the window's physical resolution, not scaled up from a logical-pixel bitmap.

#### Scenario: Readable button label
- **WHEN** the demo app is shown
- **THEN** the buttons show the words "Reset" and "Increment" in white, and the card shows "Electrust counter" and "Clicks: 0"

#### Scenario: Retina sharpness
- **WHEN** the scale factor is 2
- **THEN** glyph edges are antialiased at physical-pixel resolution

### Requirement: Text paint order

A paragraph's glyphs SHALL be drawn after the paragraph root's background and border, and
before the following siblings.

#### Scenario: Label on a colored box
- **WHEN** a `text` with a `backgroundColor` contains text
- **THEN** the glyphs appear on top of the background

### Requirement: Text opacity

Glyphs SHALL be drawn with the effective opacity of their span (own `opacity` multiplied
by every ancestor's), the same rule as boxes.

#### Scenario: Faded label
- **WHEN** a paragraph's parent `box` has `opacity: 0.5`
- **THEN** the paragraph's glyphs are drawn at half of their color's alpha
