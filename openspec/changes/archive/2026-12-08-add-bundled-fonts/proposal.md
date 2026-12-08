# Proposal

## Why

Apps can only use fonts that happen to be installed on the user's machine. A brand
typeface, an icon font, or simply the same font on macOS, Windows and Linux cannot be
shipped today, so the same app looks different on each OS and on CI. Tests that need
real glyphs depend on system fonts and skip when none are found. The web solves this
with `@font-face`. This is the open Phase 3 item "Loading bundled fonts (an
`@font-face` equivalent in the protocol)".

## What Changes

- **`registerFont(face)`** is a new export of `@electrust/react-renderer`. `face` is
  `{ family, src, weight?, style? }`. `family` is the name that `fontFamily` will match.
  `src` is a path relative to the directory of the app bundle (`dist/app.js`).
  `weight` and `style` describe the face (default: read from the font file). The call is
  synchronous and returns nothing. Registration is queued in order with batches and
  window requests, so fonts registered before `createRoot().render(...)` are available
  to the first layout.
- **Protocol:** a new `FontFace` type mirrored in `protocol.ts`, sent through a new
  `op_register_font` op (not a `UiCommand`: fonts are app-wide, not per window).
  Descriptors with an empty family, an absolute `src`, or a `src` with a `..` segment
  fail to decode and make the call throw in JS.
- **Native loading:** the shell reads the file relative to the bundle directory and
  registers it for every open window and every window opened later. TrueType, OpenType
  and font collections (`.ttf`, `.otf`, `.ttc`) are supported. A missing or unreadable
  file, or one that is not a supported font, is logged as an error that names the
  family and path. It is not fatal: text falls back as if the family were not
  installed.
- **Text:** registered families are matched by `fontFamily` before installed system
  families. Registering a font re-shapes every paragraph on the next layout, so text
  that was shaped with a fallback switches to the new font.
- **Bundle:** files in `packages/app-ui/public/` are copied next to `dist/app.js`. The
  demo app ships an OFL-licensed font (Inter) in `public/fonts/` and uses it for its
  title, so `--render-png` shows the same glyphs on every OS.

Out of scope: WOFF/WOFF2 decoding, loading fonts from URLs, passing font bytes from JS,
`unicode-range`, `font-display`, a "font loaded" or "font failed" event back to JS,
unregistering fonts, and embedding fonts in the binary (Phase 5 "Embed the bundle and
assets"). Registered fonts are not used as automatic fallback for families that do not
name them.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-protocol`: adds the font face descriptor and its validation rules.
- `js-runtime`: adds `op_register_font`, queued in the same ordered host queue. "Draining
  batches" now also covers font registrations.
- `react-renderer`: adds the `registerFont` export and the matching `NativeBridge`
  method.
- `app-shell`: adds resolving and reading font files relative to the bundle, applying
  them to all windows (headless included), and non-fatal error logging.
- `text`: adds registered families to font resolution and re-shaping after a
  registration.
- `app-bundle`: adds copying `public/` next to the bundle, and the demo's bundled font.

## Impact

- `crates/core-protocol/src/font.rs` (new): `FontFace` with `try_from` validation;
  reuses `FontWeight` and `FontStyle` from `style.rs`. Wire-format tests.
- `packages/react-renderer/src/protocol.ts`, `bridge.ts` (`op_register_font` typing and
  `NativeBridge.registerFont`), `index.ts` (`registerFont`). Fake bridge and vitest
  cases.
- `crates/js-runtime/src/ops.rs` and `lib.rs`: the op and a
  `HostMessage::RegisterFont { face }` variant.
- `crates/ui-engine/src/text.rs` / `scene_tree.rs`: `SceneTree::register_font(data,
  &FontFace)`, which registers the bytes in the tree's fontique collection under the
  given family, clears the shaping cache, and marks every paragraph dirty. A shared
  `FontData` (Arc-backed bytes) so windows share one copy.
- `crates/app-shell`: a font store holding loaded faces, applied to new windows, with
  path resolution against the bundle directory, in both `app.rs` and `headless.rs`.
- `packages/app-ui`: `public/fonts/Inter-*.ttf` + `OFL.txt`, `registerFont` in
  `main.tsx`, and the title style.
- A small OFL font fixture under `crates/ui-engine/testdata/fonts/` for deterministic
  tests.
- Depends on `add-paragraph-layout-cache` only through `clear_shape_cache()`. If that
  change has not landed, the call is simply not needed.
