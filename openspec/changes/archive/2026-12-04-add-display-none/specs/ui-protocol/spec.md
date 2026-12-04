# Spec Delta

## ADDED Requirements

### Requirement: Display values

The style SHALL support a `display` property that accepts `"flex"`, the default, and
`"none"`. Values the protocol does not define SHALL fail decoding like other invalid enum
values.

#### Scenario: Hidden node
- **WHEN** a style has `"display": "none"`
- **THEN** it decodes to the hidden display value, and serializing it back produces `"display":"none"`

#### Scenario: Unsupported value
- **WHEN** a style has `"display": "inline"`
- **THEN** decoding fails
