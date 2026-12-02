# Spec Delta

## ADDED Requirements

### Requirement: Paragraph content is one hit area

Within a paragraph, the runs and nested `text` nodes SHALL have no hit area of their own.
A point inside a paragraph root's rect SHALL resolve to the paragraph root, and listener
search SHALL walk up from there.

#### Scenario: Click on a button label
- **WHEN** the pointer is over the glyphs of `Increment` inside a clickable `box`
- **THEN** the click target is the `box`

#### Scenario: Listener on a nested span
- **WHEN** a nested `text` inside a paragraph has `onClick` and the pointer is over its glyphs
- **THEN** that nested `text` is not the target; the paragraph root or its nearest listening ancestor is
