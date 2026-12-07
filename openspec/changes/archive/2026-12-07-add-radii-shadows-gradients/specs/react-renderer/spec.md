# Spec Delta

## MODIFIED Requirements

### Requirement: Minimal prop updates

On update, the renderer SHALL always store the latest props in JS, but SHALL send
`updateProps` only when the style changed, `testID` changed, or a handler was added or
removed. Style properties SHALL be compared by value: nested objects and arrays with the
same content SHALL count as unchanged. A handler being replaced by another function SHALL
NOT cross the bridge.

#### Scenario: New inline handler on each render
- **WHEN** a component re-renders with a new `onClick` arrow function and the same style
- **THEN** no `updateProps` command is sent, and the next click calls the new function

#### Scenario: Style change
- **WHEN** `backgroundColor` changes between renders
- **THEN** one `updateProps` command with the full new wire props is sent

#### Scenario: Inline shadow object
- **WHEN** a component re-renders with a new but identical `boxShadow: { offsetY: 2, blur: 8 }` object
- **THEN** no `updateProps` command is sent

#### Scenario: Nested value change
- **WHEN** the color of one stop inside `backgroundImage` changes between renders
- **THEN** one `updateProps` command with the full new wire props is sent
