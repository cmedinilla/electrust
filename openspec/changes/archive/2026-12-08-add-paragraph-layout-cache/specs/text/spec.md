# Spec Delta

## ADDED Requirements

### Requirement: Shaping is shared between identical paragraphs

Paragraphs in the same window with the same content and the same shaping styles SHALL be
shaped once. Shaping styles are `fontSize`, `fontFamily`, `fontWeight`, `fontStyle`,
`lineHeight` and `letterSpacing`, each with the character range it applies to. `color`
and `opacity` SHALL NOT affect sharing.

#### Scenario: Repeated list rows
- **WHEN** a batch creates 100 paragraphs that all read `Untitled` with the same text style
- **THEN** the next layout runs one shaping pass for them, and all 100 are laid out and painted

#### Scenario: Same label in two colors
- **WHEN** two paragraphs read `Save` with the same font settings, one drawn white and one drawn black
- **THEN** they share one shaping pass and each is painted in its own color

#### Scenario: Different span boundaries
- **WHEN** one paragraph is `<text>Hello <text style={{ fontWeight: "bold" }}>world</text></text>` and another is the plain text `Hello world` with no bold span
- **THEN** each is shaped separately

### Requirement: Remounted paragraphs reuse their shaping

A paragraph created with the same content and shaping styles as one shaped earlier in
the same window SHALL reuse that shaping while the cached result is still held, even if
the first paragraph was destroyed.

#### Scenario: Key change remount
- **WHEN** React removes a paragraph that reads `Clicks: 3` and creates a new one with the same text and style
- **THEN** the next layout runs no shaping pass for it

### Requirement: Line breaks are reused for widths already measured

Measuring a paragraph again at an available width it was already measured at, with no
content or shaping style change in between, SHALL give the same size without breaking
its lines again. The final line break at the paragraph's laid-out width SHALL be skipped
when its lines are already broken at that width.

#### Scenario: Repeated measurement in one layout pass
- **WHEN** layout measures the same paragraph twice at a definite available width of 200
- **THEN** both measurements return the same size and lines are broken once

#### Scenario: Layout with nothing changed in the paragraph
- **WHEN** a sibling's padding changes and the paragraph's available width stays the same
- **THEN** the next layout runs no shaping pass and no line-breaking pass for that paragraph

### Requirement: Paragraph cache is bounded

The shaping cache SHALL hold at most a fixed number of shaped paragraphs per window and
SHALL evict the least recently used entry when it is full. Eviction SHALL NOT change
layout or painting. A later paragraph with an evicted key SHALL simply be shaped again.

#### Scenario: More distinct paragraphs than the cache holds
- **WHEN** a window shows more distinct paragraphs than the cache can hold
- **THEN** every paragraph is still measured and painted from its own content, and the number of cached entries never exceeds the limit

#### Scenario: Evicted entry is shaped again
- **WHEN** a paragraph is created whose key was evicted from the cache
- **THEN** it is shaped once and laid out exactly as a fresh paragraph with that content
