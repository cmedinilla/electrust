# Proposal

## Why

Electrust cannot display text yet. Every string is measured with a fixed average glyph
advance and painted as a translucent placeholder bar. Any real UI is unreadable, and the
layout of text-heavy screens is wrong. Text is the next blocker on the roadmap (Phase 3).
`parley` 0.14 belongs to the same Linebender stack as Vello and resolves to the same
`peniko`/`skrifa` versions, so glyphs can be shaped and drawn without a second font stack.

## What Changes

- Shape and lay out text with `parley`, using system fonts discovered through `fontique`.
- Compose all string runs under one `<text>` element (including nested `<text>` spans) into
  **one paragraph**, which wraps and aligns as a unit. This replaces the current
  "flex row of runs" approximation. **BREAKING** (visual): the runs of a `<text>` no longer
  get their own layout boxes.
- Use the paragraph as Taffy's measure function: real width/height for a given available
  width, plus min-content and max-content widths.
- Draw real glyphs with Vello's `draw_glyphs`, in the inherited text color, honoring HiDPI
  scale and opacity. Remove the placeholder bars.
- Add text style properties to the protocol (Rust and TypeScript): `fontFamily`,
  `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing`, `textAlign`.
- Inherit text style properties (`color`, `fontSize`, `fontFamily`, `fontWeight`,
  `fontStyle`, `lineHeight`, `letterSpacing`) from ancestors. A nested `<text>` styles its
  own span within the paragraph.
- Cache shaped paragraphs and re-shape only when their text or text style changes. A width
  change only re-breaks lines.
- Make the demo app's labels readable, which is the user-visible acceptance check.

Out of scope (remain in Phase 3 of `TASKS.md`):
- Bundled fonts and an `@font-face` equivalent.
- Inline `<box>` elements inside a paragraph.
- Per-span hit-testing.
- Text selection, caret and editing.
- Guaranteed emoji/CJK/BiDi coverage beyond what parley and the installed system fonts provide.

## Capabilities

### New Capabilities
- `text`: paragraph composition from `<text>` subtrees, style resolution and inheritance,
  font resolution, shaping and line breaking, alignment, and the paragraph cache.

### Modified Capabilities
- `ui-protocol`: the text style properties grow from `color`/`fontSize` to the full set above.
- `layout`: text is measured by shaping instead of the fixed-advance approximation. A
  `<text>` element becomes a single layout leaf instead of a wrapping row of runs. The
  "Inherited font size" requirement is generalized to all text style properties.
- `rendering`: glyph rendering replaces the "Placeholder text" requirement.
- `hit-testing`: string runs inside a paragraph have no hit area of their own; hits resolve
  to the paragraph's `<text>` element or its ancestors.
- `scene-tree`: the debug dump shows a paragraph's runs without layout rects.

## Impact

- **Code:**
  - `crates/ui-engine`: `text.rs` becomes a parley-based text engine; changes in
    `scene_tree.rs` (Taffy mirroring of `<text>` subtrees, invalidation), `layout.rs`
    (measure), `paint.rs` (glyph drawing), `hit_test.rs` and the debug dump.
  - `crates/core-protocol`: `style.rs` gains new fields and enums, plus wire-format tests.
  - `packages/react-renderer/src/protocol.ts`: mirrors the new `Style` fields.
  - `packages/app-ui`: no API change. Labels become readable.
- **Dependencies:** adds `parley = "0.14"` to `ui-engine`. It shares `peniko 0.6.1` and
  `skrifa 0.49` with `vello 0.12`.
- **Toolchain:** parley 0.14 requires Rust 1.96. The workspace `rust-version` rises from
  1.91 to 1.96; the current toolchain is 1.100.1.
- **Platforms/CI:** text output depends on installed system fonts. Headless or CI machines
  without fonts render no glyphs; see `design.md` for how tests stay deterministic.
- **Performance:** shaping is more expensive than the approximation. The paragraph cache
  keeps re-layout on resize down to line breaking.
