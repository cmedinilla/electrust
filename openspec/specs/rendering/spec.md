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
when set, using `borderRadius` as the corner radius. When both `borderWidth` (> 0) and
`borderColor` are set, it SHALL stroke a border that stays inside the node's rect.

#### Scenario: Rounded button
- **WHEN** a box has `backgroundColor: "#3b5bdb"` and `borderRadius: 8`
- **THEN** a rounded rectangle with radius 8 is filled with that color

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
- **THEN** layout is brought up to date, the scene is re-encoded and one frame is presented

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
paragraph root its own glyphs, to its padding box: its rect inset by `borderWidth`. With
`borderRadius`, the clip SHALL have rounded corners of radius `borderRadius - borderWidth`
(at least 0). The node's own background and border SHALL NOT be clipped by it. Nested
clips SHALL intersect.

#### Scenario: Child larger than its parent
- **WHEN** a 100x100 box with `overflow: "hidden"` contains a 300x300 child with a background
- **THEN** the child's background is visible only inside the parent's 100x100 rect

#### Scenario: Rounded corners clip content
- **WHEN** a box with `overflow: "hidden"` and `borderRadius: 16` contains a child that fills it with a square background
- **THEN** the child's corners are cut along the parent's rounded corners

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
that includes its background, border and clipped content.

#### Scenario: Translucent clipping card
- **WHEN** a box with `overflow: "hidden"`, `opacity: 0.5` and a background contains an overflowing child
- **THEN** the box and the clipped part of the child are blended together at 50%, and nothing of the child appears outside the box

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
