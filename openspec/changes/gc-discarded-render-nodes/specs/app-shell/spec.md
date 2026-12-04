# Spec Delta

## ADDED Requirements

### Requirement: Headless leak check

After the clicks of headless smoke mode, `--headless` SHALL exit with an error that
reports the count when the scene tree still has detached nodes.

#### Scenario: Leaked native nodes
- **WHEN** the renderer sent nodes that were never attached to the root
- **THEN** `--headless` prints how many nodes are detached and exits with an error instead of printing the `OK` line

#### Scenario: Clean demo
- **WHEN** `pnpm smoke` runs against the demo app
- **THEN** no node is detached and the run still ends with the `OK` line
