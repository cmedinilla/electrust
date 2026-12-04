# Spec Delta

## MODIFIED Requirements

### Requirement: Suspense visibility

Hiding an instance SHALL send its props with `display: "none"` added to its style, and
unhiding SHALL resend its real props. Hiding a text run SHALL set its text to an empty
string, and unhiding SHALL restore it.

#### Scenario: Suspense fallback shown
- **WHEN** a subtree suspends and React hides it
- **THEN** its nodes are sent with `display: "none"`, stay in the tree, and take no space while the fallback is shown

#### Scenario: Suspended content resolves
- **WHEN** the hidden subtree is shown again
- **THEN** its nodes are sent with their real props, without `display: "none"`
