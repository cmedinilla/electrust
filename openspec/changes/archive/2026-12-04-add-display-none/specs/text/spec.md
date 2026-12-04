# Spec Delta

## ADDED Requirements

### Requirement: Hidden inline text

A nested `text` with `display: "none"` inside a paragraph SHALL contribute none of its
runs, or its nested texts' runs, to the paragraph. Showing it again SHALL rebuild the
paragraph with them.

#### Scenario: Hidden span
- **WHEN** a paragraph has the runs `"Hello "`, a nested text `"cruel "` with `display: "none"`, and `"world"`
- **THEN** the paragraph's text is `"Hello world"`
