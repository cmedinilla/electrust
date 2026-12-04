# Tasks

## 1. Protocol

- [x] 1.1 Add `Overflow { Visible, Hidden }` (kebab-case) and `Style.overflow: Option<Overflow>` with `skip_serializing_if` in `crates/core-protocol/src/style.rs`; verify with wire-format tests in `core-protocol` that `"hidden"` and `"visible"` decode, `"scroll"` fails, and an absent field serializes nothing (`cargo test -p core-protocol`)
- [x] 1.2 Mirror it as `overflow?: "visible" | "hidden"` in `packages/react-renderer/src/protocol.ts`; verify with `pnpm typecheck`
- [x] 1.3 Add `overflow` to the style list in `README.md`; verify the documented list matches the `Style` fields

## 2. Layout

- [x] 2.1 Map `overflow: "hidden"` to `Overflow::Hidden` on both axes in `to_taffy` (`crates/ui-engine/src/layout.rs`); verify with a `ui-engine` test that a `flexShrink: 1` item with hidden overflow in a 100px row is 100px wide, and at least 300px with visible overflow when its child is 300px wide

## 3. Clipping in paint

- [x] 3.1 Confirm PR #5 (`real-opacity-layers`) is merged and `paint.rs` on `main` has the enter/leave traversal; verify by reading `SceneTree::paint` and adjust the following tasks if it differs
- [x] 3.2 Extend `paint_tests::draws` to tell clip layers from opacity layers and to report a layer's clip bounds; verify the existing paint tests still pass
- [x] 3.3 For a laid-out node with `overflow: "hidden"`, draw its background and border, then `push_clip_layer` with the padding-box `RoundedRect` (radius `max(borderRadius - borderWidth, 0)`), draw its glyphs if it is a paragraph root, and pop after its subtree; verify with tests for the child-larger-than-parent, border-outside-the-clip (bounds and radius 6) and nested-clips scenarios, and that a node without `overflow` or with `"visible"` adds no clip
- [x] 3.4 Skip the subtree of a clipping node whose padding box is empty (zero size or border filling it); verify with a test that it encodes no clip and no child draws, and that layers stay balanced
- [x] 3.5 Use the rounded border box instead of the viewport as the opacity layer's shape when the node also clips; verify with a test that a translucent clipping box encodes an opacity layer over its border box containing its background, border and a clip layer with the child
- [x] 3.6 Verify text clipping with a test where a fixed-width `text` with `overflow: "hidden"` encodes its glyph run inside a clip layer (skipped without system fonts, like the other text tests)
- [x] 3.7 Update the `paint` doc comment and `ARCHITECTURE.md` (paint section and status table) to describe clipping; verify `cargo doc -p ui-engine --no-deps` builds without warnings

## 4. Roadmap and integration

- [x] 4.1 Tick "`overflow: hidden` / clipping with Vello layers and radii" in `TASKS.md`; verify the line reads `- [x]`
- [x] 4.2 Run `pnpm check && pnpm smoke`; verify both pass
- [x] 4.3 Render the demo with `--headless --render-png <scratch dir>` after temporarily giving the card `overflow: "hidden"` and a child wider than the card; verify by eye that the child is cut at the card's rounded inner edge, then revert the demo and confirm `git status` shows no change under `packages/app-ui`

## Workflow follow-up

- Archive the change with `/openspec-archive-change` once it is merged, so the `ui-protocol`, `layout` and `rendering` deltas land in `openspec/specs/`.
