# Electrust architecture

Electrust is a lightweight desktop runtime for **React + TypeScript** UIs that uses
neither Chromium nor a WebView. The Vite bundle runs in an **embedded V8 isolate
(`deno_core`)**, **Taffy** (Flexbox/Grid) computes layout, and **Vello / WGPU** paints
straight to the GPU inside a **winit** window.

```
┌──────────────────────── single process, main thread ──────────────────────────┐
│                                                                               │
│  packages/app-ui (React)                                                      │
│        │ JSX <box>/<text>                                                     │
│  packages/react-renderer (react-reconciler HostConfig)                        │
│        │ collects UiCommand[] during render + commit                          │
│        │ resetAfterCommit → op_commit_ui_batch(window, batch)   (1 crossing)   │
│ ───────┼──────────────────────── V8 ⇄ Rust boundary ───────────────────────── │
│  crates/js-runtime   (deno_core, `electrust_ui` extension)                    │
│        │ HostQueue (Rc<RefCell<Vec<HostMessage>>>): batches + open/close      │
│  crates/app-shell    (winit ApplicationHandler: orchestrator)                 │
│        │ drain() → apply_batch() on that window's SceneTree                   │
│  crates/ui-engine    SceneTree ⇄ TaffyTree → LayoutRect → vello::Scene        │
│        │                                                                      │
│  crates/app-shell/gpu.rs  Vello Renderer → texture → blit → swapchain (WGPU)  │
│                                                                               │
│  Input: winit → hit_test (ui-engine) → UiEvent → __electrust.dispatchEvent    │
│         → React handler → setState → new commit → new batch                   │
└───────────────────────────────────────────────────────────────────────────────┘
```

## Crates and packages

| Unit | Responsibility | Depends on | Does NOT know about |
|---|---|---|---|
| `core-protocol` | JS⇄Rust contract: `UiCommand`, `UiBatch`, `UiEvent`, `WindowOptions`, `WindowEvent`, `Style`, `Color`, `Dimension` | `serde` | V8, Taffy, Vello, winit |
| `ui-engine` | Retained scene tree, Taffy sync, absolute layout, hit-testing, `vello::Scene` encoding (CPU) | `core-protocol`, `taffy`, `vello` | V8, windows, event loops, GPU device |
| `js-runtime` | deno_core `JsRuntime`, `electrust_ui` extension (ops + JS bootstrap), bundle loading, non-blocking `tick()`, event dispatch | `core-protocol`, `deno_core` | Taffy, Vello, winit |
| `app-shell` | `electrust` binary: winit window, WGPU surface, Vello renderer, event loop, orchestration | all of the above | — |
| `react-renderer` | `react-reconciler` `HostConfig`, mutation batching, event routing to handlers, custom JSX runtime | `react-reconciler` | Rust (only through `bridge.ts`) |
| `app-ui` | Example app (counter) | `react-renderer`, `react` | — |

Rules:

* Dependencies point towards `core-protocol`. No domain crate depends on `app-shell`.
* `ui-engine` and `js-runtime` don't know about each other; `app-shell` moves data between them.
* `ui-engine` translates `core_protocol::Style` into `taffy::Style` and into Vello
  brushes, so the JS contract survives API changes in Taffy/Vello. Taffy 0.16 already
  turned `AlignItems` from an enum into a struct, and the protocol was unaffected.
* `wgpu` is not a direct dependency. We use `vello::wgpu` so the versions cannot drift.
* `vello_encoding` is a patched copy in `vendor/`, so `app-shell` can size Vello's fixed
  GPU bump buffers (`gpu.rs`). Without it Vello reserves 165 MiB whatever the scene.

## Data flow

### 1. Initial render

1. `app-shell` creates a *current-thread* Tokio runtime and enters its context
   (`tokio.enter()`). V8 schedules delayed tasks on Tokio, so the isolate has to be created inside it.
2. `UiRuntime::new()` registers the `electrust_ui` extension. Its `bootstrap.js` installs
   `console`, `setTimeout`/`setInterval` (on top of deno_core's native timers),
   `performance.now` and `globalThis.__electrust` (the event bridge).
3. `load_bundle_file("packages/app-ui/dist/app.js")` evaluates the self-contained ES
   module. React creates instances, the `HostConfig` queues
   `createNode`/`setText`/`appendChild` commands, and `resetAfterCommit` sends **one
   array** to `op_commit_ui_batch(window, batch)`. If the top-level code throws, loading
   fails. JS stack traces are mapped through the external map that the bundle's
   `sourceMappingURL` names (`app.js.map`), which `UiRuntime`'s module loader reads from
   disk. Without the map, frames point into the bundle.
4. The op deserializes it (`#[serde] UiBatch`) and pushes a `HostMessage::Batch` onto
   the `HostQueue`, the same ordered queue that carries window open/close requests.
5. When the main window is created (`resumed`), `app-shell` drains the queue, applies
   each batch to its window's `SceneTree` and requests a redraw.
6. On `RedrawRequested`, three steps run in order:
   1. `compute_layout(viewport)`, only if something changed or the viewport changed.
   2. `paint(scene, scale)`: re-encodes only the nodes whose drawing changed (ADR-013) and composes the frame from cached per-node fragments.
   3. `Gpu::render`: Vello renders to an intermediate texture, which is blitted to the swapchain and presented with `queue.present`.

### 2. Interaction (full loop)

```
winit MouseInput(Released) ─► SceneTree::hit_test(x, y, Click)
  ─► UiRuntime::dispatch_event(UiEvent{window, target, kind:"click", ...})
  ─► __electrust.dispatchEvent ─► that window's root ─► instances.get(target).props.onClick
  ─► reconciler.discreteUpdates(handler) + flushSyncWork()   (synchronous commit)
  ─► resetAfterCommit ─► op_commit_ui_batch(window, [...])  (1 V8→Rust crossing per root)
  ─► app-shell.sync() ─► apply_batch ─► request_redraw ─► layout + paint
```

Because the update runs at *discrete* priority, React commits before control returns to
Rust. The update therefore lands in the same winit iteration as the click.

### 3. Event loop and threading

* **Everything runs on the main thread.** macOS requires windows on the main thread,
  and `JsRuntime` is `!Send`. With no threads, the hot path needs no locks (`Rc<RefCell>`).
* In `about_to_wait`, `app-shell` runs `tokio.block_on(yield_now(); poll_event_loop)`, a
  **non-blocking** turn. The `yield_now` lets Tokio fire expired timers.
* While JS still has pending work (`JsLoopState::Busy`), the loop wakes again after 4 ms
  (`ControlFlow::WaitUntil`). When JS is idle, it uses `ControlFlow::Wait`, so CPU use at rest is 0%.
* **Planned evolution** (Phase 5): move V8 to a dedicated thread, with channels for
  `UiBatch` (to the main thread) and `UiEvent` (to JS), plus an `EventLoopProxy` to wake
  winit. A slow JS handler then can no longer block painting or resizing.

### 4. Windows

* Every window has a JS-allocated `WindowId` (`0` is the main window, opened at
  startup), its own React root (`createRoot({ window })`), its own `SceneTree` with
  root node `0`, and its own input state. Node ids are unique across windows. The JS
  runtime, the React instance, the GPU device and the Vello renderer are shared, which
  is why windows can share state (the demo uses `useSyncExternalStore`).
* JS sends `op_open_window(id, options)` before the window's first batch. The shell
  creates the `SceneTree` at once and the winit window in the next `about_to_wait`, so
  batches always have a tree to land in.
* `unmount()` of a window root sends `op_close_window`. A user close drops the window
  and tree and dispatches `{ window, kind: "closed" }`; the renderer then unmounts that
  root without sending anything back. Closing the main window exits.
* `--headless` keeps one virtual tree per window, laid out at its requested size.

## Decisions (condensed ADRs)

**ADR-001: batching per commit.** One op per node would cost one V8⇄Rust crossing per
mutation. Instead, everything is collected and sent once from `resetAfterCommit`.
Render-phase mutations (`createInstance`, `appendInitialChild`) are queued too; the nodes
stay *detached* until the commit attaches them to an attached parent. React does not tell
the host config when it discards a render, so `resetAfterCommit` drops the commands of
instances created since the previous commit that still cannot reach the root: those
nodes never cross the bridge. `--headless` fails if any native node ends up detached.

**ADR-002: bridge encoding (serde_v8 today, binary later).** `#[serde] UiBatch` is simple
and typed, and it is plenty for the MVP. If profiling demands it, we will switch to a
packed `Uint32Array` plus a string table without changing the protocol's semantics. The
`core-protocol` tests pin the wire format.

**ADR-003: ids allocated in JS.** A monotonic counter in JS avoids round-trips to get
ids. Id `0` (`ROOT_NODE_ID`) is reserved for the native root container.

**ADR-004: full props in `updateProps`.** React 19 no longer computes an `updatePayload`;
`commitUpdate` receives the new props instead. The renderer only crosses the bridge when
something serializable changed: a shallow `style` difference, `testID`, or whether
handlers are present. Handlers never leave JS. They are announced only through
`listeners`, which also lets hit-testing skip non-interactive nodes.

**ADR-005: custom JSX runtime.** `@types/react` already defines `<text>` as an SVG
element. Instead of augmenting the global `JSX`, the package ships a `jsx-runtime` with
its own `JSX` namespace that contains only `<box>` and `<text>`. Apps enable it with
`"jsxImportSource": "@electrust/react-renderer"`. As a side effect, `<div>` is a compile error.

**ADR-006: React Native-style defaults.** `flex-direction: column`, `flex-shrink: 0`.
This is more predictable than CSS for app UIs. A `box` with `display: "grid"` uses CSS
Grid instead (Taffy's grid). Tracks travel as JSON arrays (`[100, "1fr", { min: 50,
max: "2fr" }]`) rather than CSS strings, so the protocol stays typed and `repeat()` is
plain JS (`Array(3).fill("1fr")`); placements are a line number or `{ start, end, span }`.
`rowGap`/`columnGap` override `gap` per axis in flex and grid alike.

**ADR-007: batch errors are not fatal.** `apply_batch` skips invalid commands, logs them
and returns `Vec<EngineError>`, so a corrupt mutation cannot take the UI down.

**ADR-008: self-contained bundle.** Vite in library mode emits a single ES module, with
React included and `process.env.NODE_ENV` replaced through `define`. The native side uses
`load_main_es_module_from_code` with no module loader, so no imports are resolved at runtime.

**ADR-009: a paragraph is one Taffy leaf, shaped by parley.** A `<text>` whose parent is
not a `<text>` (or a bare raw string in a `<box>`) is a *paragraph root*. Its runs and
nested `<text>` spans are *inline*: they stay in the scene tree but never become Taffy
children, so they have no rect and hit-testing stops at the root. `ui-engine/src/text.rs`
owns a `TextEngine` (lazy fontique `FontContext`, parley `LayoutContext`, one shaped
`Paragraph` per root). Paragraphs are re-shaped only when the scene tree marks them
dirty (`setText`, structural changes inside, or a text-shaping style change on the root,
inside it or on an ancestor). Taffy's measure function only re-breaks lines, and after
layout each paragraph is re-broken and aligned at its final content width. The glyph
brush is a span index, so `color` and `opacity` are resolved at paint time and never
re-shape. Opacity is group opacity: `paint.rs` wraps the subtree of every laid-out node
with 0 < `opacity` < 1 in a Vello layer (`push_layer`) blended once, and skips subtrees
with opacity 0. The layer covers the viewport, or only the node's rounded border box when
the node also clips. Only an inline span's own opacity, which cannot have a layer of its
own, is multiplied into its glyph color. `overflow: hidden` draws the node's background
and border, then pushes a `push_clip_layer` with its padding box (radius
`borderRadius - borderWidth`) around its children or glyphs; a node with an empty padding
box skips its content. Taffy gets `Overflow::Hidden`, so such a flex item can shrink below
its content. `paint.rs` passes parley's fonts straight to `Scene::draw_glyphs`: parley 0.14
and Vello 0.12 share `peniko`, `skrifa` and `FontData`. `display: none` maps to Taffy's
`Display::None`, and `collect_rects` gives the hidden subtree no rect at all, so paint and
hit-testing skip it without special cases; a hidden nested `text` contributes no runs to
its paragraph. React's Suspense hides subtrees this way (`hideInstance`), as React DOM does.

**ADR-010: native-owned scrolling.** A `box` with `overflow: "scroll"` lays out like
`overflow: hidden` (Taffy `Overflow::Scroll` with a scrollbar width of 0) and clips the
same way. Its scroll offset lives in `SceneTree`, not in Taffy or React: `collect_rects`
reads the range from Taffy's `scroll_width`/`scroll_height`, clamps the offset into it and
shifts the container's descendants by minus the offset, so paint and hit-testing need no
scroll logic. Changing an offset only re-collects rects (`rects_dirty`), never re-runs
Taffy. Wheel input never waits on JS: `app-shell` converts the delta (40 px per line,
pixel deltas to logical px) and calls `SceneTree::scroll_by`, which moves the deepest
container under the pointer that can still move and chains outwards at the edges.
`scrollTo` is a command resolved after the next layout, so it can reach content added in
the same batch; React sends it with `scrollTo(ref.current, { x, y })`. Every offset that
moves (input, `scrollTo` or clamping) is queued, and after layout the shell sends one
`scroll` event (`scrollX`, `scrollY`) per moved container that listens (`onScroll`).
There are no drawn scrollbars yet.

**ADR-011: positioning, sibling-scoped `zIndex`, and hit-testing that follows paint.**
`position: "absolute"` maps to Taffy's `Position::Absolute`, and the offsets (`top`,
`right`, `bottom`, `left`, else the `inset` shorthand) to `inset`. As in React Native and
Yoga, an absolute node's containing block is always its parent's padding box, never the
nearest positioned ancestor as in CSS. `zIndex` orders a node among its siblings only:
there are no CSS stacking contexts, so a node is always painted with its parent's
subtree. `SceneTree::children_in_paint_order` is the single source of that order (stable
sort by `zIndex`, borrowed when no child sets it): `paint.rs` draws children in it and
`hit_path` searches them in reverse, so what is drawn on top is what is hit. `hit_path`
is a depth-first search that does not require a parent to contain the point, so content
outside its parent (an absolute badge, an overflowing child) can be clicked. It carries
the intersection of the padding boxes of clipping ancestors (`clips_content`:
`overflow: "hidden"` or `"scroll"`, the same rule paint uses) and skips whatever is
outside it. Clip tests use rectangles, not rounded corners. The cost is O(n) per hit
test instead of O(depth); per-subtree bounds can restore pruning if profiling asks for it.

**ADR-012: box decorations: radii, shadows and gradients.** `boxShadow`, gradients
(`backgroundImage`, and `borderColor` as a gradient) accept either an object or a CSS
string. Strings are parsed in `core-protocol/src/css.rs`, a hand-written parser for exactly
these grammars (hex colors, px lengths, percentages, angles, gradient keywords), so
`ui-engine` only ever sees typed values and a bad string fails the batch like any other bad
value. Serialization always emits the object form. Per-corner radii (`borderRadius` as a
number or object, plus `border*Radius` longhands) are fitted as CSS does in
`ui-engine/src/shapes.rs`: when adjacent corners overflow a side, all radii shrink by one
factor. Kurbo's own per-corner clamp would not keep their proportions. `paint.rs` draws
each node as outer shadows, `backgroundColor`, `backgroundImage`, inset shadows, border,
then content. Outer shadows sit in a clip layer that excludes the border box (even-odd), so
translucent backgrounds do not show them; inset shadows sit in a clip layer of the padding
box and use Vello's inverted blurred rounded rect. Blur is Vello's analytic gaussian with
a standard deviation of half the CSS blur. It takes one radius, so a blurred shadow on a
box with different corners uses their mean; `blur: 0` shadows use the exact shape. A
translucent clipping node with outer shadows uses a viewport-sized group so the shadows
survive. Gradients (`ui-engine/src/gradient.rs`) are laid out in the border box, not the
padding box as CSS `background-origin` would, so background and border gradients line
up. Stops are interpolated in premultiplied sRGB, and an elliptical radial gradient is a
circular peniko gradient scaled by its brush transform. The React renderer compares style
values structurally, so inline shadow or gradient objects do not resend props on every
render.

**ADR-013: damage tracking with a cached drawing per node.** `SceneTree::paint` takes
`&mut self` and keeps, per painted node, the fragment of what the node draws itself
(shadows, backgrounds, border, and a paragraph root's clip and glyphs) in
`paint_cache`. Fragments are encoded in coordinates local to the node's border box at
scale 1, and each frame is composed by walking the tree and appending them with
`Scene::append` under `scale * translate(origin)`. Opacity groups and the clips of boxes
with children depend on absolute position and the viewport, so they are encoded during
composition, never cached. Scrolling, layout shifts that keep a node's size, `zIndex`
changes and DPI changes therefore re-encode nothing. A fragment is re-encoded when the
node is in `paint_dirty`, has no entry, or its size or paragraph content box changed.
Marks come from `updateProps` (an inline span marks its paragraph root), a change of
`color` (the whole subtree, since it is inherited by glyphs and color-less shadows),
re-shaped paragraphs and moving an attached subtree to a new parent; `destroy_subtree`
releases entries. **A style property that a node reads from another node must add a
mark**, as `color` does, or the cache shows stale pixels; the equivalence test in
`damage_tests.rs`, which compares every step of a scripted session with a full repaint,
should gain a step for it. Subtrees are not cached as a whole: that would copy each
encoding once per ancestor, and composition is already a plain memcpy per node.
`paint_encodes()` counts fragment encodings for tests and diagnostics.

**ADR-014: bundled fonts.** `registerFont(face)` crosses the bridge through its own op,
`op_register_font`, not as a `UiCommand`: fonts are app-wide, while batches belong to one
window and to React commits. It goes through the same ordered `HostQueue`, so fonts
registered before `render()` are loaded before the first batch is applied. `core-protocol`
rejects descriptors whose `src` is absolute or contains `..`. File I/O stays in
`app-shell` (`fonts.rs`): `src` is resolved against the bundle's directory and read
synchronously when the queue is drained (fonts are small, local and registered at
startup). The bytes are wrapped once in `ui_engine::FontData` (an `Arc`-backed blob) and
registered in every window's fontique collection, and in windows opened later, without
copying. fontique looks up registered families before system ones, so a registered
family shadows an installed font of the same name. Registering marks every paragraph
dirty, so text shaped earlier with a fallback is re-shaped. Load errors are logged, never
fatal, in line with invariant 8.

**ADR-015: text caches.** The TASKS item asks for a cache keyed by (text, style, max
width). Shaping does not depend on width, so `ui-engine/src/text.rs` splits that key in
two. The **shaping cache** (one per window's text engine, 1024 entries, least recently
used evicted) maps a `ShapeKey` (the text plus the shaping style of the root and of each
span, with its byte range) to a shaped layout broken with no width limit. Paragraphs with
the same key, including one that React destroys and creates again, clone that layout
instead of shaping. Glyph runs carry brush *indices*, and colors and opacity are resolved
per node at paint time, so they are not part of the key. The **line-break memo** lives in
each paragraph: it keeps the sizes measured at its last four widths, and the width and
alignment its lines are currently broken at. parley aligns lines while breaking them, so
the final break after layout is skipped only when both match. Registering a font clears
the shaping cache, since cached layouts may have resolved a family to a fallback.
`SceneTree::text_builds()` counts shaping passes and `text_line_breaks()` counts breaking
passes, so tests can check that work was skipped.

**ADR-016: international text.** `direction` is paragraph-level, because parley takes one
base direction per layout. Unlike `textAlign`, it is inherited (as in CSS), so it is
resolved from the paragraph root and its ancestors, and it is part of the shape key. The
default `auto` (first strong character) keeps the earlier behavior instead of CSS's
`ltr`. `lang` is per span: `core-protocol` checks only the BCP 47 shape, and the text
engine passes it to parley as a locale for Han unification and language-specific
shaping. parley keeps only language, script and region, so a tag it cannot keep is
logged and ignored rather than rejected. The implicit `emoji` family comes from parley
itself: it queries the span's families and then the `emoji` generic for every emoji
cluster. Appending `emoji` to every family list would also pull digits, `#` and `*` into
the emoji font. Color glyphs (COLR, sbix, CBDT) are drawn by Vello in their own colors,
so the brush alpha that fades outline spans does not reach them: a color-font run in a
span with opacity below 1 is drawn opaque into its own layer at that opacity. Tests that
need system fonts (emoji, Arabic, CJK) skip with a message when none covers the text;
Ubuntu CI installs Noto Color Emoji and Noto CJK so they run there too.

**ADR-017: text selection.** Each `SceneTree` (one per window) holds at most one
selection, as a parley `Selection` in one paragraph. That is byte offsets plus
affinities, never a reference into layout data, so it survives cached layout clones,
re-breaking and bidi reordering, and it is resolved against the current layout when it
is queried or painted. Offsets cross the bridge as UTF-16 (JS string indices).
`setSelection` is queued like `scrollTo` and resolved after the next layout, so it can
target a paragraph created in the same batch. After every layout the selection is
cleared if its paragraph is gone, hidden or no longer `userSelect: "text"`, and clamped
to changed text. One helper (`update_selection`) makes every change: it marks the old
and new paragraph roots for repainting (the highlight and caret are part of the root's
cached drawing, between its border and glyphs) and records changes for
`selectionChange`, except those caused by `setSelection`. `selectionColor` and
`caretColor` are inherited, so a change marks the paragraph roots below the node.
Pointer handling for hover, pointer events and selection lives in
`app-shell/src/input.rs` (`PointerInput`). It returns the events to send, so the
windowed and headless paths share it and it is unit-tested without winit or V8. A drag
captures the pointer: it freezes hover, which is recomputed when the drag ends, and
disables wheel scrolling.

## Subsystem status

| Subsystem | Status |
|---|---|
| Protocol + wire format tests | ✅ |
| deno_core extension, timers, console, event bridge | ✅ (round-trip test) |
| SceneTree + Taffy + hit-testing | ✅ (unit tests) |
| Painting per-corner rounded rectangles, borders, box shadows, linear and radial gradients, group opacity and `overflow: hidden` clipping (Vello layers) | ✅ basic |
| Scroll containers: wheel/trackpad input, `onScroll`, `scrollTo` | ✅ basic, no scrollbars or momentum yet |
| Text: parley shaping, inline spans, wrapping, alignment, glyphs via `draw_glyphs` | ✅ system fonts only, no bundled fonts or selection yet |
| click / pointer down/up / enter/leave / scroll events | ✅ basic, no bubbling |
| HMR, asset bundling, accessibility | ⏳ Phase 5 |

## Toolchain requirements

* Rust **≥ 1.96**, required by parley 0.14 (deno_core 0.413 also needs a recent compiler for `TypeId::of` in a `const` context). Tested with 1.100.1.
* Node ≥ 22, pnpm 12.
* The first build downloads V8's prebuilt static library (the `v8` crate), about 100 MB.

## Useful commands

```bash
pnpm install && pnpm build                       # bundle → packages/app-ui/dist/app.js
cargo run -p app-shell                           # window
cargo run -p app-shell -- --headless             # smoke test without a GPU (CI)
cargo run -p app-shell -- --headless --render-png out/   # also write PNG frames (needs a GPU)
ELECTRUST_DUMP_TREE=1 cargo run -p app-shell     # print the tree on every frame with changes
RUST_LOG=debug cargo run -p app-shell            # verbose logs (includes JS console.*)
cargo test --workspace && pnpm typecheck
```
