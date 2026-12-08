# text Specification

## Purpose

Turns the string content of the scene tree into shaped, styled paragraphs. It defines what
belongs to a paragraph, how text styles resolve, how fonts are chosen, and how lines break
and align. Layout and rendering consume the result.

## Requirements

### Requirement: Paragraph roots

A `text` node whose parent is not a `text` node SHALL be a paragraph root. Its content
SHALL be the concatenation, in tree order, of every `rawText` descendant, including the
runs inside nested `text` nodes.

#### Scenario: Interpolated label
- **WHEN** `<text>Clicks: {count}</text>` renders with count 3
- **THEN** there is one paragraph whose content is `Clicks: 3`

#### Scenario: Nested span
- **WHEN** `<text>Hello <text>world</text>!</text>` renders
- **THEN** there is one paragraph, rooted at the outer `text`, whose content is `Hello world!`

### Requirement: Bare runs form their own paragraph

A `rawText` node that has no `text` ancestor SHALL form a paragraph on its own, so text
placed directly in a `box` is still shaped and rendered.

#### Scenario: String inside a box
- **WHEN** a `box` has the string child `"Hi"`
- **THEN** `Hi` is rendered as a single-run paragraph, and the renderer's warning about unwrapped text is still logged

### Requirement: Content updates

A paragraph's content SHALL reflect every `setText`, `appendChild`, `insertBefore` and
`removeChild` affecting its runs or nested `text` nodes, from the next layout onward.

#### Scenario: Counter update
- **WHEN** `setText` changes a run from `3` to `4`
- **THEN** the next frame shows `Clicks: 4`

### Requirement: Whitespace and line feeds

Paragraph content SHALL keep whitespace exactly as given (no collapsing), and a line feed
(`\n`) SHALL force a line break.

#### Scenario: Trailing space between runs
- **WHEN** the runs are `"Clicks: "` and `"3"`
- **THEN** a space separates `Clicks:` from `3`

#### Scenario: Explicit line break
- **WHEN** the content is `"one\ntwo"`
- **THEN** `two` is laid out on a second line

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

### Requirement: Missing fonts do not fail

When no installed font can render some content, layout and rendering SHALL continue
without error. That content SHALL still occupy the space that shaping assigns to it (for
example, notdef glyph advances).

#### Scenario: Machine without fonts
- **WHEN** the runtime runs on a machine with no system fonts
- **THEN** no error is raised and the rest of the UI is laid out and painted

### Requirement: Line breaking

A paragraph SHALL wrap at Unicode line-break opportunities so that no line exceeds the
available width. A word wider than the available width SHALL overflow on its own line
instead of being split.

#### Scenario: Narrow container
- **WHEN** a paragraph `"hello world"` gets less width than the whole string but more than `hello `
- **THEN** it is laid out on two lines, `hello` and `world`

#### Scenario: Long word
- **WHEN** a single word is wider than the available width
- **THEN** it stays whole on one line and overflows the paragraph box

### Requirement: Shaping is reused across widths

A paragraph SHALL be re-shaped only when its content or one of its text style properties
changes. A change in available width alone SHALL only re-break and re-align its lines.

#### Scenario: Window resize
- **WHEN** the window is resized and no text or text style changed
- **THEN** no paragraph is re-shaped, and lines are re-broken for the new widths

### Requirement: Hidden inline text

A nested `text` with `display: "none"` inside a paragraph SHALL contribute none of its
runs, or its nested texts' runs, to the paragraph. Showing it again SHALL rebuild the
paragraph with them.

#### Scenario: Hidden span
- **WHEN** a paragraph has the runs `"Hello "`, a nested text `"cruel "` with `display: "none"`, and `"world"`
- **THEN** the paragraph's text is `"Hello world"`

### Requirement: Registered fonts

A family registered through a font face descriptor SHALL be resolvable by its name in
`fontFamily`, and SHALL win over an installed system family with the same name. When a
family has several registered faces, the face closest to the span's weight and style
SHALL be used. Registered fonts SHALL work on machines with no system fonts.

#### Scenario: Brand font
- **WHEN** `Inter` is registered and a span has `fontFamily: "Inter, sans-serif"`
- **THEN** the span is shaped with the registered `Inter` file

#### Scenario: Regular and bold faces
- **WHEN** `Inter` is registered twice, with weight 400 and with weight 700, and a span has `fontWeight: "bold"`
- **THEN** the span is shaped with the weight-700 file

#### Scenario: No system fonts
- **WHEN** the runtime has no system fonts and a paragraph names a registered family
- **THEN** the paragraph is shaped with real glyphs from that font

### Requirement: Registration re-shapes text

Registering a font SHALL re-shape every paragraph of every window on the next layout,
so paragraphs shaped earlier with a fallback font switch to the registered font.

#### Scenario: Font registered after the first frame
- **WHEN** a paragraph with `fontFamily: "Inter, sans-serif"` was laid out with the fallback font and then `Inter` is registered
- **THEN** the next layout re-shapes it with `Inter` and re-measures its box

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
