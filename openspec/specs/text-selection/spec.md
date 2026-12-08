# text-selection Specification

## Purpose

Defines which paragraphs can be selected, how a selection is created, changed, kept
and cleared, and how its offsets are expressed. Read-only selection now; the basis for
editable text inputs later.

## Requirements

### Requirement: Selectable paragraphs

A paragraph SHALL be selectable only when its resolved `userSelect` is `"text"`.
`userSelect` SHALL be read from the paragraph root and inherited from its ancestors, with
the default `"none"`.

#### Scenario: Default label
- **WHEN** the user drags across a paragraph whose root and ancestors set no `userSelect`
- **THEN** no selection is created

#### Scenario: Selectable container
- **WHEN** a `box` has `userSelect: "text"` and contains a paragraph that sets nothing
- **THEN** the paragraph is selectable

### Requirement: One selection per window

Each window SHALL hold at most one selection, inside one paragraph. Creating a selection
in a paragraph SHALL clear the selection held in any other paragraph of that window.

#### Scenario: Selecting a second paragraph
- **WHEN** a word is selected in paragraph A and the user presses inside paragraph B
- **THEN** A no longer has a selection and B has a collapsed selection

### Requirement: Selection offsets

Selection offsets SHALL be UTF-16 code unit indices into the paragraph's text, with
`start` the anchor and `end` the focus, so `start` MAY be greater than `end`. Offsets SHALL
always lie on grapheme cluster boundaries.

#### Scenario: Emoji boundary
- **WHEN** `setSelection` asks for offset 1 in the text `👍a`, which falls inside the emoji's surrogate pair
- **THEN** the offset is snapped to the nearest grapheme boundary, 0 or 2

#### Scenario: Backward drag
- **WHEN** the user presses after `world` in `hello world` and drags to before `world`
- **THEN** the selection has `start` 11 and `end` 6

### Requirement: Pointer selection

A primary press inside a selectable paragraph SHALL place a collapsed selection at the
caret position closest to the pointer. Moving with the button held SHALL move the focus
to the position closest to the pointer, even outside the paragraph's rect. Releasing
SHALL keep the selection.

#### Scenario: Drag across a word
- **WHEN** the user presses before `w` in `hello world` and releases after `d`
- **THEN** the selection covers `world`

#### Scenario: Drag past the edge
- **WHEN** the user drags from inside a paragraph to a point below its last line
- **THEN** the focus is on the last line, at the position closest to the pointer's x

### Requirement: Word and extended selection

A double primary click inside a selectable paragraph SHALL select the word under the
pointer. A primary press with Shift held SHALL move the focus of the existing selection
in that paragraph to the pointer and keep the anchor.

#### Scenario: Double click
- **WHEN** the user double-clicks on `world` in `hello world`
- **THEN** the selection covers `world`

#### Scenario: Shift-click
- **WHEN** `hello` is selected from offset 0 and the user shift-presses after `world`
- **THEN** the selection covers `hello world`

### Requirement: Clearing the selection

A primary press anywhere in the window outside the selected paragraph that does not start
a new selection SHALL clear the window's selection.

#### Scenario: Click on empty space
- **WHEN** a word is selected and the user clicks on a non-selectable box
- **THEN** the selection is cleared and the click is still dispatched to the box's listener

### Requirement: Selection follows content changes

When the text of a paragraph with a selection changes, its offsets SHALL be clamped to
the new text length and snapped to grapheme boundaries. When the paragraph root is
removed, hidden with `display: "none"`, or stops being selectable, its selection SHALL
be cleared.

#### Scenario: Shorter text
- **WHEN** a paragraph `Clicks: 12` has offsets 8 to 10 selected and its text becomes `Clicks: 3`
- **THEN** the selection becomes 8 to 9

#### Scenario: Selectable turned off
- **WHEN** a selected paragraph's `userSelect` changes to `"none"`
- **THEN** the selection is cleared

### Requirement: Selection change notification

Every change to a paragraph's selection caused by input or by content changes SHALL send
a `selectionChange` event to that paragraph root when it listens for it, at most once per
input event or applied batch. A change caused by `setSelection` SHALL NOT send one.

#### Scenario: Dragging
- **WHEN** a listening paragraph is selected by a drag that crosses three characters
- **THEN** a `selectionChange` is sent for each pointer move that changed the selection, with the latest offsets

#### Scenario: Programmatic change
- **WHEN** JS calls `setSelection` on a listening paragraph
- **THEN** no `selectionChange` is sent for it
