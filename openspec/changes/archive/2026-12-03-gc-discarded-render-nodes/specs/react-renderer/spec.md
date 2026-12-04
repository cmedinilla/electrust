# Spec Delta

## MODIFIED Requirements

### Requirement: Batched commits

Every host mutation, from both the render phase and the commit phase, SHALL be appended
to the container's pending list. The list SHALL be sent in a single
`Deno.core.ops.op_commit_ui_batch` call from `resetAfterCommit`, without the commands of
instances from discarded renders. Commits with no mutations left to send SHALL NOT call
the op.

#### Scenario: Initial render
- **WHEN** an app with 17 host nodes mounts
- **THEN** exactly one op call carries all the `createNode`, `setText` and `appendChild` commands

#### Scenario: Only discarded work pending
- **WHEN** a commit happens while the pending list holds only commands of instances from discarded renders
- **THEN** the op is not called

## ADDED Requirements

### Requirement: Discarded render instances

At each commit, a host instance created since the previous commit that is not reachable
from the root container SHALL be treated as belonging to a discarded render. Commands
that create, fill or connect only such instances SHALL NOT be sent, and those instances
SHALL be removed from the renderer's instance map, so events never reach them.

#### Scenario: Sibling of a suspending component on mount
- **WHEN** a new `Suspense` boundary renders a `box` next to a child that suspends, and React commits the fallback instead
- **THEN** no batch contains a command for that `box`, and the native tree has no node that is not reachable from the root

#### Scenario: Committed instances are kept
- **WHEN** a render commits normally
- **THEN** every instance it created is sent and stays in the instance map

#### Scenario: Suspended tree resolves later
- **WHEN** the suspended data resolves and React renders and commits the primary content
- **THEN** the committed content is created with new ids, sent, and reachable from the root
