# app-bundle Specification

## Purpose

Defines how an Electrust app is built into something the native runtime can load, using
the example app in `packages/app-ui` as the reference.

## Requirements

### Requirement: Self-contained ES module

The app SHALL be built by Vite in library mode into a single ES module,
`dist/app.js`, with every dependency (React included) bundled and no `import`
statements left, because the native runtime has no module loader. The build SHALL emit a
sourcemap.

#### Scenario: Production build
- **WHEN** `pnpm build` runs
- **THEN** `packages/app-ui/dist/app.js` contains no top-level `import` statements

### Requirement: Environment replacement

The build SHALL replace `process.env.NODE_ENV` with `"production"`, or with
`"development"` in development mode, since there is no `process` global in V8.

#### Scenario: React build selection
- **WHEN** the bundle is built in production mode
- **THEN** React's production build is included and no reference to `process.env` remains

### Requirement: Development watch build

`pnpm dev` SHALL rebuild the bundle unminified on every source change
(`vite build --watch --mode development`).

#### Scenario: Editing a component
- **WHEN** a `.tsx` file in `app-ui` is saved during `pnpm dev`
- **THEN** `dist/app.js` is rewritten

### Requirement: No DOM APIs

App code SHALL be type-checked without DOM library types, with the Electrust JSX runtime.

#### Scenario: Using document
- **WHEN** app code references `document`
- **THEN** `pnpm typecheck` fails

### Requirement: Demo app

The example app SHALL render a counter card. It SHALL show the title, a "Clicks: N"
label, a progress bar filling `N/20` of the track, up to 20 dots, and "Reset" and
"Increment" buttons with hover and pressed colors. It SHALL expose the test ids `card`,
`progress-track`, `progress-fill`, `button:Reset` and `button:Increment`.

#### Scenario: Increment
- **WHEN** the user clicks "Increment" three times
- **THEN** the label reads "Clicks: 3", the bar is 15% full and three dots are shown

#### Scenario: Reset
- **WHEN** the user clicks "Reset"
- **THEN** the count returns to 0, the bar is empty and no dots are shown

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
