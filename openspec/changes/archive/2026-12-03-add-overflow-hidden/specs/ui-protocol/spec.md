# Spec Delta

## MODIFIED Requirements

### Requirement: Paint and text style properties

The style SHALL support the paint properties `backgroundColor`, `borderRadius`,
`borderWidth`, `borderColor`, `opacity` and `overflow`, and the text properties `color`, `fontSize`,
`fontFamily`, `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing` and `textAlign`.

#### Scenario: Border
- **WHEN** a style has `"borderWidth": 1, "borderColor": "#e3e6eb"`
- **THEN** both fields decode and are available to the renderer

#### Scenario: Full text style
- **WHEN** a style has `"fontFamily": "Inter, sans-serif", "fontWeight": 600, "fontStyle": "italic", "lineHeight": 24, "letterSpacing": 0.5, "textAlign": "center"`
- **THEN** every field decodes and is available to the text engine

#### Scenario: Overflow values
- **WHEN** a style has `"overflow": "hidden"`
- **THEN** it decodes to hidden overflow; the accepted values are `visible` and `hidden`, and any other value fails decoding like other invalid enum values
