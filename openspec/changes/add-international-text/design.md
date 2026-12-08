# Design

## Context

- parley 0.14 already runs bidi analysis (`BaseDirection::Auto` by default, set through
  `RangedBuilder::set_base_direction`), UAX #14 line breaking, script itemization and
  per-script fallback through fontique. It accepts `StyleProperty::Locale` per range.
- fontique knows the `emoji` generic family (`GenericFamily::Emoji`, mapped per backend:
  fontconfig `emoji`, Apple Color Emoji, Segoe UI Emoji).
- Vello 0.12's `draw_glyphs` checks for COLR/CPAL tables or bitmap strikes and draws
  color glyphs itself (`try_draw_colr`). The brush is used only for outline glyphs.
- Inline span opacity is applied today by multiplying it into the brush alpha
  (`paint.rs`). That does not reach color glyphs, which ignore the brush.
- `SpanStyle` (text.rs) feeds both `properties()` and, after
  `add-paragraph-layout-cache`, the `ShapeKey`. New shaping fields must go into both.

## Goals / Non-Goals

**Goals:**
- Make the existing parley capabilities reachable from the protocol (`direction`,
  `lang`) and on by default (emoji fallback).
- Specify and test what parley already does (bidi reordering, CJK breaks), so
  regressions show up on upgrades.

**Non-Goals:**
- Writing our own bidi or line breaker.
- Bundling an emoji or CJK font (size: Noto Color Emoji is about 10 MB).

## Decisions

### `direction` is paragraph-level and inherited

parley takes one base direction per layout, so `direction` is read from the paragraph
root after inheritance, like `textAlign` but inherited (CSS `direction` inherits, and
setting it on a container is the common case). It is stored on `ParagraphSource`, not on
`SpanStyle`. Changing it on the root or on an ancestor marks the paragraph dirty
(shaping depends on it), using the same ancestor-propagation path as the other inherited
text styles. Default `auto` maps to `BaseDirection::Auto`, which is today's behavior,
so nothing changes for existing apps.

Alternative considered: CSS's default of `ltr`. That would change how paragraphs that
start with an RTL character are laid out today, for no benefit in a desktop runtime.

### `lang` is a per-span string validated in `core-protocol`

`Style.lang: Option<String>` passes a structural BCP 47 check (subtags 1–8 alnum, first
alphabetic) in a `try_from`, so a typo fails at decode time like every other invalid
style value. In `ui-engine`, it is parsed into parley's `Language` (`icu_locale_core`
re-export via parley's `Language`). A tag that passes the structural check but that ICU
rejects is logged at `debug` and treated as unset. This cannot be a decode error,
because ICU's grammar is stricter than ours.

`SpanStyle.lang: Option<String>` is pushed as `StyleProperty::Locale`. It becomes part of
the shape key automatically, because the key is derived from `SpanStyle`.

### Implicit `emoji` in every family list (provided by parley)

parley 0.14 already queries the span's families followed by `GenericFamily::Emoji` for
every emoji cluster (`select_font` in `parley/src/shape/mod.rs`), and its cluster
segmentation keeps emoji sequences together. That is the specified order, so the engine
appends nothing. Tests pin the behavior so that a parley upgrade cannot drop it silently.

Discovered during implementation: the first plan was to append `, emoji` to every family
list in `properties()`. That is redundant for emoji, and harmful for the other clusters,
because emoji fonts also map digits, `#` and `*` (keycap bases) and would join their
fallback chain. Listed families still come first, so a listed text font that has a
monochrome outline for an emoji keeps it, as in the specified order.

Alternative considered: relying on script fallback alone. Emoji are script `Zyyy`
(Common), so fallback keeps them in the span's font whenever it has any outline for them,
and otherwise picks any covering font, not necessarily the color one.

### Span opacity for color glyphs

For glyph runs whose font has COLR or bitmap data (the same check Vello does:
`font.colr().is_ok() && font.cpal().is_ok() || !font.bitmap_strikes().is_empty()`, via
skrifa) and whose span opacity is below 1, paint wraps the run in a `push_layer` with
that alpha, clipped to the run's bounds. Outline runs keep the cheaper brush-alpha path.
Group opacity (`opacity` on the paragraph root or its ancestors) already uses layers and
covers color glyphs with no change.

### Testing strategy

- BiDi, base direction and alignment: `FontSource::Empty` (or the bundled fixture font
  from `add-bundled-fonts` if it has landed). parley produces runs with bidi levels
  without glyph coverage. Assert `run.is_rtl()` and the visual order of run text ranges
  per line.
- Emoji, Arabic joining and CJK: need system fonts. Add helpers like `font_for("emoji")`
  and `covers('あ')` that query the fontique collection and skip the test with an
  `eprintln!` when nothing matches. macOS CI has Apple Color Emoji and Hiragino/PingFang.
  On Ubuntu, `fonts-noto-color-emoji` and `fonts-noto-cjk` are installed in the CI
  workflow's test job so these run there too.
- CJK breaking: assert the line count and that no line's first cluster is `。`/`」`.

## Risks / Trade-offs

- [Installing Noto CJK on Ubuntu CI adds time] → only in the job that runs `cargo test`.
  The packages are cached by the runner image's apt mirror. If it is too slow, drop it
  and rely on the macOS job.
- [The emoji family takes over symbols like `©` or `→`] → these are not emoji
  clusters (text presentation by default), so parley does not add the emoji family for
  them. Covered by a test that `→` in a Latin family stays in that family.
- [ICU language parsing increases binary size] → parley already depends on
  `icu_locale_core`, so there is no new dependency.
- [Bitmap emoji (sbix/CBDT) are raster images] → drawn by Vello at the nearest strike
  and scaled. They may look soft at large sizes. This is acceptable and matches
  browsers on Linux.
