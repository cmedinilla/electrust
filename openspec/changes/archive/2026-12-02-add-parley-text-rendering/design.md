# Design

## Context

See `proposal.md` for the motivation. Current state that constrains the approach:

- `ui-engine` mirrors **every** scene node into a `TaffyTree<TextContext>`. Each `rawText`
  is a Taffy leaf measured by `text::measure` (fixed `0.55 em` advance), and each `text`
  node is a wrapping flex row of those leaves (`layout::to_taffy`).
- `SceneTree::compute_layout` already re-resolves the inherited `fontSize` of every run
  before calling `compute_layout_with_measure`. `paint.rs` draws one translucent bar per run.
- `hit_test.rs` descends through children that have a rect in `SceneTree::rects`.
- `vello 0.12` and `parley 0.14` resolve to the same `peniko 0.6.1`, `skrifa 0.49` and
  `linebender_resource_handle::FontData`. A parley run's font can therefore be passed
  straight to `Scene::draw_glyphs`.
- Everything runs on the main thread: no `Send`/`Sync` requirements on the text engine.

## Goals / Non-Goals

**Goals:**
- One shaping engine (parley) feeding both Taffy measurement and Vello painting, so
  measured and painted text can never disagree.
- Resizing must not re-shape: shaping only re-runs when text or text style changes.
- Color and opacity changes must not re-shape either; they are resolved at paint time.
- Keep `ui-engine` free of window, V8 and GPU-device knowledge, as today.

**Non-Goals:**
- Pixel snapping or hinting of glyph positions (Vello does not hint).
- Shaping at physical scale. Text is shaped in logical px and scaled at paint time.
- A shared font cache across windows (there is one window).
- Bundled fonts, inline boxes, selection: see proposal, out of scope.

## Decisions

### D1. parley over cosmic-text
parley shares `peniko`/`skrifa`/`FontData` with Vello 0.12, so there is no second font
stack, no glyph-id translation and no extra copy of font blobs. Its ranged builder maps
directly onto "one paragraph, many styled spans". cosmic-text would bring its own
`swash`-based rasterization path and `fontdb`, which duplicates what Vello already does.

### D2. Text engine owned by `SceneTree`, inside `ui-engine`
`text.rs` becomes a `TextEngine` with the parley `FontContext` (created lazily on the
first paragraph, because scanning system fonts takes time), a `LayoutContext`, and
`paragraphs: HashMap<NodeId, Paragraph>` keyed by paragraph root. `SceneTree` owns it
next to the `TaffyTree`.
*Alternative:* a separate `text-engine` crate. Rejected for now because nothing else
consumes it; it can be extracted later without changing behavior.

### D3. A paragraph is one Taffy leaf; inline nodes leave Taffy
Every scene node keeps its Taffy node, but a node is **inline** when it has a `text`
ancestor, or when it is a `rawText` whose parent is a `text`. Inline nodes are never
attached as Taffy children. The scene-tree mutations (`insert`, `detach`) apply this rule
whenever a node moves, including a paragraph root that becomes nested. The Taffy leaf
of a paragraph root carries `ParagraphRef(NodeId)` as its measure context. A bare
`rawText` (no `text` ancestor) is its own paragraph root (spec: "Bare runs form their
own paragraph").
`TaffyTree<TextContext>` becomes `TaffyTree<ParagraphRef>`. The `text` flex-row
default in `to_taffy` is removed, since `text` nodes no longer have Taffy children.

### D4. Building a paragraph
For a dirty paragraph root, walk its subtree in tree order:
- Concatenate `rawText` contents.
- Record one span per nested `text` (byte range + node id).
- Resolve span text styles by inheritance (nearest ancestor, defaults per spec).

Then call `layout_cx.ranged_builder(font_cx, &text, 1.0, false)` with the root's resolved
style as defaults and one `push` per span property that differs from its parent. The
brush type is a `u32` **span index**, not a color, so that:
- color and opacity are looked up from the scene tree at paint time (D6), and
- changing them never re-shapes.

`fontFamily` is passed through parley's CSS-like family list parsing. Generic names map
to fontique generics. `fontWeight`, `fontStyle`, `letterSpacing` and `lineHeight` map to
the matching `StyleProperty`. `lineHeight` uses parley's absolute line height in px.

### D5. Dirty tracking instead of content hashing
`SceneTree` keeps a set of dirty paragraph roots. A paragraph root is added when:
- `setText` changes one of its runs, or
- a node inside it is inserted, moved or removed, or
- `updateProps` changes a **text-shaping** field (`fontSize`, `fontFamily`, `fontWeight`,
  `fontStyle`, `lineHeight`, `letterSpacing`) on the root, on a node inside it, or on any
  ancestor of it.

For the ancestor case, every paragraph root in the updated node's subtree is marked.
`textAlign` changes only re-align; `color` and `opacity` changes only repaint. Before Taffy
runs, every dirty paragraph is rebuilt and its Taffy leaf marked dirty.
*Alternative:* hash content + styles every frame. Rejected because it walks every
paragraph on every layout, even when nothing changed.

### D6. Measure, final line breaking and paint
- **Measure** (Taffy closure): for a definite available width, call
  `break_all_lines(Some(w))` and return `(layout.width(), layout.height())`. For
  min-content and max-content, use `calculate_content_widths()`, cached per paragraph
  until the next rebuild. Known dimensions from styles win, as today.
- **After layout**: each paragraph is re-broken and aligned (`align`, from `textAlign`)
  at its final content-box width. Content box = layout size minus padding and border.
  This keeps `paint` read-only.
- **Paint**: for each line → `PositionedLayoutItem::GlyphRun`, call
  `scene.draw_glyphs(run.font())` with the run's font size, normalized coords, the brush
  resolved from the span index (color × effective opacity) and a transform of
  `scale(dpi) * translate(content_origin)`. Glyph positions come from
  `positioned_glyphs()`. Synthetic italic (`synthesis().skew()`) is applied as a glyph
  transform; synthetic bold uses Vello's embolden if parley requests it.
- `paint` draws a paragraph root's box first, then its glyphs, then skips its inline
  descendants (spec "Text paint order").

### D7. Hit-testing and debug dump follow from D3
Inline nodes get no entry in `rects`, so `hit_path` stops at the paragraph root with no
code change beyond `collect_rects` skipping inline nodes. `debug_dump` prints inline nodes
without a rect.

### D8. Protocol types
New `core-protocol` types:
- `FontWeight(u16)`, decoded from a number in `1..=1000` or the keywords
  `"normal"`/`"bold"`.
- `FontStyle { Normal, Italic }` and `TextAlign { Start, End, Left, Right, Center }`.
- A positive-number check for `lineHeight`, via `try_from`, matching the existing
  `Dimension`/`Color` pattern.

`fontFamily` is a plain `String`; `letterSpacing` is `f32`. The TypeScript `Style` gets
the same fields, with literal unions for the enums.

### D9. Toolchain
parley 0.14 needs Rust 1.96, so `rust-version` goes from 1.91 to 1.96. The docs that state
the minimum version (`README.md`, `AGENTS.md`, `ARCHITECTURE.md`) are updated with it.

## Risks / Trade-offs

- **[CI/headless machines without fonts render no glyphs]** → The spec requires graceful
  behavior. Unit tests assert relative properties (wider text measures wider, a narrow
  width wraps into more lines, glyph count > 0 *only when* a font resolved) instead of
  exact pixel sizes, and log a notice when no system font is found.
- **[Cross-platform layout differences]** (`system-ui` is SF on macOS, Segoe UI on
  Windows, a fontconfig choice on Linux) → Accepted, as on the web. Exact-size tests
  stay out of the suite.
- **[Startup cost of the system font scan]** → `FontContext` is created lazily, and its
  creation time is logged at debug level. If too slow, a follow-up can scan on a
  background thread during bundle load.
- **[Dirty tracking misses a case and shows stale text]** → Unit tests for each trigger
  in D5. `debug_dump` shows paragraph contents for manual checks.
- **[Logical-px shaping looks soft at fractional scales]** → Accepted for now (non-goal).
  Physical-scale shaping is a later change.
- **[parley API churn between minor versions]** → Pinned to `0.14`, and all parley usage
  is confined to `text.rs` and `paint.rs`.
- **[Visual breaking change]** → Apps that styled runs as flex items (for example padding
  on a nested `text`) lose that layout. The demo app does not do this. Documented in the
  `layout` delta.

## Migration Plan

No data or API migration: the protocol only gains optional fields, so existing bundles
keep decoding. Rollback is reverting the change. After it lands:
- remove the placeholder wording from `ARCHITECTURE.md`,
- tick the Phase 3 items covered here in `TASKS.md`.

## Open Questions

- Should a default font be bundled for deterministic headless/CI rendering? That would be
  its own change (it adds an asset and licensing). The tests in this change do not depend
  on the answer.
