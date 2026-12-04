# Tasks

## 1. Group opacity for laid-out nodes

- [x] 1.1 Replace the `walk`-based loop in `paint` (`crates/ui-engine/src/paint.rs`) with an iterative enter/leave traversal that does not descend into a paragraph's inline children; verify existing `ui-engine` tests still pass (`cargo test -p ui-engine`)
- [x] 1.2 Open a `push_layer` (normal blend, alpha = clamped opacity, clip = last layout viewport in physical px) for laid-out nodes with 0 < opacity < 1 and pop it on leave; draw backgrounds and borders at their own alpha (drop the inherited opacity from `to_vello`); verify with a test that a translucent parent with a child encodes one `BEGIN_CLIP`/`END_CLIP` pair around both fills and the colors' alpha is unscaled
- [x] 1.3 Skip nodes with opacity 0 and their subtrees, and add no layer for opacity 1 or unset; verify with tests that an opaque tree has `n_clips == 0`, that a subtree under opacity 0 encodes no draws, and that an out-of-range opacity (e.g. 1.5, -1) is clamped
- [x] 1.4 Add a test where the last nodes of the tree are nested translucent nodes (including a zero-size translucent node with a child) and verify `BEGIN_CLIP` and `END_CLIP` counts match
- [x] 1.5 Update the `paint` doc comment, which still says opacity is folded into colors; verify with `cargo doc -p ui-engine --no-deps` building without warnings

## 2. Text opacity

- [x] 2.1 Fade glyphs by the opacity of the span and its inline ancestors up to (excluding) the paragraph root, instead of `effective_opacity`; remove `effective_opacity` if it has no remaining caller; verify with tests that a paragraph under a translucent box draws glyphs at full alpha inside a layer, and that an inline span with `opacity: 0.5` draws its glyphs at half alpha while the rest stays at full alpha
- [x] 2.2 Update `text_tests.rs::paint_only_updates_do_not_reshape` only if its expectations depend on alpha folding; verify `cargo test -p ui-engine` passes

## 3. Docs and roadmap

- [x] 3.1 Update `ARCHITECTURE.md` (the "opacity (folded into alpha)" row and the text-brush note) to describe group opacity through Vello layers; verify by reading the changed lines against the spec delta
- [x] 3.2 Tick "Real opacity with `push_layer`" in `TASKS.md`; verify the line reads `- [x]`

## 4. Integration checks

- [x] 4.1 Run `pnpm check && pnpm smoke` and verify both pass
- [x] 4.2 Render the demo with `cargo run -p app-shell -- --headless --render-png <scratch dir>` after temporarily giving an overlapping element `opacity: 0.5`; verify by eye that no inner background shows through and that removing the temporary change leaves `git status` clean

## Workflow follow-up

- Archive the change with `/openspec-archive-change` once implementation is merged, so the `rendering` spec delta lands in `openspec/specs/`.
