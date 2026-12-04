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

A paragraph root (see the `text` capability) SHALL be a single layout leaf. Its runs and
nested `text` nodes SHALL NOT take part in flex layout; their content flows inline inside
the paragraph.

#### Scenario: Interpolated text
- **WHEN** `<text>Clicks: {count}</text>` produces the runs `"Clicks: "` and `"3"`
- **THEN** both runs are on the same line, the second starting where the first ends

#### Scenario: Flex styles on a nested text
- **WHEN** a nested `text` inside a paragraph has `padding` or `flexDirection`
- **THEN** those layout styles have no effect on the paragraph's layout

### Requirement: Style translation

Protocol style properties SHALL map to Taffy: sizes and min sizes as length, percent or
auto; `padding`, `margin` and `gap` as lengths; `borderWidth` as a border on all edges;
`alignItems` and `justifyContent` as the matching alignment; `overflow: "hidden"` as
hidden overflow on both axes, which makes a flex item's automatic minimum size 0.

#### Scenario: Padding and gap
- **WHEN** a row box has `padding: 10` and `gap: 5`, and its first child is 50x20
- **THEN** that child is at (10, 10) and the next child starts at x = 65

#### Scenario: Hidden overflow lets a flex item shrink below its content
- **WHEN** a 100px-wide row holds an item with `flexShrink: 1` and `overflow: "hidden"` whose only child is 300px wide
- **THEN** the item is laid out 100px wide, while the same item with visible overflow stays at least 300px wide

### Requirement: Root fills the viewport

The root container SHALL always be sized to the window's logical viewport.

#### Scenario: Window resize
- **WHEN** the window's logical size becomes 400x300
- **THEN** the root's rect is (0, 0, 400, 300) after the next layout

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

### Requirement: Shaped text measurement

A paragraph's size SHALL be its shaped size: width is the widest line after line breaking
at the available width, and height is the sum of its line heights. Padding and border on
the paragraph root SHALL be added around it.

#### Scenario: Unconstrained label
- **WHEN** a single-line paragraph has unlimited available width
- **THEN** its width equals the advance width of its shaped glyphs and its height equals one line height

#### Scenario: Padded paragraph
- **WHEN** a paragraph root has `padding: 8` and its shaped text is 100 × 20
- **THEN** its layout box is 116 × 36

### Requirement: Intrinsic text widths

When Taffy asks for a paragraph's min-content width, the answer SHALL be the width of its
widest unbreakable segment. When it asks for the max-content width, the answer SHALL be
the width with no soft wrapping.

#### Scenario: Shrink-to-fit row
- **WHEN** a paragraph sits in a row whose remaining width is below its max-content width
- **THEN** it wraps, and it never becomes narrower than its min-content width

### Requirement: Text relayout triggers

A change in a paragraph's content or text style SHALL mark its layout dirty, including
inherited text style changes on an ancestor. Layout SHALL then run on the next frame.

#### Scenario: Ancestor font size change
- **WHEN** an ancestor `box` changes `fontSize` from 14 to 20
- **THEN** every paragraph inheriting it is re-measured on the next layout

### Requirement: Hidden nodes take no space

A node with `display: "none"` SHALL be removed from layout together with its whole
subtree: it SHALL take no space, SHALL NOT affect its siblings' positions, and neither it
nor any descendant SHALL have a rect. Setting `display` back SHALL restore its layout on
the next layout pass.

#### Scenario: Hidden sibling
- **WHEN** a column holds three 20px-tall boxes and the middle one has `display: "none"`
- **THEN** the third box is placed directly below the first, at y = 20, and the middle box and its children have no rect

#### Scenario: Shown again
- **WHEN** that middle box's `display` is removed with `updateProps`
- **THEN** after the next layout it has a rect again and the third box moves back to y = 40
