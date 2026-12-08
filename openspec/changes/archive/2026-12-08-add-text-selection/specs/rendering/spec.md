# Spec Delta

## MODIFIED Requirements

### Requirement: Paint order within a node

A node SHALL paint, from bottom to top: its outer shadows, `backgroundColor`,
`backgroundImage`, its inset shadows, its border, then its children, or, for a paragraph
root, its selection highlight, its glyphs and its caret. Among shadows of the same kind,
the first one in the list SHALL be on top.

#### Scenario: Shadow layering
- **WHEN** a box has `boxShadow: ["0 0 0 4px #f00", "0 0 0 8px #00f"]`
- **THEN** a 4px red ring is drawn over the inner part of an 8px blue ring

#### Scenario: Inset shadow under the border
- **WHEN** a box has a `borderColor`, a `borderWidth` and an inset shadow
- **THEN** the border is drawn over the shadow, and the node's children over both

### Requirement: Incremental scene encoding

Painting SHALL re-encode a node's own drawing (shadows, backgrounds, border and a
paragraph's highlight, glyphs and caret) only when it may have changed: on the node's
first paint, or after a change to its props, its size, its paragraph's text or line
breaks, the props of an inline span in its paragraph, the `color`, `selectionColor` or
`caretColor` it inherits, or its paragraph's selection. The tree SHALL count these
encodings and report the total.

#### Scenario: Nothing changed
- **WHEN** a tree is painted twice with no batch, layout change or scroll in between
- **THEN** the second paint encodes no node

#### Scenario: One box changes color
- **WHEN** a batch changes only the `backgroundColor` of one box in a tree of 100 boxes and the tree is painted again
- **THEN** exactly one node is encoded

#### Scenario: Text changes
- **WHEN** a `setText` changes the text of a raw text node inside a paragraph
- **THEN** the next paint encodes the paragraph root and no other node whose size is unchanged

#### Scenario: Inherited color changes
- **WHEN** a box's `color` changes and it contains a paragraph that does not set its own `color`
- **THEN** the next paint encodes the paragraph root

#### Scenario: Selection moves
- **WHEN** a drag changes the selection of one paragraph in a tree of 100 nodes and the tree is painted again
- **THEN** exactly one node, that paragraph's root, is encoded

#### Scenario: Inherited selection color changes
- **WHEN** a box's `selectionColor` changes and it contains a selected paragraph that does not set its own
- **THEN** the next paint encodes the paragraph root

### Requirement: Incremental output matches a full repaint

After any sequence of batches, layouts, scrolls, selection changes and paints, the scene
a tree produces SHALL be identical to the scene produced by painting a new tree that has
the same nodes, props, text, layout, scroll offsets and selection.

#### Scenario: After many updates
- **WHEN** a tree receives updates, insertions, removals, text changes, scrolls and selection changes, and is painted after each step
- **THEN** its scene encodes the same draws, paths and transforms as a freshly built tree in the same state

## ADDED Requirements

### Requirement: Selection highlight

A non-collapsed selection SHALL be painted as one rectangle per line fragment it covers,
in the paragraph root's resolved `selectionColor` (inherited, default `#3390ff66`), after
the paragraph root's background and border and before its glyphs. In mixed-direction
lines, it SHALL cover the visual fragments of the selected range.

#### Scenario: Two-line selection
- **WHEN** a selection starts in the middle of line 1 and ends in the middle of line 2
- **THEN** two highlight rectangles are drawn, one per line, under the glyphs

#### Scenario: Custom color
- **WHEN** the paragraph root has `selectionColor: "#ffcc0080"`
- **THEN** the highlight is drawn in that color

#### Scenario: Selection across a direction change
- **WHEN** a left-to-right paragraph reads `say שלום now` and offsets 2 to 6 are selected (`y`, a space and the first two Hebrew letters)
- **THEN** the highlight covers `y` and the space on the left, and the two Hebrew letters at the right end of the Hebrew word, as separate rectangles

### Requirement: Caret

A collapsed selection in a paragraph whose resolved `caretColor` is set SHALL be painted
as a 1 logical pixel wide bar, as tall as its line, at the caret position, in that
color, after the glyphs. Without a `caretColor`, a collapsed selection SHALL paint
nothing.

#### Scenario: Caret after a click
- **WHEN** the user presses inside a selectable paragraph whose root has `caretColor: "#000000"`
- **THEN** a black 1 px bar is drawn at the pressed position

#### Scenario: Read-only label
- **WHEN** the user presses inside a selectable paragraph with no `caretColor`
- **THEN** no caret is drawn
