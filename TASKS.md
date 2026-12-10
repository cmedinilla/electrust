# Electrust roadmap

Legend: `- [x]` done in the initial scaffolding · `- [ ]` pending.
Each phase ends with a verifiable **exit criterion**.

---

## Phase 1: Foundation and command pipeline (MVP "Hello Box")

**Goal:** the workspace builds, a window opens, the JS bundle runs in deno_core, and
React sends a batch of nodes to `ui-engine`.

- [x] Cargo workspace (`app-shell`, `js-runtime`, `ui-engine`, `core-protocol`) with centralized dependencies
- [x] pnpm workspace (`react-renderer`, `app-ui`) + strict `tsconfig.base.json` without DOM types
- [x] `core-protocol`: `UiCommand` (`createNode`, `updateProps`, `appendChild`, `insertBefore`, `removeChild`, `setText`), `UiEvent`, `Style`
- [x] Tests pinning the JSON ⇄ Rust wire format
- [x] `js-runtime`: `electrust_ui` extension with `#[op2] op_commit_ui_batch` (one crossing per commit)
- [x] JS bootstrap: `console`, `setTimeout`/`setInterval`, `performance.now`, `__electrust.onEvent`
- [x] Loading a self-contained ES bundle (`load_main_es_module_from_code`)
- [x] `react-renderer`: mutation-mode `HostConfig` for `<box>`/`<text>`, batched in `resetAfterCommit`
- [x] Custom JSX runtime (`jsxImportSource`) with an Electrust-only `JSX` namespace
- [x] `app-ui`: Vite library-mode build → `dist/app.js`
- [x] `app-shell`: winit 0.30 window (`ApplicationHandler`) + non-blocking JS loop on a current-thread Tokio runtime
- [x] `--headless` mode (end-to-end smoke test without a GPU)
- [x] CI (GitHub Actions) on macOS/Linux/Windows: `cargo fmt --check`, `clippy -D warnings`, `cargo test`, `pnpm typecheck`, `pnpm build`, `electrust --headless`
- [x] Cache the V8 binary in CI (covered by `Swatinem/rust-cache`: the lib is bundled into the cached v8 rlib)
- [x] GC native *detached* nodes created by discarded renders (concurrent mode / Suspense)
- [x] Multiple roots / windows (a `Container` per window instead of the global `activeContainer`)
- [x] `HostConfig` unit tests with a fake `NativeBridge` (vitest)
- [x] Map JS stack traces through the Vite sourcemap

**Exit criterion:** `pnpm build && cargo run -p app-shell -- --headless` prints the tree and ends with `OK`.

**Status:** ✅ complete (2026-12-04). Every item is done and `pnpm smoke` meets the exit criterion.

---

## Phase 2: Layout engine and 2D GPU rendering

**Goal:** the tree stays in sync with Taffy and is drawn with Vello, incrementally and faithfully.

- [x] `SceneTree` ⇄ `TaffyTree` mirror (create, insert, move, remove subtrees)
- [x] `core_protocol::Style` → `taffy::Style` translation (size, min-size, padding, margin, gap, flex, align/justify)
- [x] Absolute rects in window coordinates (logical px) + DPI scaling at paint time
- [x] Rectangles with `borderRadius`, `backgroundColor`, `borderWidth`/`borderColor` in Vello
- [x] Re-layout only when something changed or the viewport changed (`generation`, `layout_dirty`)
- [x] Real opacity with `push_layer` (today it is multiplied into each color's alpha)
- [x] `overflow: hidden` / clipping with Vello layers and radii
- [x] Scroll containers (`overflow: scroll`) with Taffy offsets
- [x] CSS Grid (`display: grid`, `gridTemplateColumns`, ...) in the protocol
- [x] `position: absolute`, `inset`, `zIndex` (paint order ≠ tree order)
- [x] `display: none` (and use it in `hideInstance` instead of opacity 0)
- [x] Per-corner radii, shadows (`boxShadow` with Vello blur), gradients
- [x] Damage tracking: re-encode only dirty subtrees (a `Scene` per node + `append`)
- [x] Benchmarks (`criterion`): `apply_batch` + layout of 10k nodes (`pnpm bench`)
- [ ] Make `apply_batch` linear: `SceneTree::insert` scans every dirty paragraph on each `appendChild` (10k-node `list` batch: 275 ms vs 2.8 ms at 1k, `bench/README.md`)
- [ ] Cut GPU memory: Vello/wgpu buffers are ~173 MB of the demo's ~218 MB footprint on macOS (`python3 bench/measure.py`)
- [ ] Handle `device lost` and surface re-creation

**Exit criterion:** a 1,000-node screen resizes at 60 fps without artifacts.

---

## Phase 3: Typography and text

**Goal:** real text, measured and rasterized on the GPU.

- [x] Integrate `parley` (preferred, same Linebender ecosystem as Vello) or `cosmic-text`
- [x] Replace `ui-engine/src/text.rs` with real shaping as Taffy's `measure_function`
- [x] Compose the child *runs* of `<text>` into a single paragraph (inline rich text) instead of a flex row
- [x] Draw glyphs with `Scene::draw_glyphs` (system fonts via `fontique`)
- [x] Properties: `fontFamily`, `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing`, `textAlign`, `color`
- [x] Text style inheritance through nested `<text>`
- [x] Paragraph layout cache keyed by (text, style, max width)
- [x] Loading bundled fonts (an `@font-face` equivalent in the protocol)
- [x] Emoji / font fallback / BiDi / CJK
- [x] Text selection and caret (groundwork for `<input>`)

**Exit criterion:** the counter shows "Clicks: N" with crisp glyphs on HiDPI screens and layout matches measurement.

**Status:** ✅ complete (2026-12-08). Every item is done. `--render-png` frames at 2× show
crisp glyphs, and `text_tests.rs` checks with the Inter fixture that each paragraph's box is
its measured size rounded up to whole px, with every line inside it.

---

## Phase 4: Event system and interactivity (hit-testing)

**Goal:** a complete, predictable event model in the style of the DOM / React Native.

- [x] Spatial hit-testing over Taffy rects (paint order, children searched back to front)
- [x] `click`, `pointerDown`, `pointerUp`, `pointerEnter`, `pointerLeave` from winit
- [x] Dispatch to React handlers at *discrete* priority + `flushSyncWork`
- [ ] Bubbling and capture (`onClickCapture`, `stopPropagation`, `preventDefault`) in JS from the hit path
- [ ] Keep a `v8::Global<v8::Function>` to the dispatcher instead of one `execute_script` per event
- [ ] `pointerMove` with per-frame *coalescing* and *continuous* priority
- [x] Mouse wheel / trackpad → scroll containers
- [ ] Keyboard: `keyDown`/`keyUp`, IME (`WindowEvent::Ime`), focus and `tabIndex`
- [ ] Cursors (`cursor: pointer`) via `Window::set_cursor`
- [ ] Hit-testing that respects `borderRadius`, clipping and `pointerEvents: none`
- [ ] Spatial index (uniform grid or R-tree) for large trees
- [ ] Gestures: double click, drag, pointer capture

**Exit criterion:** a form with buttons, keyboard focus and a scrolling list works without any DOM API.

---

## Phase 5: Developer experience (DX) and production

**Goal:** a fast development loop and distributable binaries.

- [ ] Hot reload: `vite build --watch` + a Rust watcher (`notify`) that recreates the `JsRuntime` and reapplies the tree
- [ ] Real React Fast Refresh: Vite server + HTTP module loader in deno_core (custom `ModuleLoader`)
- [ ] Native error overlay (JS/batch errors painted in the window)
- [ ] React DevTools integration (WebSocket backend)
- [ ] Embed the bundle and assets in the binary (`include_bytes!` / `build.rs`)
- [ ] V8 snapshot (`JsRuntimeForSnapshot`) with React preloaded for < 100 ms startup
- [ ] V8 on a dedicated thread + `EventLoopProxy` (painting never waits on JS)
- [ ] Accessibility with `accesskit` + `accesskit_winit` (roles, labels, tree derived from the `SceneTree`)
- [ ] Native APIs via ops: file dialogs, clipboard, menus, tray, notifications
- [ ] Permission/capability model for ops exposed to JS
- [ ] Installable as a dependency, like Electron (`pnpm add -D electrust`, then `electrust .`):
  - [ ] Prebuilt runtime binaries as per-platform npm packages (`@electrust/darwin-arm64`, `@electrust/linux-x64-gnu`, `@electrust/win32-x64-msvc`, ...) pulled in through `optionalDependencies` (esbuild/swc pattern, no `postinstall` download)
  - [ ] `electrust` package with a `bin` shim that resolves the platform binary and runs the app entry from `package.json` (`main`) or a given path
  - [ ] Publish `@electrust/react-renderer` (drop `private`) and a `@electrust/vite` preset that encapsulates the single-ES-module build (`NODE_ENV` define, no imports left)
  - [ ] CLI commands: `electrust dev` (watch build + run), `electrust build`, `electrust package` (binary + bundle into a distributable app)
  - [ ] Release CI: build the binaries on macOS/Linux/Windows and publish all packages with matching versions
- [ ] `create-electrust-app` CLI + templates
- [ ] Signing and notarization (macOS), MSI/MSIX (Windows), AppImage/deb (Linux)
- [ ] Measure final binary size and memory use against Electron/Tauri (Electron baseline: `bench/`)
- [ ] Real-world validation: migrate [Pomatez](https://github.com/zidoro/pomatez) (Electron + React + Redux + styled-components) in its own repository, consuming `electrust` from npm as a regular dependency, and log every missing capability as a task

**Exit criterion:** `pnpm dev` reflects TSX changes in the window in under 1 s, and `pnpm release` produces a signed single-file binary.
