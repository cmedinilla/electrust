//! Text engine: turns paragraph sources into shaped, line-broken parley layouts.
//!
//! One engine feeds both Taffy measurement and Vello painting, so measured and painted
//! text can never disagree. Paragraphs are keyed by their root node and only rebuilt
//! when the scene tree marks them dirty; width changes only re-break lines.
//!
//! Two caches keep repeated work away:
//! * **Shaping cache** (per engine, LRU): shaped layouts keyed by [`ShapeKey`] (text +
//!   shaping style of every span). Paragraphs with the same key, including ones
//!   destroyed and created again, clone the cached layout instead of shaping. Colors are
//!   not part of the key: glyph runs carry brush *indices*, resolved at paint time.
//! * **Line-break memo** (per paragraph): sizes measured at recent widths, plus the
//!   width and alignment the lines are currently broken at, so repeated measurements
//!   and an unchanged final layout do not break lines again.

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;
use std::time::Instant;

use core_protocol::{Direction, FontFace, NodeId, TextAlign};
use parley::fontique::{self, Blob, Collection, CollectionOptions, FontInfoOverride};
use parley::{
    Alignment, AlignmentOptions, BaseDirection, FontContext, FontFamily, FontStyle, FontWeight,
    Language, Layout, LayoutContext, LineHeight, StyleProperty,
};
use taffy::{AvailableSpace, Size};

pub(crate) const DEFAULT_FONT_SIZE: f32 = 16.0;
pub(crate) const DEFAULT_FONT_FAMILY: &str = "system-ui";
pub(crate) const DEFAULT_FONT_WEIGHT: u16 = 400;

/// Shaped layouts kept by the shaping cache of one window.
pub(crate) const SHAPE_CACHE_CAPACITY: usize = 1024;
/// Recent (width -> size) measurements kept per paragraph.
const SIZE_MEMO_CAPACITY: usize = 4;

/// Fully resolved (inherited + defaulted) shaping style of a span.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SpanStyle {
    pub font_size: f32,
    pub font_family: String,
    pub font_weight: u16,
    pub italic: bool,
    /// Absolute line height in px; `None` = the font's natural line height.
    pub line_height: Option<f32>,
    pub letter_spacing: f32,
    /// BCP 47 tag from `lang`; `None` = no language.
    pub lang: Option<String>,
}

impl Default for SpanStyle {
    fn default() -> Self {
        Self {
            font_size: DEFAULT_FONT_SIZE,
            font_family: DEFAULT_FONT_FAMILY.to_owned(),
            font_weight: DEFAULT_FONT_WEIGHT,
            italic: false,
            line_height: None,
            letter_spacing: 0.0,
            lang: None,
        }
    }
}

/// The shaping-relevant part of a [`SpanStyle`], with floats compared by bit pattern.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct StyleKey {
    font_size: u32,
    font_family: String,
    font_weight: u16,
    italic: bool,
    line_height: Option<u32>,
    letter_spacing: u32,
    lang: Option<String>,
}

impl From<&SpanStyle> for StyleKey {
    fn from(style: &SpanStyle) -> Self {
        // Exhaustive on purpose: a new shaping field must be added to the key too.
        let SpanStyle {
            font_size,
            font_family,
            font_weight,
            italic,
            line_height,
            letter_spacing,
            lang,
        } = style;
        Self {
            font_size: font_size.to_bits(),
            font_family: font_family.clone(),
            font_weight: *font_weight,
            italic: *italic,
            line_height: line_height.map(f32::to_bits),
            letter_spacing: letter_spacing.to_bits(),
            lang: lang.clone(),
        }
    }
}

/// Everything that shaping depends on: two paragraphs with equal keys produce the same
/// layout, brush indices included (brush `i + 1` is span `i`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ShapeKey {
    text: String,
    direction: Direction,
    root: StyleKey,
    spans: Vec<(Range<usize>, StyleKey)>,
}

impl ShapeKey {
    pub(crate) fn new(source: &ParagraphSource) -> Self {
        Self {
            text: source.text.clone(),
            direction: source.direction,
            root: StyleKey::from(&source.root_style),
            spans: source
                .spans
                .iter()
                .map(|(range, style)| (range.clone(), StyleKey::from(style)))
                .collect(),
        }
    }
}

/// A shaped layout, broken once with no width limit, plus its content widths.
struct CachedShape {
    layout: Layout<u32>,
    content_widths: (f32, f32),
    last_used: u64,
}

/// Everything needed to (re)build one paragraph, extracted from the scene tree.
#[derive(Debug, Clone, Default)]
pub(crate) struct ParagraphSource {
    pub text: String,
    /// Base direction, resolved from the paragraph root and its ancestors.
    pub direction: Direction,
    pub root_style: SpanStyle,
    /// Nested spans in pre-order (outer before inner), so inner styles win.
    pub spans: Vec<(Range<usize>, SpanStyle)>,
    /// Brush index -> node that provides color/opacity. Index 0 is the paragraph root,
    /// index `i + 1` is `spans[i]`.
    pub span_nodes: Vec<NodeId>,
}

/// A shaped paragraph. The brush of every glyph run is an index into `span_nodes`.
pub struct Paragraph {
    pub(crate) layout: Layout<u32>,
    pub(crate) span_nodes: Vec<NodeId>,
    pub(crate) text: String,
    /// (min-content, max-content) widths, computed once per build.
    content_widths: (f32, f32),
    /// Recent measurements: (width bits, (width, height)), oldest first.
    size_memo: Vec<(u32, (f32, f32))>,
    /// Width (bits) and alignment the lines are currently broken and aligned at.
    broken_at: Option<(u32, TextAlign)>,
    /// Alignment applied by every line break (parley aligns while breaking).
    align: TextAlign,
}

impl Paragraph {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn line_count(&self) -> usize {
        self.layout.len()
    }

    pub fn width(&self) -> f32 {
        self.layout.width()
    }

    pub fn height(&self) -> f32 {
        self.layout.height()
    }

    /// The paragraph's min-content and max-content widths.
    pub fn content_widths(&self) -> (f32, f32) {
        self.content_widths
    }
}

/// The bytes of a font file. Cloning is cheap and shares the bytes, so every window can
/// register the same file without copying it.
#[derive(Clone)]
pub struct FontData(Blob<u8>);

impl FontData {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(Blob::from(bytes))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for FontData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FontData({} bytes)", self.0.len())
    }
}

/// Where fonts come from. Tests use `Empty` to exercise the no-font path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FontSource {
    System,
    #[cfg_attr(not(test), allow(dead_code))]
    Empty,
}

pub(crate) struct TextEngine {
    source: FontSource,
    /// Created on first use: scanning system fonts is not free.
    fonts: Option<FontContext>,
    layouts: LayoutContext<u32>,
    paragraphs: HashMap<NodeId, Paragraph>,
    builds: u64,
    line_breaks: u64,
    shape_cache: HashMap<ShapeKey, CachedShape>,
    shape_cache_capacity: usize,
    /// Monotonic use counter for LRU eviction.
    shape_clock: u64,
}

impl TextEngine {
    pub(crate) fn new(source: FontSource) -> Self {
        Self {
            source,
            fonts: None,
            layouts: LayoutContext::new(),
            paragraphs: HashMap::new(),
            builds: 0,
            line_breaks: 0,
            shape_cache: HashMap::new(),
            shape_cache_capacity: SHAPE_CACHE_CAPACITY,
            shape_clock: 0,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_shape_cache_capacity(source: FontSource, capacity: usize) -> Self {
        Self {
            shape_cache_capacity: capacity,
            ..Self::new(source)
        }
    }

    /// Drops every cached shaping result (fonts changed, so they may be stale).
    pub(crate) fn clear_shape_cache(&mut self) {
        self.shape_cache.clear();
    }

    #[cfg(test)]
    pub(crate) fn shape_cache_len(&self) -> usize {
        self.shape_cache.len()
    }

    /// Number of line-breaking passes so far.
    pub(crate) fn line_breaks(&self) -> u64 {
        self.line_breaks
    }

    fn ensure_fonts(&mut self) {
        if self.fonts.is_some() {
            return;
        }
        let started = Instant::now();
        let mut fonts = FontContext {
            collection: Collection::new(CollectionOptions {
                shared: false,
                system_fonts: self.source == FontSource::System,
            }),
            source_cache: Default::default(),
        };
        let families = fonts.collection.family_names().count();
        tracing::debug!(
            "font collection ready: {families} families in {:?}",
            started.elapsed()
        );
        if families == 0 {
            tracing::info!("no fonts available: text will be laid out but render no glyphs");
        }
        self.fonts = Some(fonts);
    }

    /// Registers every face in `data` under `face.family`, overriding weight and style
    /// when the descriptor sets them. Registered families win over same-named system
    /// families (fontique looks them up first). Returns the number of faces registered:
    /// 0 means the data is not a font fontique can read.
    pub(crate) fn register_font(&mut self, data: &FontData, face: &FontFace) -> usize {
        self.ensure_fonts();
        let fonts = self.fonts.as_mut().expect("initialized above");
        let info = FontInfoOverride {
            family_name: Some(&face.family),
            weight: face
                .weight
                .map(|w| fontique::FontWeight::new(w.value() as f32)),
            style: face.style.map(|s| match s {
                core_protocol::FontStyle::Normal => fontique::FontStyle::Normal,
                core_protocol::FontStyle::Italic => fontique::FontStyle::Italic,
            }),
            ..Default::default()
        };
        let registered = fonts.collection.register_fonts(data.0.clone(), Some(info));
        // Drop cached blobs of sources that failed to load before; loaded ones stay.
        fonts.source_cache.prune(u64::MAX, true);
        let count = registered.iter().map(|(_, faces)| faces.len()).sum();
        if count > 0 {
            // Cached layouts may have resolved this family to a fallback font.
            self.clear_shape_cache();
        }
        count
    }

    #[cfg(test)]
    pub(crate) fn first_system_family(&mut self) -> Option<String> {
        self.ensure_fonts();
        let fonts = self.fonts.as_mut().expect("initialized above");
        fonts.collection.family_names().next().map(str::to_owned)
    }

    /// Number of paragraph (re)builds so far, i.e. shaping passes.
    pub(crate) fn builds(&self) -> u64 {
        self.builds
    }

    pub(crate) fn get(&self, root: NodeId) -> Option<&Paragraph> {
        self.paragraphs.get(&root)
    }

    pub(crate) fn remove(&mut self, root: NodeId) {
        self.paragraphs.remove(&root);
    }

    /// Stores the paragraph rooted at `root`, shaping `source` unless the shaping cache
    /// already holds a layout for the same text and shaping styles.
    pub(crate) fn build(&mut self, root: NodeId, source: ParagraphSource) {
        let key = ShapeKey::new(&source);
        self.shape_clock += 1;
        let (layout, content_widths) = match self.shape_cache.get_mut(&key) {
            Some(cached) => {
                cached.last_used = self.shape_clock;
                (cached.layout.clone(), cached.content_widths)
            }
            None => {
                let (layout, content_widths) = self.shape(&source);
                self.insert_shape(key, &layout, content_widths);
                (layout, content_widths)
            }
        };
        self.paragraphs.insert(
            root,
            Paragraph {
                layout,
                span_nodes: source.span_nodes,
                text: source.text,
                content_widths,
                size_memo: Vec::new(),
                // `shape` breaks with no width limit, before any alignment is set.
                broken_at: Some((f32::MAX.to_bits(), TextAlign::Start)),
                align: TextAlign::Start,
            },
        );
    }

    /// One shaping pass: itemize, resolve fonts, shape, then break with no width limit.
    fn shape(&mut self, source: &ParagraphSource) -> (Layout<u32>, (f32, f32)) {
        self.ensure_fonts();
        let fonts = self.fonts.as_mut().expect("initialized above");
        let mut builder = self.layouts.ranged_builder(fonts, &source.text, 1.0, false);
        builder.set_base_direction(match source.direction {
            Direction::Ltr => BaseDirection::Ltr,
            Direction::Rtl => BaseDirection::Rtl,
            Direction::Auto => BaseDirection::Auto,
        });
        for prop in properties(&source.root_style) {
            builder.push_default(prop);
        }
        builder.push_default(StyleProperty::Brush(0));
        for (index, (range, style)) in source.spans.iter().enumerate() {
            for prop in properties(style) {
                builder.push(prop, range.clone());
            }
            builder.push(StyleProperty::Brush(index as u32 + 1), range.clone());
        }
        let mut layout = builder.build(&source.text);
        let widths = layout.calculate_content_widths();
        layout.break_all_lines(None);
        self.builds += 1;
        self.line_breaks += 1;
        (layout, (widths.min, widths.max))
    }

    fn insert_shape(&mut self, key: ShapeKey, layout: &Layout<u32>, content_widths: (f32, f32)) {
        if self.shape_cache_capacity == 0 {
            return;
        }
        if self.shape_cache.len() >= self.shape_cache_capacity
            && let Some(oldest) = self
                .shape_cache
                .iter()
                .min_by_key(|(_, cached)| cached.last_used)
                .map(|(key, _)| key.clone())
        {
            // O(n), but only when the cache is full.
            self.shape_cache.remove(&oldest);
        }
        self.shape_cache.insert(
            key,
            CachedShape {
                layout: layout.clone(),
                content_widths,
                last_used: self.shape_clock,
            },
        );
    }

    /// Taffy measure function for a paragraph leaf (content box, padding excluded).
    pub(crate) fn measure(
        &mut self,
        root: NodeId,
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
    ) -> Size<f32> {
        let Some(p) = self.paragraphs.get_mut(&root) else {
            return Size::ZERO;
        };
        let (min, max) = p.content_widths;
        let max_width = match (known.width, available.width) {
            (Some(w), _) => w,
            (None, AvailableSpace::Definite(w)) => w,
            (None, AvailableSpace::MinContent) => min,
            (None, AvailableSpace::MaxContent) => max,
        };
        let width = no_wrap_guard(max_width, max);
        let bits = width.to_bits();
        let (w, h) = match p.size_memo.iter().find(|(b, _)| *b == bits) {
            Some(&(_, size)) => size,
            None => {
                break_lines(p, width, &mut self.line_breaks);
                let size = (p.layout.width().ceil(), p.layout.height().ceil());
                if p.size_memo.len() == SIZE_MEMO_CAPACITY {
                    p.size_memo.remove(0);
                }
                p.size_memo.push((bits, size));
                size
            }
        };
        Size {
            width: known.width.unwrap_or(w),
            height: known.height.unwrap_or(h),
        }
    }

    /// Final line breaking and alignment at the paragraph's laid-out content width.
    /// Skipped when the lines are already broken and aligned the same way.
    pub(crate) fn finalize(&mut self, root: NodeId, content_width: f32, align: TextAlign) {
        let Some(p) = self.paragraphs.get_mut(&root) else {
            return;
        };
        if p.align != align {
            let alignment = match align {
                TextAlign::Start => Alignment::Start,
                TextAlign::End => Alignment::End,
                TextAlign::Left => Alignment::Left,
                TextAlign::Right => Alignment::Right,
                TextAlign::Center => Alignment::Center,
            };
            p.layout
                .set_alignment(alignment, AlignmentOptions::default());
            p.align = align;
        }
        let width = no_wrap_guard(content_width, p.content_widths.1);
        break_lines(p, width, &mut self.line_breaks);
    }
}

/// Breaks (and aligns) `p`'s lines at `width`, unless they already are at that width
/// with the current alignment. The only place that breaks lines after shaping.
fn break_lines(p: &mut Paragraph, width: f32, line_breaks: &mut u64) {
    let key = (width.to_bits(), p.align);
    if p.broken_at == Some(key) {
        return;
    }
    p.layout.break_all_lines(Some(width));
    p.broken_at = Some(key);
    *line_breaks += 1;
}

/// Taffy rounds box sizes, so a box measured at exactly the max-content width can come
/// back a fraction narrower. Without this guard the last word would wrap.
fn no_wrap_guard(width: f32, max_content: f32) -> f32 {
    if width + 1.0 >= max_content {
        width.max(max_content)
    } else {
        width
    }
}

fn properties(style: &SpanStyle) -> [StyleProperty<'static, u32>; 7] {
    [
        StyleProperty::FontSize(style.font_size),
        StyleProperty::FontFamily(FontFamily::Source(Cow::Owned(style.font_family.clone()))),
        StyleProperty::FontWeight(FontWeight::new(style.font_weight as f32)),
        StyleProperty::FontStyle(if style.italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        }),
        StyleProperty::LineHeight(match style.line_height {
            Some(px) => LineHeight::Absolute(px),
            None => LineHeight::MetricsRelative(1.0),
        }),
        StyleProperty::LetterSpacing(style.letter_spacing),
        StyleProperty::Locale(style.lang.as_deref().and_then(language)),
    ]
}

/// parley's language for a structurally valid BCP 47 tag. parley keeps only language,
/// script and region, so longer tags are cut to that prefix; tags it still rejects are
/// treated as unset.
fn language(tag: &str) -> Option<Language> {
    match Language::parse(tag).or_else(|_| Language::parse_prefix(tag).map(|(lang, _)| lang)) {
        Ok(lang) => Some(lang),
        Err(err) => {
            tracing::debug!("lang {tag:?} ignored: {err:?}");
            None
        }
    }
}
