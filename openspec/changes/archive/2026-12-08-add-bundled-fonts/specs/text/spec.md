# Spec Delta

## ADDED Requirements

### Requirement: Registered fonts

A family registered through a font face descriptor SHALL be resolvable by its name in
`fontFamily`, and SHALL win over an installed system family with the same name. When a
family has several registered faces, the face closest to the span's weight and style
SHALL be used. Registered fonts SHALL work on machines with no system fonts.

#### Scenario: Brand font
- **WHEN** `Inter` is registered and a span has `fontFamily: "Inter, sans-serif"`
- **THEN** the span is shaped with the registered `Inter` file

#### Scenario: Regular and bold faces
- **WHEN** `Inter` is registered twice, with weight 400 and with weight 700, and a span has `fontWeight: "bold"`
- **THEN** the span is shaped with the weight-700 file

#### Scenario: No system fonts
- **WHEN** the runtime has no system fonts and a paragraph names a registered family
- **THEN** the paragraph is shaped with real glyphs from that font

### Requirement: Registration re-shapes text

Registering a font SHALL re-shape every paragraph of every window on the next layout,
so paragraphs shaped earlier with a fallback font switch to the registered font.

#### Scenario: Font registered after the first frame
- **WHEN** a paragraph with `fontFamily: "Inter, sans-serif"` was laid out with the fallback font and then `Inter` is registered
- **THEN** the next layout re-shapes it with `Inter` and re-measures its box
