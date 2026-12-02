# rendering Specification

## Purpose

Turns the laid-out scene tree into pixels: it encodes a Vello scene on the CPU and
renders it with WGPU into the window's swapchain. Implemented in
`crates/ui-engine/src/paint.rs` and `crates/app-shell/src/gpu.rs`.

## Requirements

### Requirement: Paint order

Nodes SHALL be painted in tree order: each parent before its children, and siblings in
order, so later nodes appear on top.

#### Scenario: Child over parent background
- **WHEN** a box with a background contains a child box with another background
- **THEN** the child's color is drawn over the parent's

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

A node's effective opacity SHALL be its own `opacity` (default 1) multiplied by its
ancestors', and SHALL be applied by scaling the alpha of each color it draws.

#### Scenario: Nested opacity
- **WHEN** a parent has opacity 0.5 and its child has opacity 0.5
- **THEN** the child's colors are drawn at 25% of their alpha

### Requirement: Placeholder text

Until glyph rendering exists, each `rawText` node SHALL be drawn as a rounded bar covering
its measured rect, in its parent's `color` (default black) at 35% opacity.

#### Scenario: Visible label slot
- **WHEN** a button contains the text "Increment"
- **THEN** a translucent bar the size of the measured text is drawn where the label would be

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
