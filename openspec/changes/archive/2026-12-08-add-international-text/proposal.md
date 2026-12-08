# Proposal

## Why

Text today works for left-to-right Latin text and not much more. Mixed Arabic or Hebrew
text has no way to set its paragraph direction, and `textAlign: "start"` cannot follow
it. Emoji may come out as monochrome outlines or notdef boxes when the span's family has
no emoji, because emoji are not part of the fallback chain. CJK text cannot pick the
regional glyph forms (Japanese vs Simplified/Traditional Chinese) because spans carry no
language. These are basic expectations for any desktop UI that shows user content. This
is the open Phase 3 item "Emoji / font fallback / BiDi / CJK".

## What Changes

- **`direction` style property** (`"ltr"`, `"rtl"`, `"auto"`). It is read from the
  paragraph root and inherited from its ancestors. The default `"auto"` keeps today's
  behavior: the base direction comes from the first strong character. Lines are
  reordered with the Unicode Bidirectional Algorithm. `textAlign: "start"`/`"end"`
  follow the resolved base direction, and `left`/`right` stay physical.
- **`lang` style property** (a BCP 47 tag such as `"ja"`, `"zh-Hant"`, `"ar"`). It
  applies per span and is inherited. It drives locale-aware font fallback (Han
  unification) and language-specific shaping. Malformed tags fail to decode, like other
  invalid style values.
- **Emoji.** Every family list ends with an implicit `emoji` generic before system
  fallback. Emoji sequences (ZWJ sequences, skin-tone modifiers, flags, keycaps,
  `U+FE0F` presentation) are shaped as single clusters. Color glyphs (COLR and bitmap)
  are drawn in their own colors, ignoring the span's `color`, and are faded by opacity
  like any other glyph. `emoji` is also accepted as a generic family name in
  `fontFamily`.
- **Script-aware fallback.** Characters that no listed family covers fall back to a
  system font chosen by the character's script and the span's `lang`. This sharpens the
  existing "Font resolution" requirement, which only promised "another installed font".
- **CJK line breaking.** Lines can break between ideographs that have no spaces between
  them, while the Unicode line-breaking rules for closing punctuation are kept. This is
  already what UAX #14 gives; it becomes specified and tested.
- The details window of the demo gains a line of mixed-script text (Latin, Arabic,
  Japanese and an emoji), so `--render-png` exercises the feature.

Out of scope: vertical writing modes, `word-break`/`line-break` CSS controls, `unicode-
bidi` overrides and isolation controls, per-span `direction`, text justification,
hyphenation, ruby, and font synthesis for scripts with no installed font. A color
`emoji` font is not bundled. Machines without one show monochrome or notdef glyphs, as
"Missing fonts do not fail" already allows.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-protocol`: "Paint and text style properties" adds `direction` and `lang`. Adds a
  requirement for direction and language values.
- `text`: "Text style properties", "Text style inheritance", "Paragraph alignment" and
  "Font resolution" change. Adds requirements for bidirectional reordering, emoji
  clusters, language-aware glyph selection and CJK line breaking.
- `rendering`: adds a requirement for color glyphs.

## Impact

- `crates/core-protocol/src/style.rs`: `Direction` enum and `lang: Option<String>` with a
  BCP 47 shape check. Wire tests. `protocol.ts` mirror.
- `crates/ui-engine/src/text.rs`: `SpanStyle.lang`, `ParagraphSource.direction`,
  `StyleProperty::Locale` and `builder.set_base_direction`. The implicit `emoji` generic
  comes from parley's font selection for emoji clusters. `scene_tree.rs`: inheritance of the new properties, and
  re-shape triggers for them.
- `crates/ui-engine/src/paint.rs`: color glyph runs. Vello's `draw_glyphs` already
  handles COLR and bitmap fonts. The work is making span opacity apply to them (a layer
  instead of brush alpha) and checking that bitmap emoji scale at HiDPI.
- `packages/app-ui/src/Details.tsx`: the mixed-script line.
- Tests that need emoji or CJK system fonts check for them first and skip with a log
  line when they are missing, like the existing `fonts_available()` tests. BiDi tests
  need no fonts: direction analysis works with `FontSource::Empty`.
- Overlaps with `add-text-selection` only in the MODIFIED "Paint and text style
  properties" (ui-protocol) block. Whichever change
  is archived later rebases those blocks.
