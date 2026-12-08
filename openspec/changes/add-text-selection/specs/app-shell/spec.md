# Spec Delta

## ADDED Requirements

### Requirement: Selection input

The shell SHALL turn primary pointer input into selection changes for the window it came
from, alongside the normal pointer events. Two primary presses within 500 ms and 4
logical pixels of each other SHALL count as a double click. Shift SHALL be read from the
window's current modifier state.

#### Scenario: Selecting while a button listens
- **WHEN** a selectable paragraph sits inside a `box` with `onClick`, and the user presses, drags and releases over the paragraph
- **THEN** the selection follows the drag and `pointerDown`, `pointerUp` and `click` are still dispatched to the `box`

#### Scenario: Slow second click
- **WHEN** two presses on a word are 800 ms apart
- **THEN** the second press places a collapsed selection instead of selecting the word

### Requirement: Selection drag captures the pointer

While a selection drag is in progress, pointer moves SHALL update that selection even
outside the paragraph and outside scroll containers, SHALL NOT change hover state, and
SHALL end on primary release or when the pointer leaves the window.

#### Scenario: Drag over another button
- **WHEN** the user drags a selection over a button that has `onPointerEnter`
- **THEN** the button receives no `pointerEnter` until the drag ends
