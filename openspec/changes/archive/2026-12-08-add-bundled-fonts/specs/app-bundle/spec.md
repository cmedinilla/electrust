# Spec Delta

## ADDED Requirements

### Requirement: Static assets next to the bundle

Files under the app package's `public/` directory SHALL be copied into `dist/` by the
build, keeping their relative paths, so a font `src` relative to `dist/app.js` resolves
to them.

#### Scenario: Font asset
- **WHEN** `pnpm build` runs and `packages/app-ui/public/fonts/Inter-SemiBold.ttf` exists
- **THEN** `packages/app-ui/dist/fonts/Inter-SemiBold.ttf` exists

### Requirement: Demo bundled font

The demo app SHALL ship an OFL-licensed font with its license file, register it before
rendering, and use it for the card title.

#### Scenario: Same title on every OS
- **WHEN** the demo is rendered with `--headless --render-png` on any OS
- **THEN** the title "Electrust counter" is shaped with the bundled font, not a system font
