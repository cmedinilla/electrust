# Spec Delta

## ADDED Requirements

### Requirement: Bundled font loading

On a font registration, the binary SHALL read `src` relative to the directory that
contains the loaded bundle and register the font under the descriptor's family, weight
and style. The font SHALL apply to every open window and every window opened later, in
windowed and in `--headless` mode alike.

#### Scenario: Font next to the bundle
- **WHEN** the bundle at `dist/app.js` registers `{ family: "Inter", src: "fonts/Inter.ttf" }`
- **THEN** `dist/fonts/Inter.ttf` is read and paragraphs with `fontFamily: "Inter"` in any window are shaped with it

#### Scenario: Window opened after registration
- **WHEN** a font is registered and a secondary window is opened afterwards
- **THEN** that window's paragraphs can use the registered family

### Requirement: Font loading errors are not fatal

When a registered font file is missing, unreadable, or not a TrueType, OpenType or
font collection file, the binary SHALL log an error naming the family and the resolved
path and SHALL keep running, with text resolved as if the family were not registered.

#### Scenario: Missing file
- **WHEN** the app registers `{ family: "Brand", src: "fonts/missing.ttf" }` and that file does not exist
- **THEN** an error mentioning `Brand` and the path is logged, and the UI is laid out and painted with fallback fonts

#### Scenario: Not a font
- **WHEN** `src` points to a WOFF2 file or a text file
- **THEN** an error is logged and the app keeps running
