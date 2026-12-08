# Spec Delta

## MODIFIED Requirements

### Requirement: Text style properties

The text style properties SHALL be `color`, `fontSize`, `fontFamily`, `fontWeight`,
`fontStyle`, `lineHeight`, `letterSpacing` and `lang` (per span), and `textAlign` and
`direction` (per paragraph).

#### Scenario: Weight on a span
- **WHEN** a nested `text` has `fontWeight: "bold"`
- **THEN** only the characters inside that nested `text` are shaped with weight 700

#### Scenario: Language on a span
- **WHEN** a nested `text` has `lang: "ja"`
- **THEN** only the characters inside that nested `text` are shaped and resolved as Japanese

### Requirement: Text style inheritance

Each span property SHALL resolve to the nearest value set on the span's own `text` node or
its ancestors (of any kind). When no ancestor sets it, it SHALL use the default: `color`
`#000000`, `fontSize` 16, `fontFamily` `system-ui`, `fontWeight` 400, `fontStyle`
`normal`, the font's natural line height, `letterSpacing` 0, and no language.
`direction` SHALL resolve the same way from the paragraph root and its ancestors, with
the default `auto`.

#### Scenario: Color from the button
- **WHEN** a `box` with no text styles contains `<text style={{ color: "#ffffff" }}>Increment</text>`
- **THEN** `Increment` is drawn white

#### Scenario: Nothing set
- **WHEN** a paragraph and all its ancestors set no text style
- **THEN** it is shaped at 16 px, weight 400, in the default family, and drawn black

#### Scenario: Direction from a container
- **WHEN** a `box` with `direction: "rtl"` contains a paragraph that sets no direction
- **THEN** the paragraph's base direction is right-to-left

### Requirement: Paragraph alignment

`textAlign` SHALL be read from the paragraph root only and SHALL accept `start` (default),
`end`, `left`, `right` and `center`. Lines SHALL be aligned within the paragraph's
content width. `start` and `end` SHALL follow the paragraph's resolved base direction;
`left` and `right` SHALL NOT.

#### Scenario: Centered title
- **WHEN** a paragraph root that is 300 px wide has `textAlign: "center"` and a 100 px line
- **THEN** the line starts 100 px from the content box's left edge

#### Scenario: Start in a right-to-left paragraph
- **WHEN** a paragraph root that is 300 px wide has `direction: "rtl"`, `textAlign: "start"` and a 100 px line
- **THEN** the line ends at the content box's right edge

#### Scenario: Left stays left
- **WHEN** a paragraph root has `direction: "rtl"` and `textAlign: "left"`
- **THEN** its lines start at the content box's left edge

### Requirement: Font resolution

`fontFamily` SHALL be a comma-separated list of family names and generic families
(`system-ui`, `sans-serif`, `serif`, `monospace`, `emoji`), tried in order, followed by an
implicit `emoji`. Characters that no listed font can render SHALL fall back to an
installed system font that supports the character's script, preferring fonts for the
span's `lang` when one is set.

#### Scenario: Unknown family
- **WHEN** a span has `fontFamily: "NotInstalled, monospace"`
- **THEN** it is shaped with the system monospace font

#### Scenario: Missing glyphs
- **WHEN** the content includes a character that the chosen family lacks but another installed font has
- **THEN** that character is shaped with the other font

#### Scenario: Arabic in a Latin family
- **WHEN** a span with `fontFamily: "monospace"` contains Arabic text and an installed font covers Arabic
- **THEN** the Arabic characters are shaped with that font, with contextual letter forms joined

## ADDED Requirements

### Requirement: Base direction

A paragraph's base direction SHALL be left-to-right for `direction: "ltr"`,
right-to-left for `"rtl"`, and for `"auto"` the direction of its first strong
character, or left-to-right when it has none.

#### Scenario: Auto with Hebrew first
- **WHEN** a paragraph with `direction: "auto"` reads `שלום world`
- **THEN** its base direction is right-to-left

#### Scenario: Explicit direction wins
- **WHEN** a paragraph with `direction: "ltr"` reads `שלום world`
- **THEN** its base direction is left-to-right

### Requirement: Bidirectional reordering

Within each line, runs of mixed direction SHALL be displayed in the visual order given by
the Unicode Bidirectional Algorithm for the paragraph's base direction. Line breaking
SHALL use logical order.

#### Scenario: Hebrew word in an English sentence
- **WHEN** a left-to-right paragraph reads `say שלום now`
- **THEN** `say` is drawn leftmost, the Hebrew word is drawn right-to-left in the middle, and `now` is drawn rightmost

#### Scenario: Numbers in Arabic text
- **WHEN** a right-to-left paragraph contains `123` between Arabic words
- **THEN** the digits keep left-to-right order inside the right-to-left line

### Requirement: Emoji clusters

Emoji sequences (ZWJ sequences, skin-tone modifiers, regional-indicator flags, keycaps,
and characters followed by `U+FE0F`) SHALL be shaped as single clusters, using a font
that supports them when one is installed. A line SHALL never break inside such a
sequence.

#### Scenario: Family emoji
- **WHEN** a paragraph contains `👩‍👩‍👧` and a color emoji font is installed
- **THEN** it is shaped as one cluster with one glyph from the emoji font

#### Scenario: Emoji in a Latin family
- **WHEN** a span with `fontFamily: "Inter"` contains `👍🏽`
- **THEN** the emoji is shaped with the installed emoji font, not with notdef glyphs from `Inter`

### Requirement: Language-specific glyphs

When a span sets `lang`, font fallback and shaping SHALL use that language, so characters
shared by several languages (such as unified Han ideographs) use that language's
preferred installed font and forms.

#### Scenario: Japanese and Chinese forms
- **WHEN** the same Han text is shown once with `lang: "ja"` and once with `lang: "zh-Hans"`, and fonts for both are installed
- **THEN** each is shaped with the font that the system prefers for that language

### Requirement: CJK line breaking

Lines SHALL be allowed to break between ideographs, kana and Hangul syllables that have
no space between them, except where the Unicode line-breaking rules forbid it, such as
before closing punctuation.

#### Scenario: Japanese sentence in a narrow box
- **WHEN** a paragraph of Japanese with no spaces gets less width than its max-content width
- **THEN** it wraps between characters onto several lines, and no line starts with `。` or `」`
