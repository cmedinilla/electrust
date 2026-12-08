# Spec Delta

## MODIFIED Requirements

### Requirement: GPU presentation

The renderer SHALL use Vello with area antialiasing to render the scene into an
intermediate texture, clear it to the background color `#f4f5f7`, blit the result to the
current swapchain texture and present it, with vsync.

#### Scenario: Frame rendered
- **WHEN** the window receives a redraw request
- **THEN** layout is brought up to date, the scene is rebuilt with only the changed nodes re-encoded, and one frame is presented

## ADDED Requirements

### Requirement: Incremental scene encoding

Painting SHALL re-encode a node's own drawing (shadows, backgrounds, border and a
paragraph's glyphs) only when it may have changed: on the node's first paint, or after
a change to its props, its size, its paragraph's text or line breaks, the props of an
inline span in its paragraph, or the `color` it inherits. The tree SHALL count these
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

### Requirement: Moves do not re-encode

A node whose position changes without a change to its size or its drawing inputs SHALL
NOT be re-encoded. This covers scrolling, layout shifts that keep its size, `zIndex`
reordering and a change of the window's scale factor.

#### Scenario: Scrolling a list
- **WHEN** a scroll container with 50 rows is scrolled and the tree is painted again
- **THEN** no node is encoded, and the rows are drawn at their new positions

#### Scenario: Sibling pushed down
- **WHEN** a box above a sibling grows taller and the tree is laid out and painted again
- **THEN** the box that grew is encoded and the sibling, which only moved, is not

#### Scenario: Moving to a HiDPI display
- **WHEN** a tree painted at scale factor 1 is painted again at scale factor 2
- **THEN** no node is encoded, and every node covers twice as many physical pixels

### Requirement: Incremental output matches a full repaint

After any sequence of batches, layouts, scrolls and paints, the scene a tree produces
SHALL be identical to the scene produced by painting a new tree that has the same nodes,
props, text, layout and scroll offsets.

#### Scenario: After many updates
- **WHEN** a tree receives updates, insertions, removals, text changes and scrolls, and is painted after each step
- **THEN** its scene encodes the same draws, paths and transforms as a freshly built tree in the same state

### Requirement: Removed nodes release their drawing

When a subtree is removed, the cached drawing of every node in it SHALL be released.

#### Scenario: Removing a list
- **WHEN** a box with 20 painted children is removed and the tree is painted again
- **THEN** the tree no longer holds cached drawing for any of those 21 nodes
