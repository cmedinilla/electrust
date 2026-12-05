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
`fontStyle`, `lineHeight` and `letterSpacing` (per span), and `textAlign` (per
paragraph).

#### Scenario: Weight on a span
- **WHEN** a nested `text` has `fontWeight: "bold"`
- **THEN** only the characters inside that nested `text` are shaped with weight 700

### Requirement: Text style inheritance

Each span property SHALL resolve to the nearest value set on the span's own `text` node or
its ancestors (of any kind). When no ancestor sets it, it SHALL use the default: `color`
`#000000`, `fontSize` 16, `fontFamily` `system-ui`, `fontWeight` 400, `fontStyle`
`normal`, the font's natural line height, and `letterSpacing` 0.

#### Scenario: Color from the button
- **WHEN** a `box` with no text styles contains `<text style={{ color: "#ffffff" }}>Increment</text>`
- **THEN** `Increment` is drawn white

#### Scenario: Nothing set
- **WHEN** a paragraph and all its ancestors set no text style
- **THEN** it is shaped at 16 px, weight 400, in the default family, and drawn black

### Requirement: Paragraph alignment

`textAlign` SHALL be read from the paragraph root only and SHALL accept `start` (default),
`end`, `left`, `right` and `center`. Lines SHALL be aligned within the paragraph's
content width.

#### Scenario: Centered title
- **WHEN** a paragraph root that is 300 px wide has `textAlign: "center"` and a 100 px line
- **THEN** the line starts 100 px from the content box's left edge

### Requirement: Font resolution

`fontFamily` SHALL be a comma-separated list of family names and generic families
(`system-ui`, `sans-serif`, `serif`, `monospace`), tried in order. Characters that no
listed font can render SHALL fall back to another installed system font.

#### Scenario: Unknown family
- **WHEN** a span has `fontFamily: "NotInstalled, monospace"`
- **THEN** it is shaped with the system monospace font

#### Scenario: Missing glyphs
- **WHEN** the content includes a character that the chosen family lacks but another installed font has
- **THEN** that character is shaped with the other font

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
