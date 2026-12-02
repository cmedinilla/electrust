# Spec Delta

## MODIFIED Requirements

### Requirement: Inline text runs

A paragraph root (see the `text` capability) SHALL be a single layout leaf. Its runs and
nested `text` nodes SHALL NOT take part in flex layout; their content flows inline inside
the paragraph.

#### Scenario: Interpolated text
- **WHEN** `<text>Clicks: {count}</text>` produces the runs `"Clicks: "` and `"3"`
- **THEN** both runs are on the same line, the second starting where the first ends

#### Scenario: Flex styles on a nested text
- **WHEN** a nested `text` inside a paragraph has `padding` or `flexDirection`
- **THEN** those layout styles have no effect on the paragraph's layout

## REMOVED Requirements

### Requirement: Approximate text measurement

**Reason**: Replaced by real shaping. The fixed `0.55 × fontSize` advance produced wrong
widths for every font.
**Migration**: See "Shaped text measurement" below and the `text` capability. Code that
relied on exact approximate sizes (tests, snapshots) must assert against shaped sizes or
relative properties instead.

### Requirement: Inherited font size

**Reason**: Generalized to every text style property.
**Migration**: See "Text style inheritance" in the `text` capability. `fontSize` keeps the
same rule: nearest ancestor, default 16.

## ADDED Requirements

### Requirement: Shaped text measurement

A paragraph's size SHALL be its shaped size: width is the widest line after line breaking
at the available width, and height is the sum of its line heights. Padding and border on
the paragraph root SHALL be added around it.

#### Scenario: Unconstrained label
- **WHEN** a single-line paragraph has unlimited available width
- **THEN** its width equals the advance width of its shaped glyphs and its height equals one line height

#### Scenario: Padded paragraph
- **WHEN** a paragraph root has `padding: 8` and its shaped text is 100 × 20
- **THEN** its layout box is 116 × 36

### Requirement: Intrinsic text widths

When Taffy asks for a paragraph's min-content width, the answer SHALL be the width of its
widest unbreakable segment. When it asks for the max-content width, the answer SHALL be
the width with no soft wrapping.

#### Scenario: Shrink-to-fit row
- **WHEN** a paragraph sits in a row whose remaining width is below its max-content width
- **THEN** it wraps, and it never becomes narrower than its min-content width

### Requirement: Text relayout triggers

A change in a paragraph's content or text style SHALL mark its layout dirty, including
inherited text style changes on an ancestor. Layout SHALL then run on the next frame.

#### Scenario: Ancestor font size change
- **WHEN** an ancestor `box` changes `fontSize` from 14 to 20
- **THEN** every paragraph inheriting it is re-measured on the next layout
