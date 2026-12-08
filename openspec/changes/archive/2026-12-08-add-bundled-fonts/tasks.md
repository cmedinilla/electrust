# Tasks

## 1. Protocol

- [x] 1.1 Add `crates/core-protocol/src/font.rs` with `FontFace { family, src, weight: Option<FontWeight>, style: Option<FontStyle> }` decoded through a `try_from` repr that rejects an empty family, an empty/absolute/`\`/drive-prefixed `src` and any `..` segment; export it from `lib.rs`; add tests for "Minimal descriptor", "Weight and style override", "Path outside the bundle" and "Empty family"; verify with `cargo test -p core-protocol`
- [x] 1.2 Mirror `FontFace` in `packages/react-renderer/src/protocol.ts`; verify with `pnpm typecheck`

## 2. Runtime and renderer

- [x] 2.1 Add `HostMessage::RegisterFont { face }` and `op_register_font` in `crates/js-runtime/src/ops.rs`/`lib.rs`, registered in the extension; add runtime tests for "Font before the first commit" (drain order) and "Invalid descriptor" (throws, empty queue); verify with `cargo test -p js-runtime`
- [x] 2.2 Add `registerFont` to `NativeBridge` and `nativeBridge` (`bridge.ts`, typing `op_register_font`), export `registerFont(face, { bridge? })` from `index.ts`, add it to the fake bridge, and add vitest cases for "Font before render" and "Font with a fake bridge"; verify with `pnpm test`

## 3. Engine

- [x] 3.1 Commit a Latin-subset OFL font and `OFL.txt` under `crates/ui-engine/testdata/fonts/`, and add `*.ttf binary` to `.gitattributes`; verify with `git check-attr binary` on the file
- [x] 3.2 Add `ui_engine::FontData` (Arc-backed bytes), `EngineError::InvalidFont`, `TextEngine::register_font` (fontique `register_fonts` with `FontInfoOverride`) and `SceneTree::register_font` (clears the shape and source caches, marks every paragraph dirty); add tests with `FontSource::Empty` for "No system fonts", "Regular and bold faces", "Font registered after the first frame" (re-shape + new size) and invalid bytes returning `InvalidFont`; verify with `cargo test -p ui-engine text`
- [x] 3.3 Check in the fontique 0.14 source that a registered family wins over a same-named system family, and add a test for "Brand font" that registers the fixture under the name of an installed family (skipped when no system fonts are present, like the other system-font tests); verify with `cargo test -p ui-engine text`

## 4. Shell

- [x] 4.1 Pass the bundle's parent directory from `main.rs` to `App` and `headless::run`; add `crates/app-shell/src/fonts.rs` with a font store that resolves, reads, registers on every tree, keeps faces for later windows, and logs non-fatal errors with family and path; unit-test the resolution and error paths with a temp directory; verify with `cargo test -p app-shell`
- [x] 4.2 Handle `HostMessage::RegisterFont` in `app.rs` and `headless.rs`, and apply stored fonts when a window (or headless tree) is created; verify "Window opened after registration" and "Missing file" with a headless test bundle or unit test, and with `cargo test -p app-shell`

## 5. Demo and docs

- [x] 5.1 Add `packages/app-ui/public/fonts/Inter-SemiBold.ttf` and `OFL.txt`, set `publicDir`/`build.copyPublicDir` explicitly in `vite.config.ts`, call `registerFont({ family: "Inter", src: "fonts/Inter-SemiBold.ttf", weight: 600 })` in `main.tsx` before rendering, and set the title's `fontFamily` to `"Inter, system-ui"`; verify `dist/fonts/Inter-SemiBold.ttf` exists after `pnpm build` and that a PNG from `cargo run -p app-shell -- --headless --render-png <scratch dir>` shows the title in Inter
- [x] 5.2 Document `registerFont` (paths relative to the bundle, supported formats, non-fatal errors) in `README.md`, add a "Bundled fonts" entry under "Decisions (condensed ADRs)" in `ARCHITECTURE.md` (dedicated op, shell-side I/O, shared bytes), and tick "Loading bundled fonts" in `TASKS.md`; verify with `git diff`
- [x] 5.3 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR before merging.
- If `add-paragraph-layout-cache` is archived first, rebase and make sure `register_font` calls `clear_shape_cache()`.
