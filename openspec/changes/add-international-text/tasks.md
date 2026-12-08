# Tasks

## 1. Protocol

- [x] 1.1 Add `Direction` (`ltr`/`rtl`/`auto`) and `lang` (structural BCP 47 check via `try_from`) to `Style` in `crates/core-protocol/src/style.rs`; add tests for "Direction and language", "Region and script subtags", "Malformed language" and "Unsupported direction"; verify with `cargo test -p core-protocol`
- [x] 1.2 Mirror `direction` and `lang` in `packages/react-renderer/src/protocol.ts` with doc comments, and add both to the style list in `README.md`; verify with `pnpm typecheck`

## 2. Direction and BiDi

- [x] 2.1 Resolve `direction` through inheritance into `ParagraphSource`, call `set_base_direction` in `TextEngine::build`, and make `direction` changes on a root or ancestor mark paragraphs dirty; add `FontSource::Empty` tests for "Auto with Hebrew first", "Explicit direction wins" and "Direction from a container"; verify with `cargo test -p ui-engine text`
- [x] 2.2 Add tests for "Start in a right-to-left paragraph", "Left stays left", "Hebrew word in an English sentence" (visual run order per line) and "Numbers in Arabic text"; verify with `cargo test -p ui-engine text`

## 3. Language and fallback

- [x] 3.1 Add `SpanStyle.lang`, inherit it, push `StyleProperty::Locale` (unparseable tags logged and ignored), and include it in the shape key when `add-paragraph-layout-cache` has landed; add a test for "Language on a span" (span ranges carry the locale) and that a `lang` change re-shapes; verify with `cargo test -p ui-engine text`
- [x] 3.2 Rely on parley's implicit `emoji` generic for emoji clusters (appending it in `properties()` turned out redundant; see design); add font-availability helpers that skip with a message; add tests for "Family emoji", "Emoji in a Latin family", "Arabic in a Latin family", "Japanese and Chinese forms" and that `→` in a Latin family stays in that family; verify with `cargo test -p ui-engine text` on macOS
- [x] 3.3 Add a test for "Japanese sentence in a narrow box" (several lines, no line starting with `。` or `」`); verify with `cargo test -p ui-engine text`
- [x] 3.4 Install `fonts-noto-color-emoji` and `fonts-noto-cjk` in the Ubuntu test job of `.github/workflows/ci.yml` so the font-dependent tests run there too; verify the workflow file with `git diff` and on the PR's CI run

## 4. Color glyphs

- [x] 4.1 In `crates/ui-engine/src/paint.rs`, detect color fonts per glyph run and wrap them in an alpha layer when their span opacity is below 1, keeping brush alpha for outline runs; add paint tests for "Emoji next to colored text" (no brush color applied to the color run) and "Faded emoji span" (layer pushed), skipping when no color emoji font is installed; verify with `cargo test -p ui-engine paint`

## 5. Demo and docs

- [x] 5.1 Add a mixed-script line (Latin, Arabic, Japanese, an emoji) to `packages/app-ui/src/Details.tsx`, with `lang` on the Japanese span; verify with `pnpm build` and by inspecting the details window PNG from `cargo run -p app-shell -- --headless --render-png <scratch dir>`
- [x] 5.2 Add an "International text" entry under "Decisions (condensed ADRs)" in `ARCHITECTURE.md` (paragraph-level inherited `direction`, implicit `emoji`, color glyph opacity), and tick "Emoji / font fallback / BiDi / CJK" in `TASKS.md`; verify with `git diff`
- [x] 5.3 Run `pnpm check && pnpm smoke` and verify both pass

## Workflow follow-up

- Archive the change with `/openspec-archive-change` in the same PR before merging.
- If `add-text-selection` is archived first, rebase the MODIFIED "Paint and text style properties" block onto the archived text.
