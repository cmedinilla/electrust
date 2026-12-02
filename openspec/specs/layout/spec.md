# layout Specification

## Purpose

Computes the position and size of every node with Taffy (Flexbox), translating protocol
styles into Taffy styles and producing absolute rectangles in window coordinates.
Implemented in `crates/ui-engine/src/layout.rs`, `text.rs` and `scene_tree.rs`.

## Requirements

### Requirement: React Native-style defaults

Every node SHALL use flex layout with `flexDirection: column`, `flexGrow: 0` and
`flexShrink: 0` unless its style says otherwise. Unset sizes SHALL be `auto`.

#### Scenario: Unstyled children stack vertically
- **WHEN** a box contains two boxes without styles
- **THEN** the second child is placed below the first

### Requirement: Inline text runs

A `text` node SHALL lay out its children in a wrapping row by default, so the string
runs of one `<text>` element flow inline.

#### Scenario: Interpolated text
- **WHEN** `<text>Clicks: {count}</text>` produces the runs `"Clicks: "` and `"3"`
- **THEN** both runs are on the same line, the second starting where the first ends

### Requirement: Style translation

Protocol style properties SHALL map to Taffy: sizes and min sizes as length, percent or
auto; `padding`, `margin` and `gap` as lengths; `borderWidth` as a border on all edges;
`alignItems` and `justifyContent` as the matching alignment.

#### Scenario: Padding and gap
- **WHEN** a row box has `padding: 10` and `gap: 5`, and its first child is 50x20
- **THEN** that child is at (10, 10) and the next child starts at x = 65

### Requirement: Root fills the viewport

The root container SHALL always be sized to the window's logical viewport.

#### Scenario: Window resize
- **WHEN** the window's logical size becomes 400x300
- **THEN** the root's rect is (0, 0, 400, 300) after the next layout

### Requirement: Approximate text measurement

Until real text shaping exists, a `rawText` node SHALL be measured with an average glyph
advance of `0.55 × fontSize` and a line height of `1.25 × fontSize`, wrapping onto more
lines when a definite maximum width is smaller than the natural width.

#### Scenario: Single line
- **WHEN** a run of 10 characters at font size 16 has no width constraint
- **THEN** it measures 88 × 20

### Requirement: Inherited font size

A `rawText` node SHALL use the nearest `fontSize` found on itself or its ancestors, or
16 when none is set. The inherited size SHALL be re-resolved before each layout.

#### Scenario: Font size from the text element
- **WHEN** a run is inside `<text style={{ fontSize: 22 }}>`
- **THEN** it is measured at size 22

### Requirement: Absolute rectangles

After layout, every attached node SHALL have an absolute rectangle (x, y, width, height)
in logical window pixels, computed by accumulating Taffy's parent-relative positions.

#### Scenario: Nested offset
- **WHEN** a child is at (5, 5) inside a parent at (10, 10)
- **THEN** the child's absolute rect starts at (15, 15)

### Requirement: Layout only when needed

Layout SHALL run only when a batch was applied since the last layout or the viewport
changed. The call SHALL report whether layout ran.

#### Scenario: Nothing changed
- **WHEN** layout is requested twice with the same viewport and no batches in between
- **THEN** the second call reports that no layout ran
