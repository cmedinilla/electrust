# Spec Delta

## MODIFIED Requirements

### Requirement: Paint and text style properties

The style SHALL support the paint properties `backgroundColor`, `backgroundImage`,
`borderRadius`, `borderTopLeftRadius`, `borderTopRightRadius`, `borderBottomRightRadius`,
`borderBottomLeftRadius`, `borderWidth`, `borderColor`, `boxShadow`, `opacity` and
`overflow`, and the text properties `color`, `fontSize`, `fontFamily`, `fontWeight`,
`fontStyle`, `lineHeight`, `letterSpacing`, `textAlign`, `direction` and `lang`.

#### Scenario: Border
- **WHEN** a style has `"borderWidth": 1, "borderColor": "#e3e6eb"`
- **THEN** both fields decode and are available to the renderer

#### Scenario: Shadow and gradient
- **WHEN** a style has `"boxShadow": "0 2px 8px #0003", "backgroundImage": "linear-gradient(#fff, #eee)"`
- **THEN** both fields decode and are available to the renderer

#### Scenario: Full text style
- **WHEN** a style has `"fontFamily": "Inter, sans-serif", "fontWeight": 600, "fontStyle": "italic", "lineHeight": 24, "letterSpacing": 0.5, "textAlign": "center"`
- **THEN** every field decodes and is available to the text engine

#### Scenario: Overflow values
- **WHEN** a style has `"overflow": "scroll"`
- **THEN** it decodes to scrolling overflow; the accepted values are `visible`, `hidden` and `scroll`, and any other value fails decoding like other invalid enum values

#### Scenario: Direction and language
- **WHEN** a style has `"direction": "rtl", "lang": "ar"`
- **THEN** both fields decode and are available to the text engine

## ADDED Requirements

### Requirement: Direction and language values

`direction` SHALL accept `"ltr"`, `"rtl"` and `"auto"`. `lang` SHALL be a BCP 47 language
tag: one or more subtags of 1 to 8 ASCII letters or digits, separated by `-`, the first
made of letters only. Other values SHALL make the command fail to decode.

#### Scenario: Region and script subtags
- **WHEN** a style has `"lang": "zh-Hant-TW"`
- **THEN** it decodes with that tag

#### Scenario: Malformed language
- **WHEN** a style has `"lang": "en_US"` or `"lang": ""`
- **THEN** deserialization fails

#### Scenario: Unsupported direction
- **WHEN** a style has `"direction": "ttb"`
- **THEN** deserialization fails
