# Spec Delta

## MODIFIED Requirements

### Requirement: Traversal and debugging

The tree SHALL provide a depth-first walk in paint order (parent before children, siblings
in order). It SHALL also provide a text dump of the attached tree with each node's id,
kind or text, and absolute rect. Nodes inside a paragraph (runs and nested `text`) SHALL
be listed without a rect.

#### Scenario: Dump
- **WHEN** `ELECTRUST_DUMP_TREE` is set and the tree changes
- **THEN** the shell prints one indented line per attached node, for example `#3 <text> @ (75,10) 70x20` for a paragraph root followed by `#4 "Count: 1"` for its run
