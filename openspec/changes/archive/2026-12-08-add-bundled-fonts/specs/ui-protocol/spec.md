# Spec Delta

## ADDED Requirements

### Requirement: Font face descriptors

A font face descriptor SHALL have a required non-empty `family` string, a required `src`
string, an optional `weight` (the same values as `fontWeight`) and an optional `style`
(`"normal"` or `"italic"`). `src` SHALL be a relative path with `/` separators. A
descriptor whose `src` is empty, absolute, or contains a `..` segment SHALL fail to
decode.

#### Scenario: Minimal descriptor
- **WHEN** a descriptor `{ "family": "Inter", "src": "fonts/Inter-Regular.ttf" }` is decoded
- **THEN** it decodes with family `Inter`, that path, and no weight or style override

#### Scenario: Weight and style override
- **WHEN** a descriptor has `"weight": "bold", "style": "italic"`
- **THEN** it decodes with weight 700 and the italic style

#### Scenario: Path outside the bundle
- **WHEN** a descriptor has `"src": "../secrets/font.ttf"` or `"src": "/usr/share/fonts/a.ttf"`
- **THEN** decoding fails

#### Scenario: Empty family
- **WHEN** a descriptor has `"family": ""`
- **THEN** decoding fails
