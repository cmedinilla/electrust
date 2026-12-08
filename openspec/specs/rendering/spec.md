# rendering Specification

## Purpose

Turns the laid-out scene tree into pixels: it encodes a Vello scene on the CPU and
renders it with WGPU into the window's swapchain. Implemented in
`crates/ui-engine/src/paint.rs` and `crates/app-shell/src/gpu.rs`.

## Requirements

### Requirement: Paint order

Each parent SHALL be painted before its children. Siblings SHALL be painted in
ascending `zIndex` order, and siblings with equal `zIndex` (0 by default) in tree order,
so later nodes appear on top. `zIndex` SHALL only order a node among its siblings: a
node and its subtree are always painted together, between its siblings.

#### Scenario: Child over parent background
- **WHEN** a box with a background contains a child box with another background
- **THEN** the child's color is drawn over the parent's

#### Scenario: Raised sibling
- **WHEN** a parent has the children A (`zIndex: 1`) and B (no `zIndex`) that overlap
- **THEN** A is drawn over B even though B comes later in the tree

#### Scenario: zIndex does not escape the parent
- **WHEN** a child with `zIndex: 100` is inside box P, and P's later sibling Q overlaps it
- **THEN** Q is drawn over the child, because the child is painted as part of P

### Requirement: Box painting

A `box` or `text` node with a non-empty rect SHALL fill its rect with `backgroundColor`
when set and then with `backgroundImage` when set, both bounded by the node's corner
radii. When both `borderWidth` (> 0) and `borderColor` are set, it SHALL stroke a border
that stays inside the node's rect, follows the same corners and is painted with the color
or gradient given by `borderColor`.

#### Scenario: Rounded button
- **WHEN** a box has `backgroundColor: "#3b5bdb"` and `borderRadius: 8`
- **THEN** a rounded rectangle with radius 8 is filled with that color

#### Scenario: Per-corner radii
- **WHEN** a 100x40 box has a background and `borderRadius: { topLeft: 12, topRight: 12 }`
- **THEN** its top corners are rounded with radius 12 and its bottom corners are square

#### Scenario: Gradient over a color
- **WHEN** a box has `backgroundColor: "#ffffff"` and `backgroundImage: "linear-gradient(#0000, #000)"`
- **THEN** the top of the box is white and it darkens to black at the bottom

#### Scenario: Gradient border
- **WHEN** a box has `borderWidth: 2` and `borderColor: "linear-gradient(90deg, #f00, #00f)"`
- **THEN** its border goes from red on the left to blue on the right

#### Scenario: Zero-size node
- **WHEN** a node's width or height is 0
- **THEN** nothing is drawn for it

### Requirement: Opacity

A node's `opacity` (default 1, clamped to [0, 1]) SHALL apply to the node and its whole
subtree as a group: the subtree is composited at full alpha and then blended once with
that opacity. Nested translucent nodes SHALL nest groups, so their opacities multiply.
Colors inside a group SHALL be drawn at their own alpha. A node with opacity 0 SHALL draw
nothing, nor SHALL any of its descendants.

#### Scenario: Nested opacity
- **WHEN** a parent has opacity 0.5 and its child has opacity 0.5
- **THEN** the child's colors appear at 25% of their alpha over what is behind the parent

#### Scenario: Overlapping content in a faded group
- **WHEN** a box with opacity 0.5 and an opaque white background contains an opaque red child box
- **THEN** inside the child's rect the result is red blended at 50% over what is behind the parent, with no white showing through

#### Scenario: Opaque colors stay opaque inside the group
- **WHEN** a node with opacity 0.5 has a background color with alpha 255
- **THEN** that background is drawn at alpha 255 within the group, and the group is faded as a whole

#### Scenario: Fully transparent subtree
- **WHEN** a node has opacity 0, as when Suspense hides it
- **THEN** neither it nor any descendant is drawn, and it remains in the tree for layout and hit-testing

#### Scenario: Opaque node
- **WHEN** a node has no `opacity` or `opacity: 1`
- **THEN** it and its subtree are painted without an extra group

### Requirement: HiDPI scaling

Layout SHALL be in logical pixels, and painting SHALL scale by the window's scale factor
to physical pixels.

#### Scenario: Retina display
- **WHEN** the scale factor is 2
- **THEN** a 100-logical-pixel box covers 200 physical pixels

### Requirement: GPU presentation

The renderer SHALL use Vello with area antialiasing to render the scene into an
intermediate texture, clear it to the background color `#f4f5f7`, blit the result to the
current swapchain texture and present it, with vsync.

#### Scenario: Frame rendered
- **WHEN** the window receives a redraw request
- **THEN** layout is brought up to date, the scene is rebuilt with only the changed nodes re-encoded, and one frame is presented

### Requirement: Surface error handling

When acquiring a frame times out or the window is occluded, the frame SHALL be skipped.
When the surface is outdated or lost, it SHALL be reconfigured and the frame skipped. A
validation error SHALL be reported as a fatal error.

#### Scenario: Minimized window
- **WHEN** the window is occluded during a redraw
- **THEN** no frame is presented and no error is raised

### Requirement: Resizing

Resizing the window SHALL resize the surface (ignoring zero sizes) and request a redraw.

#### Scenario: Drag to resize
- **WHEN** the user resizes the window
- **THEN** the surface matches the new physical size and the UI is laid out again

### Requirement: Glyph rendering

Every paragraph SHALL draw its shaped glyphs inside the content box of its paragraph root
(inside padding and border), in each span's resolved `color`. Glyph outlines SHALL be
rendered at the window's physical resolution, not scaled up from a logical-pixel bitmap.

#### Scenario: Readable button label
- **WHEN** the demo app is shown
- **THEN** the buttons show the words "Reset" and "Increment" in white, and the card shows "Electrust counter" and "Clicks: 0"

#### Scenario: Retina sharpness
- **WHEN** the scale factor is 2
- **THEN** glyph edges are antialiased at physical-pixel resolution

### Requirement: Text paint order

A paragraph's glyphs SHALL be drawn after the paragraph root's background and border, and
before the following siblings.

#### Scenario: Label on a colored box
- **WHEN** a `text` with a `backgroundColor` contains text
- **THEN** the glyphs appear on top of the background

### Requirement: Text opacity

A paragraph's glyphs SHALL be faded by the groups of the paragraph root and its
ancestors, like any box. Inside a paragraph, the glyphs of an inline `text` span SHALL
additionally have their color's alpha multiplied by the opacity of that span and of every
inline span between it and the paragraph root.

#### Scenario: Faded label
- **WHEN** a paragraph's parent `box` has `opacity: 0.5`
- **THEN** the paragraph's glyphs are drawn at their own alpha inside the parent's group, which is blended at 50%

#### Scenario: Faded inline span
- **WHEN** a paragraph contains an inline `text` span with `opacity: 0.5`
- **THEN** that span's glyphs are drawn at half of their color's alpha and the rest of the paragraph at full alpha

### Requirement: Overflow clipping

A node with `overflow: "hidden"` SHALL clip everything its descendants draw, and a
paragraph root its own glyphs, to its padding box: its rect inset by `borderWidth`. Each
corner of the clip SHALL be rounded with that corner's radius minus `borderWidth` (at
least 0). The node's own background and border SHALL NOT be clipped by it. Nested clips
SHALL intersect.

#### Scenario: Child larger than its parent
- **WHEN** a 100x100 box with `overflow: "hidden"` contains a 300x300 child with a background
- **THEN** the child's background is visible only inside the parent's 100x100 rect

#### Scenario: Rounded corners clip content
- **WHEN** a box with `overflow: "hidden"` and `borderRadius: 16` contains a child that fills it with a square background
- **THEN** the child's corners are cut along the parent's rounded corners

#### Scenario: Per-corner clip
- **WHEN** a box with `overflow: "hidden"` and `borderRadius: { topLeft: 16 }` contains a child that fills it with a square background
- **THEN** only the child's top-left corner is cut

#### Scenario: Border stays outside the clip
- **WHEN** a box with `overflow: "hidden"`, `borderWidth: 2` and `borderRadius: 8` contains a child that fills its border box
- **THEN** the child is clipped to the area inside the border, with corner radius 6, and the border is drawn in full

#### Scenario: Clipped text
- **WHEN** a `text` with a fixed width, `overflow: "hidden"` and a word longer than that width is painted
- **THEN** glyphs outside its padding box are not drawn

#### Scenario: Nested clips
- **WHEN** a clipping box contains a clipping box that is partly outside it, which contains a child
- **THEN** the child is visible only where both clipping boxes overlap

#### Scenario: Visible overflow
- **WHEN** a node has no `overflow` or `overflow: "visible"`
- **THEN** its children are drawn without a clip, including outside its rect

### Requirement: Clipping with opacity

A node with both `overflow: "hidden"` and 0 < `opacity` < 1 SHALL be faded as one group
that includes its outer shadows, background, border and clipped content. Its own
`overflow` SHALL NOT clip its outer shadows.

#### Scenario: Translucent clipping card
- **WHEN** a box with `overflow: "hidden"`, `opacity: 0.5` and a background contains an overflowing child
- **THEN** the box and the clipped part of the child are blended together at 50%, and nothing of the child appears outside the box

#### Scenario: Translucent clipping card with a shadow
- **WHEN** a box with `overflow: "hidden"`, `opacity: 0.5` and `boxShadow: "0 4px 8px #000"` is painted
- **THEN** its shadow is visible below the box, faded together with the box

### Requirement: Hidden nodes are not painted

A node with `display: "none"` SHALL draw nothing: no background, border, glyphs or
descendants.

#### Scenario: Hidden card
- **WHEN** a box with a background and children has `display: "none"`
- **THEN** none of its or its descendants' pixels are drawn

### Requirement: Scroll containers clip

A node with `overflow: "scroll"` SHALL clip, and fade with opacity, exactly like a node
with `overflow: "hidden"`. Its content SHALL be drawn at its scrolled position. No
scrollbars SHALL be drawn.

#### Scenario: Scrolled list
- **WHEN** a 100px-tall scroll container scrolled to (0, 150) holds ten 50px-tall rows
- **THEN** only rows 4 to 6 (the ones overlapping y = 150 to 250 in content space) are visible, inside the container's padding box

### Requirement: Corner radius fitting

Negative radii SHALL count as 0. When the radii of two adjacent corners add up to more
than the length of their shared side, every corner radius of the node SHALL be scaled
down by the same factor until all of them fit, as in CSS.

#### Scenario: Pill shape
- **WHEN** a 100x40 box has `borderRadius: 30`
- **THEN** every corner is drawn with radius 20, giving fully rounded ends

#### Scenario: Unequal radii keep their proportion
- **WHEN** a 100x100 box has `borderRadius: { topLeft: 150, topRight: 50 }`
- **THEN** the top-left corner is drawn with radius 75 and the top-right with 25

### Requirement: Outer shadows

For each shadow without `inset`, a node SHALL draw its border-box shape moved by the
offset and grown by `spread` on every side, blurred by a gaussian whose standard
deviation is half of `blur`, in the shadow color. With `blur` 0 the shadow SHALL have
the node's exact corner shape. It SHALL NOT be drawn inside the node's border box.

#### Scenario: Card shadow
- **WHEN** a white 200x100 box has `boxShadow: "0 4px 12px #00000040"`
- **THEN** a soft dark shadow is visible below the box and fades out within about 12px past its offset edges

#### Scenario: Shadow under a translucent background
- **WHEN** a box with `backgroundColor: "#ffffff80"` has `boxShadow: "0 0 0 8px #000"`
- **THEN** an 8px black ring surrounds the box, and no black shows through the box's translucent background

#### Scenario: Clipped by an ancestor
- **WHEN** a box with a shadow sits inside a parent with `overflow: "hidden"` that is only as large as the box
- **THEN** the part of the shadow outside the parent's padding box is not drawn

### Requirement: Inset shadows

For each shadow with `inset`, a node SHALL darken the inside of its padding box toward
its edges: the shadow color is drawn in the padding box everywhere outside the padding
box moved by the offset and shrunk by `spread`, with the edge of that shape blurred by a
gaussian whose standard deviation is half of `blur`.

#### Scenario: Inner ring
- **WHEN** a box without border has `boxShadow: "inset 0 0 0 1px #e3e6eb"`
- **THEN** a 1px ring of that color is drawn along the inside of its edges, following its corners

#### Scenario: Inner top shadow
- **WHEN** a box has `boxShadow: "inset 0 2px 4px #0004"`
- **THEN** a soft shadow appears along the inside of its top edge and nothing is drawn outside the box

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

### Requirement: Gradient geometry

Gradients SHALL be laid out in the node's border box. A linear gradient's line SHALL
pass through the box center at its angle, with a length that puts 0% and 100% on the
box's far corners, as in CSS. `to <corner>` SHALL angle the line so that its 50% line
joins the two other corners. Radial sizes and centers SHALL follow CSS.

#### Scenario: Horizontal gradient
- **WHEN** a 200x100 box has `backgroundImage: "linear-gradient(to right, #000, #fff)"`
- **THEN** its left edge is black, its right edge white and its horizontal middle a mid gray

#### Scenario: Corner gradient on a wide box
- **WHEN** a 200x100 box has `backgroundImage: "linear-gradient(to top right, #000, #fff)"`
- **THEN** the top-right corner is white, the bottom-left corner black, and the top-left and bottom-right corners have the same color

#### Scenario: Closest-side circle
- **WHEN** a 100x60 box has `backgroundImage: "radial-gradient(circle closest-side, #000, #fff)"`
- **THEN** the gradient is a circle of radius 30 around the box center, white beyond it

### Requirement: Gradient stops and color interpolation

A missing first stop position SHALL be 0%, a missing last one 100%, and missing middle
ones evenly spaced between their neighbors. A position lower than an earlier one SHALL be
raised to it. Colors SHALL be interpolated in sRGB with premultiplied alpha, and the end
colors SHALL extend past the first and last stops.

#### Scenario: Evenly spaced stops
- **WHEN** a gradient has the stops `#f00`, `#0f0` and `#00f` without positions
- **THEN** they are placed at 0%, 50% and 100%

#### Scenario: Hard edge
- **WHEN** a linear gradient has the stops `#f00 60%` and `#00f 40%`
- **THEN** the color changes from red to blue abruptly at 60%

#### Scenario: Fade to transparent
- **WHEN** a gradient goes from `#ff0000` to `#0000`
- **THEN** the middle is half-transparent red, not gray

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

After any sequence of batches, layouts, scrolls, selection changes and paints, the scene
a tree produces SHALL be identical to the scene produced by painting a new tree that has
the same nodes, props, text, layout, scroll offsets and selection.

#### Scenario: After many updates
- **WHEN** a tree receives updates, insertions, removals, text changes, scrolls and selection changes, and is painted after each step
- **THEN** its scene encodes the same draws, paths and transforms as a freshly built tree in the same state

### Requirement: Removed nodes release their drawing

When a subtree is removed, the cached drawing of every node in it SHALL be released.

#### Scenario: Removing a list
- **WHEN** a box with 20 painted children is removed and the tree is painted again
- **THEN** the tree no longer holds cached drawing for any of those 21 nodes

### Requirement: Color glyphs

Glyphs from color fonts (COLR and embedded bitmap formats) SHALL be drawn with the
font's own colors instead of the span's `color`. They SHALL be faded by the opacity of
the paragraph's groups and of their inline spans, like other glyphs, and SHALL be drawn
at the window's physical resolution.

#### Scenario: Emoji next to colored text
- **WHEN** a white paragraph contains `Done ✅` and a color emoji font is installed
- **THEN** `Done` is drawn white and the check mark keeps the emoji font's colors

#### Scenario: Faded emoji span
- **WHEN** an inline span with `opacity: 0.5` contains an emoji
- **THEN** the emoji is drawn at half opacity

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
