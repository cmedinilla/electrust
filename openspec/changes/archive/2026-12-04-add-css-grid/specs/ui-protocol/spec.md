# Spec Delta

## MODIFIED Requirements

### Requirement: Display values

The style SHALL support a `display` property that accepts `"flex"`, the default,
`"grid"` and `"none"`. Values the protocol does not define SHALL fail decoding like other
invalid enum values.

#### Scenario: Hidden node
- **WHEN** a style has `"display": "none"`
- **THEN** it decodes to the hidden display value, and serializing it back produces `"display":"none"`

#### Scenario: Grid node
- **WHEN** a style has `"display": "grid"`
- **THEN** it decodes to the grid display value, and serializing it back produces `"display":"grid"`

#### Scenario: Unsupported value
- **WHEN** a style has `"display": "inline"`
- **THEN** decoding fails

## ADDED Requirements

### Requirement: Grid style properties

The style SHALL support `gridTemplateColumns`, `gridTemplateRows` and `gridAutoRows`
(arrays of grid tracks), `gridColumn` and `gridRow` (grid placements), and `rowGap` and
`columnGap` (numbers in logical px).

#### Scenario: Grid container
- **WHEN** a style has `"display": "grid", "gridTemplateColumns": [200, "1fr", "1fr"], "columnGap": 8`
- **THEN** it decodes to a grid with three column tracks and a column gap of 8

#### Scenario: Placement
- **WHEN** a style has `"gridColumn": { "start": 1, "span": 2 }, "gridRow": 3`
- **THEN** it decodes to a column placement starting at line 1 spanning 2 tracks, and a row placement starting at line 3

### Requirement: Grid track values

A grid track SHALL be a number (logical px), a percentage string (`"25%"`), a flex
fraction string (`"1fr"`, `"0.5fr"`), `"auto"`, `"min-content"`, `"max-content"`, or an
object `{ "min": <track>, "max": <track> }` meaning `minmax(min, max)`. A flex fraction
SHALL NOT be used as a `min`. Any other value SHALL fail decoding.

#### Scenario: Minmax track
- **WHEN** a track is `{ "min": 100, "max": "1fr" }`
- **THEN** it decodes to a track at least 100px wide that takes one share of the free space

#### Scenario: Invalid tracks
- **WHEN** a track is `"repeat(3, 1fr)"`, `"-1fr"` or `{ "min": "1fr", "max": 100 }`
- **THEN** decoding fails

### Requirement: Grid placement values

A grid placement SHALL be either a positive or negative integer line number, meaning the
start line, or an object with optional integer `start` and `end` lines and an optional
positive integer `span`. Line `0`, `span: 0` and lines or spans beyond 16 bits SHALL fail
decoding.

#### Scenario: Negative line
- **WHEN** a placement is `{ "start": 1, "end": -1 }`
- **THEN** it decodes to an item spanning from the first to the last explicit line
