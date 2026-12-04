# scene-tree Specification

## Purpose

The native, retained-mode representation of the UI built by React. It applies UI
command batches, keeps parent/child relationships, and mirrors the structure into a
Taffy layout tree. Implemented in `crates/ui-engine/src/scene_tree.rs`.

## Requirements

### Requirement: Implicit root

A new scene tree SHALL contain exactly one node, the root container with id `0` and kind
`box`, which can never be re-parented.

#### Scenario: Fresh tree
- **WHEN** a scene tree is created
- **THEN** it has one node, id `0`, with no children

#### Scenario: Moving the root
- **WHEN** a command tries to append node `0` to another node
- **THEN** the command is rejected with a root-mutation error

### Requirement: Creating nodes

`createNode` SHALL create a detached node with the given id, kind and props. Creating an
id that already exists SHALL be rejected.

#### Scenario: Duplicate id
- **WHEN** `createNode` is applied twice with id 1
- **THEN** the second command fails with a duplicate-node error and the first node is unchanged

### Requirement: Appending and moving children

`appendChild` SHALL make `child` the last child of `parent`. If `child` is already
attached elsewhere (or to the same parent), it SHALL first be detached, so the command
moves it.

#### Scenario: Re-appending moves a node to the end
- **WHEN** the root has children [2, 1] and `appendChild(0, 2)` is applied
- **THEN** the root's children are [1, 2]

### Requirement: Inserting before a sibling

`insertBefore` SHALL insert `child` into `parent` immediately before `before`, which
MUST already be a child of `parent`.

#### Scenario: Insert at the front
- **WHEN** the root has children [1] and `insertBefore(0, 2, 1)` is applied
- **THEN** the root's children are [2, 1]

#### Scenario: Reference node is not a child
- **WHEN** `before` is not a child of `parent`
- **THEN** the command fails with a not-a-child error

### Requirement: Removing children

`removeChild` SHALL detach `child` from `parent` and destroy the child's whole subtree,
including its layout nodes and cached rects.

#### Scenario: Removing a subtree
- **WHEN** node 3 with child 4 is removed from node 1
- **THEN** neither node 3 nor node 4 exists afterwards

### Requirement: Updating props

`updateProps` SHALL replace the node's props entirely and update its layout style.

#### Scenario: New background color
- **WHEN** `updateProps` sets a different `backgroundColor` on node 2
- **THEN** the next paint uses the new color

### Requirement: Setting text

`setText` SHALL set the text of a `rawText` node and update its measurement data. It
SHALL be rejected for any other kind of node.

#### Scenario: setText on a box
- **WHEN** `setText` targets a `box` node
- **THEN** the command fails with a not-text error

### Requirement: Fault-tolerant batches

Applying a batch SHALL apply every valid command, skip invalid ones, log each error as a
warning and return the list of errors. One invalid command SHALL NOT abort the batch.

#### Scenario: Unknown child in the middle of a batch
- **WHEN** a batch appends a non-existent node 99 and then creates and appends node 1
- **THEN** exactly one error is returned and node 1 is attached to the root

### Requirement: Change tracking

The tree SHALL keep a generation counter that increases whenever a non-empty batch is
applied or layout is recomputed, so the host can tell when a repaint is needed.

#### Scenario: Batch bumps the generation
- **WHEN** a non-empty batch is applied
- **THEN** `generation()` is greater than before

### Requirement: Traversal and debugging

The tree SHALL provide a depth-first walk in paint order (parent before children, siblings
in order). It SHALL also provide a text dump of the attached tree with each node's id,
kind or text, and absolute rect. Nodes inside a paragraph (runs and nested `text`) SHALL
be listed without a rect.

#### Scenario: Dump
- **WHEN** `ELECTRUST_DUMP_TREE` is set and the tree changes
- **THEN** the shell prints one indented line per attached node, for example `#3 <text> @ (75,10) 70x20` for a paragraph root followed by `#4 "Count: 1"` for its run

### Requirement: Detached node count

The tree SHALL report how many nodes are detached: created but not reachable from the
root. A node removed with `removeChild` is destroyed and SHALL NOT count as detached.

#### Scenario: Created but never appended
- **WHEN** `createNode` is applied for ids 1 and 2, and only 1 is appended to the root
- **THEN** the tree reports 1 detached node

#### Scenario: Detached subtree
- **WHEN** node 3 is created with child 4 and neither is appended to an attached node
- **THEN** the tree reports 2 detached nodes
