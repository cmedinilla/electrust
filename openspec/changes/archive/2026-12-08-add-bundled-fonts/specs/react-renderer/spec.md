# Spec Delta

## ADDED Requirements

### Requirement: Font registration

The package SHALL export `registerFont(face)`, which sends the font face descriptor to
the native side through the bridge right away, outside any commit, and returns nothing.
A descriptor that the native side rejects SHALL make the call throw.

#### Scenario: Font before render
- **WHEN** app code calls `registerFont({ family: "Inter", src: "fonts/Inter.ttf" })` and then `createRoot().render(<App />)`
- **THEN** the bridge receives the registration before the root's first commit

#### Scenario: Font with a fake bridge
- **WHEN** a test passes a fake bridge to `registerFont(face, { bridge })`
- **THEN** the fake bridge's `registerFont` receives the descriptor and the real native ops are not called
