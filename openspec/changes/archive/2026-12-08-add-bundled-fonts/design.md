# Design

## Context

- Each `SceneTree` (one per window) owns a `TextEngine`. The engine creates its
  `parley::FontContext` on first use from a fontique `Collection` with
  `system_fonts: true` (or `false` under `FontSource::Empty` in tests).
- fontique 0.14 offers `Collection::register_fonts(Blob<u8>, Option<FontInfoOverride>)`.
  It returns the `(FamilyId, Vec<FontInfo>)` pairs it registered, or nothing when the
  data is not a font. `FontInfoOverride` can set `family_name`, `weight` and `style`.
- JS → Rust messages go through `HostQueue` (`HostMessage::{Batch, OpenWindow,
  CloseWindow}`), drained in order by `app.rs` and `headless.rs`.
- The bundle path is known only in `app-shell/src/main.rs`.
- `ui-engine` and `js-runtime` must not know each other. File I/O belongs in
  `app-shell`, not in `ui-engine` (which has no I/O today).

## Goals / Non-Goals

**Goals:**
- Fonts registered from JS before the first render are used by the first layout.
- One copy of each font's bytes in memory, whatever the number of windows.
- Deterministic text tests that use a committed font instead of system fonts.

**Non-Goals:**
- Async loading or progress events. Files are local and small, and a sync read on
  drain keeps ordering trivial.
- A sandboxed asset filesystem or capability checks. Phase 5 covers that. The `..` and
  absolute-path checks are only a guard against accidents.

## Decisions

### A dedicated op, not a `UiCommand`

`UiCommand`s are scoped to a window's scene tree, and `apply_batch` applies them. Fonts
are app-wide, so they would have to be copied into every window's batch. A new
`op_register_font(face)` pushes `HostMessage::RegisterFont { face }` into the same
`HostQueue`, so ordering with batches is preserved (invariant 2 is about mutations; a
font registration is a rare, app-level call, like `op_open_window`).

Alternative considered: a `registerFont` command in window 0's batch. It would tie fonts
to the main window's lifecycle and to React commits, and fonts registered before
`render()` would sit in `pending` waiting for a commit.

### JS API shape

`registerFont(face: FontFace, options?: { bridge?: NativeBridge }): void`. The optional
bridge mirrors `createRoot({ bridge })`, so vitest can use the fake bridge. The call is
synchronous. Decode errors surface as the op's thrown error (serde_v8 `try_from`
failure), the same as `op_open_window`.

### Path resolution in the shell

`main.rs` computes `assets_root = bundle.parent()` and hands it to `App` and to
`headless::run`. On `RegisterFont`, a small `fonts.rs` module in `app-shell`:
1. joins `assets_root` with `src` (already validated as relative without `..`),
2. reads the bytes with `std::fs::read`,
3. builds a `ui_engine::FontData` (an `Arc<[u8]>` wrapper that converts to a fontique
   `Blob` without copying),
4. keeps `(FontData, FontFace)` in a `Vec` for windows created later,
5. calls `tree.register_font(&data, &face)` on every existing tree.

Errors (I/O, or `register_font` reporting that nothing was registered) are logged with
`tracing::error!` and skipped. They never become a fatal error. This follows invariant 8
in spirit.

### Registration in `ui-engine`

`SceneTree::register_font(&FontData, &FontFace) -> Result<(), EngineError>`:
- calls `TextEngine::register_font`, which runs `ensure_fonts()` and then
  `collection.register_fonts(blob, Some(FontInfoOverride { family_name:
  Some(&face.family), weight, style, .. }))`. An empty result maps to
  `EngineError::InvalidFont`;
- clears the shaping cache (`clear_shape_cache()` from `add-paragraph-layout-cache`, if
  present) and parley's `source_cache`;
- marks every current paragraph root dirty and sets `layout_dirty`.

fontique's family lookup checks registered families first when the names are equal.
That is how a registered family wins over a system family with the same name. Verify
this in the fontique 0.14 source during implementation. If it does not hold, rename the
system family's lookup by registering with a unique internal name and mapping
`fontFamily` names to it in `properties()`.

Alternative considered: one shared `FontContext` for all windows
(`Rc<RefCell<FontContext>>`). It would also save the per-window system font scan, but it
changes ownership in `TextEngine` and layout borrows. That is worth doing separately
(see the "Cut GPU memory" and benches items). The `Arc` bytes already avoid duplicating
font data.

### Test fixture and demo font

- `crates/ui-engine/testdata/fonts/`: one small OFL font (a Latin subset of Inter
  Regular, under 100 KB) plus `OFL.txt`, loaded with `include_bytes!` in tests together
  with `FontSource::Empty`. This gives tests real glyphs on every CI OS.
- `packages/app-ui/public/fonts/Inter-SemiBold.ttf` plus `OFL.txt`. Vite copies
  `publicDir` (`public/`, enabled by default, `build.copyPublicDir`) in library mode too.
  Set it explicitly in `vite.config.ts` so the behavior is intentional.

## Risks / Trade-offs

- [Sync file read on the main thread stalls a frame] → fonts are registered at startup
  in practice. Log the read time at `debug`. Async loading can come later without a spec
  change (it would only add events).
- [A registered family re-shapes all text in every window] → registration is rare. The
  cost equals one cold start.
- [Binary font files in git] → two small files with their licenses. CI and the
  `pnpm-lock` are unaffected. Add `*.ttf binary` to `.gitattributes`.
- [Windows paths] → `src` uses `/`. `Path::join` on Windows accepts it, and the
  validation rejects `\` and drive prefixes as "absolute" to keep the rule simple.

## Open Questions

- Should a successful or failed registration later notify JS (a `fontLoaded` window
  event)? It can be added as an event later without changing this change's
  requirements.
