# Spec Delta

## MODIFIED Requirements

### Requirement: Paint and text style properties

The style SHALL support the paint properties `backgroundColor`, `borderRadius`,
`borderWidth`, `borderColor` and `opacity`, and the text properties `color`, `fontSize`,
`fontFamily`, `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing` and `textAlign`.

#### Scenario: Border
- **WHEN** a style has `"borderWidth": 1, "borderColor": "#e3e6eb"`
- **THEN** both fields decode and are available to the renderer

#### Scenario: Full text style
- **WHEN** a style has `"fontFamily": "Inter, sans-serif", "fontWeight": 600, "fontStyle": "italic", "lineHeight": 24, "letterSpacing": 0.5, "textAlign": "center"`
- **THEN** every field decodes and is available to the text engine

## ADDED Requirements

### Requirement: Font weight values

`fontWeight` SHALL accept a number from 1 to 1000, or the keywords `"normal"` (400) and
`"bold"` (700). Other values SHALL make the command fail to decode.

#### Scenario: Keyword weight
- **WHEN** a style has `"fontWeight": "bold"`
- **THEN** it decodes to weight 700

#### Scenario: Out of range
- **WHEN** a style has `"fontWeight": 0`
- **THEN** deserialization fails with a font weight error

### Requirement: Font style and alignment values

`fontStyle` SHALL accept `"normal"` and `"italic"`. `textAlign` SHALL accept `"start"`,
`"end"`, `"left"`, `"right"` and `"center"`. Other values SHALL make the command fail to
decode.

#### Scenario: Italic
- **WHEN** a style has `"fontStyle": "italic"`
- **THEN** it decodes to the italic style

#### Scenario: Unsupported alignment
- **WHEN** a style has `"textAlign": "justify"`
- **THEN** deserialization fails

### Requirement: Text metric values

`fontFamily` SHALL be a string (a comma-separated family list). `lineHeight` SHALL be a
positive number of logical pixels. `letterSpacing` SHALL be a number of logical pixels,
negative values allowed.

#### Scenario: Line height in pixels
- **WHEN** a style has `"fontSize": 16, "lineHeight": 24`
- **THEN** `lineHeight` decodes to 24 logical pixels, not to a multiplier

#### Scenario: Negative line height
- **WHEN** a style has `"lineHeight": -4`
- **THEN** deserialization fails
