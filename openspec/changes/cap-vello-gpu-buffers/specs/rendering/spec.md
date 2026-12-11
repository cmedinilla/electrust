# Spec Delta

## ADDED Requirements

### Requirement: Bounded rasterization memory

The renderer SHALL reserve a fixed GPU memory budget for rasterization of at most 24 MiB
per GPU device, whatever the scene and window size. The budget SHALL be sized from one
documented scene capacity, and every frame within that capacity SHALL render completely.

#### Scenario: Demo footprint
- **WHEN** the demo app has been shown in its 800x600 window on macOS for 30 seconds
- **THEN** the process's physical footprint is below 100 MiB

#### Scenario: Benchmark scenes fit
- **WHEN** the 10k-node `boxes` scene, or the 1k-node `list` scene scrolled to its middle, is rendered offscreen at scale factor 2
- **THEN** every visible row and box is drawn, with the same pixels as with an unbounded budget

#### Scenario: Two windows
- **WHEN** a secondary window is open next to the main window
- **THEN** both windows share the same rasterization budget instead of reserving one each

### Requirement: Scene capacity warning

Before rendering a frame, the renderer SHALL estimate the frame's rasterization work.
When the estimate exceeds the scene capacity, it SHALL log one warning that names the
estimate and the capacity, and SHALL NOT log again until a frame's estimate is back
within capacity. A frame over capacity SHALL still be rendered, and SHALL NOT crash the
application or stop later frames from rendering.

#### Scenario: Scene grows past the capacity
- **WHEN** a batch adds enough paths that the next frame's estimate exceeds the capacity, and ten more frames over capacity follow
- **THEN** exactly one warning is logged, every frame is presented, and the app keeps responding to input

#### Scenario: Text-heavy scene
- **WHEN** a frame is mostly text and its glyphs alone need more rasterization work than the capacity
- **THEN** the warning is logged, even though its boxes, borders and clips fit

#### Scenario: Back under capacity
- **WHEN** a scene over capacity shrinks back within capacity and later grows past it again
- **THEN** a second warning is logged when it crosses the capacity the second time

#### Scenario: Normal scene
- **WHEN** the demo app is shown and used
- **THEN** no capacity warning is logged
