//! Text engine: turns paragraph sources into shaped, line-broken parley layouts.
//!
//! One engine feeds both Taffy measurement and Vello painting, so measured and painted
//! text can never disagree. Paragraphs are keyed by their root node and only rebuilt
//! (re-shaped) when the scene tree marks them dirty; width changes only re-break lines.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use std::time::Instant;

use core_protocol::{FontFace, NodeId, TextAlign};
use parley::fontique::{self, Blob, Collection, CollectionOptions, FontInfoOverride};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontStyle, FontWeight, Layout,
    LayoutContext, LineHeight, StyleProperty,
};
use taffy::{AvailableSpace, Size};

pub(crate) const DEFAULT_FONT_SIZE: f32 = 16.0;
pub(crate) const DEFAULT_FONT_FAMILY: &str = "system-ui";
pub(crate) const DEFAULT_FONT_WEIGHT: u16 = 400;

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
        }
    }
}

/// Everything needed to (re)build one paragraph, extracted from the scene tree.
#[derive(Debug, Clone, Default)]
pub(crate) struct ParagraphSource {
    pub text: String,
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
}

impl TextEngine {
    pub(crate) fn new(source: FontSource) -> Self {
        Self {
            source,
            fonts: None,
            layouts: LayoutContext::new(),
            paragraphs: HashMap::new(),
            builds: 0,
        }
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
        registered.iter().map(|(_, faces)| faces.len()).sum()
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

    /// Shapes `source` and stores it as the paragraph rooted at `root`.
    pub(crate) fn build(&mut self, root: NodeId, source: ParagraphSource) {
        self.ensure_fonts();
        let fonts = self.fonts.as_mut().expect("initialized above");
        let mut builder = self.layouts.ranged_builder(fonts, &source.text, 1.0, false);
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
        self.paragraphs.insert(
            root,
            Paragraph {
                layout,
                span_nodes: source.span_nodes,
                text: source.text,
                content_widths: (widths.min, widths.max),
            },
        );
        self.builds += 1;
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
        p.layout
            .break_all_lines(Some(no_wrap_guard(max_width, max)));
        Size {
            width: known.width.unwrap_or(p.layout.width().ceil()),
            height: known.height.unwrap_or(p.layout.height().ceil()),
        }
    }

    /// Final line breaking and alignment at the paragraph's laid-out content width.
    pub(crate) fn finalize(&mut self, root: NodeId, content_width: f32, align: TextAlign) {
        let Some(p) = self.paragraphs.get_mut(&root) else {
            return;
        };
        let alignment = match align {
            TextAlign::Start => Alignment::Start,
            TextAlign::End => Alignment::End,
            TextAlign::Left => Alignment::Left,
            TextAlign::Right => Alignment::Right,
            TextAlign::Center => Alignment::Center,
        };
        p.layout
            .set_alignment(alignment, AlignmentOptions::default());
        let width = no_wrap_guard(content_width, p.content_widths.1);
        p.layout.break_all_lines(Some(width));
    }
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

fn properties(style: &SpanStyle) -> [StyleProperty<'static, u32>; 6] {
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
    ]
}
