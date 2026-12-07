# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
`backgroundImage`, its inset shadows, its border, then its children or glyphs. Among
shadows of the same kind, the first one in the list SHALL be on top.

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
