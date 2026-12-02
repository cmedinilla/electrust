# Tasks

## 1. Toolchain and dependency

- [x] 1.1 Bump `rust-version` to `1.96` in the root `Cargo.toml` and in the version statements of `README.md`, `AGENTS.md` and `ARCHITECTURE.md`. Verify: `cargo check --workspace` passes and `grep -rn "1\.91" *.md Cargo.toml` finds nothing.
- [x] 1.2 Add `parley = "0.14"` to `[workspace.dependencies]` and to `crates/ui-engine/Cargo.toml`. Verify: `cargo tree -p ui-engine -d` shows no duplicate `peniko`, `skrifa` or `linebender_resource_handle`.

## 2. Protocol: text style properties

- [x] 2.1 In `core-protocol/src/style.rs`, add `font_family: Option<String>`, `font_weight: Option<FontWeight>` (number `1..=1000` or `"normal"`/`"bold"`), `font_style: Option<FontStyle>`, `line_height: Option<f32>` (positive only, rejected otherwise), `letter_spacing: Option<f32>` and `text_align: Option<TextAlign>`, and export the new types from `lib.rs`. Verify: new unit tests cover keyword and numeric weights, weight `0` rejected, `"italic"`, `"justify"` rejected and a negative `lineHeight` rejected; `cargo test -p core-protocol` passes.
- [x] 2.2 Mirror the fields in `packages/react-renderer/src/protocol.ts` (`fontWeight: number | "normal" | "bold"`, `fontStyle: "normal" | "italic"`, `textAlign: "start" | "end" | "left" | "right" | "center"`, `fontFamily: string`, `lineHeight: number`, `letterSpacing: number`). Verify: `pnpm typecheck` passes, and a `<text style={{ textAlign: "justify" }}>` in a scratch file is a type error.

## 3. Paragraph structure in the scene tree

- [x] 3.1 Introduce the inline-node rule (D3). Replace `TaffyTree<TextContext>` with `TaffyTree<ParagraphRef>`. Never attach inline nodes (nodes with a `text` ancestor, and `rawText` under a `text`) as Taffy children, including when an existing paragraph root is moved under a `text`. Remove the `text` flex-row default from `layout::to_taffy`. Verify: unit tests check that `<text>` with two runs is a single Taffy leaf, that moving a `text` into another `text` detaches it from Taffy, and that a bare `rawText` in a `box` stays a leaf.
- [x] 3.2 Add dirty paragraph tracking (D5) for `setText`, insert/move/remove inside a paragraph, and text-shaping `updateProps` on the root, inside it or on an ancestor. `color`, `opacity` and `textAlign` changes do not mark a paragraph for reshaping. Verify: one unit test per trigger asserts the dirty set, and a `color` change leaves it empty.
- [x] 3.3 Make `collect_rects` skip inline nodes and make `debug_dump` print inline nodes without a rect. Verify: the existing `builds_tree_lays_out_and_hit_tests` test is updated so that `hit_test` over a run inside a clickable box returns the box and the run has no `layout_rect`. `pnpm smoke` passes and its dump shows runs without `@ (...)`.

## 4. Text engine (parley)

- [x] 4.1 Rewrite `ui-engine/src/text.rs` as `TextEngine`, with a lazily created `FontContext` (creation time logged at debug level), a `LayoutContext` and `paragraphs: HashMap<NodeId, Paragraph>`. Build paragraphs from the subtree walk with resolved, inherited span styles and a `u32` span-index brush (D4), and drop a paragraph when its root is destroyed. Verify: unit tests build `<text>Hello <text style={{fontWeight:"bold"}}>world</text>!</text>` into one paragraph with content `Hello world!` and two spans, and check that defaults resolve to 16 px / 400 / `system-ui`.
- [x] 4.2 Plug `TextEngine` into `compute_layout_with_measure`: definite width → break and measure; min-content/max-content → cached content widths; known dimensions win. After layout, re-break and align each paragraph at its final content-box width (padding and border removed). Verify: tests (skipped gracefully when no system font resolves) assert that a longer string measures wider, that a narrow container wraps `"hello world"` into 2 lines, that `"one\ntwo"` has 2 lines, that `padding: 8` adds 16 to both dimensions, and that a resize re-breaks without rebuilding (rebuild counter unchanged).
- [x] 4.3 Map `fontFamily` (comma list + generics), `fontWeight`, `fontStyle`, `lineHeight` (px) and `letterSpacing` to parley style properties, and `textAlign` to parley alignment. Verify: tests show that `lineHeight: 30` gives a single-line height of 30, that `letterSpacing: 2` widens a 5-character string by about 10 px, that `textAlign: "center"` places a short line near the center of a wide box, and that `"NotInstalled, monospace"` resolves without error.
- [x] 4.4 Handle the no-font case: with a `FontContext` that has no fonts, layout and paint still succeed and log one notice. Verify: a unit test that uses an empty font collection runs `compute_layout` and `paint` without panicking.

## 5. Glyph painting

- [x] 5.1 In `paint.rs`, replace the placeholder bars with `draw_glyphs` per glyph run (D6): font, size, normalized coords, transform `scale(dpi) * translate(content origin)`, synthetic italic skew, and the brush resolved from the span index as color × effective opacity. Draw glyphs after the paragraph root's box, and skip its inline descendants in the walk. Verify: a unit test paints a paragraph into a `vello::Scene` and asserts that the scene encoding is non-empty when a font resolved. The demo labels show in the offscreen render check (5.2).
- [x] 5.2 Add an offscreen render check under `crates/app-shell` (a `--render-png <dir>` flag alongside `--headless`, reusing the GPU path without a window) that writes the initial frame and the frame after 3 clicks. Verify: running it on macOS produces PNGs where "Electrust counter", "Clicks: 3", "Reset" and "Increment" are readable, checked by viewing the images.

## 6. Integration and documentation

- [x] 6.1 Remove the placeholder-text wording from `ARCHITECTURE.md` (subsystem status table, `text.rs` mention) and describe the paragraph model and the parley engine. Tick the covered Phase 3 items in `TASKS.md`. Verify: `grep -n "placeholder" ARCHITECTURE.md` finds no text-related hits.
- [x] 6.2 Run the full suite. Verify: `pnpm check` (fmt, clippy `-D warnings`, tests, typecheck, `openspec validate --all --strict`) and `pnpm smoke` both pass, and `openspec validate add-parley-text-rendering --strict` passes.
- [ ] 6.3 Manual window check with `pnpm start`. Verify: labels are readable and crisp on a Retina display, the counter text updates on each click, resizing re-wraps text without visible stutter, and the log has no `WARN`/`ERROR`.

## Workflow follow-up

- Archive the change with `/openspec-archive-change` after review, which merges the deltas into `openspec/specs/`.
- After archiving, run `pnpm spec:validate` and check that `openspec/specs/text/spec.md` has its Purpose filled in.
