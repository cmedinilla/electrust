//! Style primitives shared by JS and Rust.
//!
//! These are deliberately *engine-agnostic*: `ui-engine` translates them into
//! `taffy::Style` (layout) and Vello brushes (paint). Keeping our own types here means
//! the JS contract does not break when Taffy or Vello change their APIs.

use serde::{Deserialize, Serialize};

use crate::grid::{GridLine, GridTrack};
use crate::paint::{self, BoxShadow, Gradient, Paint};

/// A length: `100` (logical px), `"50%"`, or `"auto"`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "DimensionRepr", into = "DimensionRepr")]
pub enum Dimension {
    Points(f32),
    /// Fraction in `0.0..=1.0` (`"50%"` → `0.5`).
    Percent(f32),
    Auto,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid dimension {0:?}: expected a number, \"<n>%\" or \"auto\"")]
pub struct DimensionParseError(String);

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum DimensionRepr {
    Number(f32),
    Text(String),
}

impl TryFrom<DimensionRepr> for Dimension {
    type Error = DimensionParseError;
    fn try_from(value: DimensionRepr) -> Result<Self, Self::Error> {
        match value {
            DimensionRepr::Number(n) => Ok(Dimension::Points(n)),
            DimensionRepr::Text(s) => Dimension::try_from_text(&s),
        }
    }
}

impl Dimension {
    /// Parses the string form: `"<n>"`, `"<n>px"`, `"<n>%"` or `"auto"`.
    pub(crate) fn try_from_text(s: &str) -> Result<Self, DimensionParseError> {
        let err = || DimensionParseError(s.to_owned());
        let t = s.trim();
        if t == "auto" {
            Ok(Dimension::Auto)
        } else if let Some(pct) = t.strip_suffix('%') {
            pct.trim()
                .parse::<f32>()
                .map(|p| Dimension::Percent(p / 100.0))
                .map_err(|_| err())
        } else {
            t.strip_suffix("px")
                .unwrap_or(t)
                .parse::<f32>()
                .map(Dimension::Points)
                .map_err(|_| err())
        }
    }
}

impl From<Dimension> for DimensionRepr {
    fn from(value: Dimension) -> Self {
        match value {
            Dimension::Points(n) => DimensionRepr::Number(n),
            Dimension::Percent(p) => DimensionRepr::Text(format!("{}%", p * 100.0)),
            Dimension::Auto => DimensionRepr::Text("auto".into()),
        }
    }
}

/// Per-edge lengths in logical px. Accepts a single number (all edges) or
/// `{ top, right, bottom, left }` (missing edges default to 0).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "EdgesRepr")]
pub struct Edges {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Edges {
    pub const fn all(v: f32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum EdgesRepr {
    All(f32),
    Each {
        #[serde(default)]
        top: f32,
        #[serde(default)]
        right: f32,
        #[serde(default)]
        bottom: f32,
        #[serde(default)]
        left: f32,
    },
}

impl From<EdgesRepr> for Edges {
    fn from(value: EdgesRepr) -> Self {
        match value {
            EdgesRepr::All(v) => Edges::all(v),
            EdgesRepr::Each {
                top,
                right,
                bottom,
                left,
            } => Edges {
                top,
                right,
                bottom,
                left,
            },
        }
    }
}

/// Offsets of a positioned node, one optional dimension per edge (`inset`). Accepts a
/// single dimension (all edges) or `{ top, right, bottom, left }` (missing edges unset).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "InsetRepr")]
pub struct Inset {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<Dimension>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<Dimension>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom: Option<Dimension>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<Dimension>,
}

impl Inset {
    pub const fn all(d: Dimension) -> Self {
        Self {
            top: Some(d),
            right: Some(d),
            bottom: Some(d),
            left: Some(d),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum InsetRepr {
    All(Dimension),
    Each {
        #[serde(default)]
        top: Option<Dimension>,
        #[serde(default)]
        right: Option<Dimension>,
        #[serde(default)]
        bottom: Option<Dimension>,
        #[serde(default)]
        left: Option<Dimension>,
    },
}

impl From<InsetRepr> for Inset {
    fn from(value: InsetRepr) -> Self {
        match value {
            InsetRepr::All(d) => Inset::all(d),
            InsetRepr::Each {
                top,
                right,
                bottom,
                left,
            } => Inset {
                top,
                right,
                bottom,
                left,
            },
        }
    }
}

/// Corner radii in logical px. Accepts a single number (all corners) or
/// `{ topLeft, topRight, bottomRight, bottomLeft }` (missing corners default to 0), and
/// serializes as a number when the four corners are equal.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "CornerRadiiRepr", into = "CornerRadiiRepr")]
pub struct CornerRadii {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl CornerRadii {
    pub const fn all(r: f32) -> Self {
        Self {
            top_left: r,
            top_right: r,
            bottom_right: r,
            bottom_left: r,
        }
    }

    pub fn is_uniform(&self) -> bool {
        self.top_left == self.top_right
            && self.top_left == self.bottom_right
            && self.top_left == self.bottom_left
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum CornerRadiiRepr {
    All(f32),
    #[serde(rename_all = "camelCase")]
    Each {
        #[serde(default)]
        top_left: f32,
        #[serde(default)]
        top_right: f32,
        #[serde(default)]
        bottom_right: f32,
        #[serde(default)]
        bottom_left: f32,
    },
}

impl From<CornerRadiiRepr> for CornerRadii {
    fn from(value: CornerRadiiRepr) -> Self {
        match value {
            CornerRadiiRepr::All(r) => CornerRadii::all(r),
            CornerRadiiRepr::Each {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
            } => CornerRadii {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
            },
        }
    }
}

impl From<CornerRadii> for CornerRadiiRepr {
    fn from(r: CornerRadii) -> Self {
        if r.is_uniform() {
            CornerRadiiRepr::All(r.top_left)
        } else {
            CornerRadiiRepr::Each {
                top_left: r.top_left,
                top_right: r.top_right,
                bottom_right: r.bottom_right,
                bottom_left: r.bottom_left,
            }
        }
    }
}

/// sRGB color with straight alpha. Wire format: `"#rgb"`, `"#rrggbb"` or `"#rrggbbaa"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Color = Color {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid color {0:?}: expected #rgb, #rgba, #rrggbb or #rrggbbaa")]
pub struct ColorParseError(String);

impl Color {
    /// Parses `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
    pub fn parse(s: &str) -> Result<Self, ColorParseError> {
        let err = || ColorParseError(s.to_owned());
        let hex = s.trim().strip_prefix('#').ok_or_else(err)?;
        // Byte slicing below would panic inside a multi-byte character.
        if !hex.is_ascii() {
            return Err(err());
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| err());
        let nibble = |i: usize| {
            u8::from_str_radix(&hex[i..i + 1], 16)
                .map(|n| n * 17)
                .map_err(|_| err())
        };
        match hex.len() {
            3 => Ok(Color::rgb(nibble(0)?, nibble(1)?, nibble(2)?)),
            4 => Ok(Color::rgba(nibble(0)?, nibble(1)?, nibble(2)?, nibble(3)?)),
            6 => Ok(Color::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 => Ok(Color::rgba(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => Err(err()),
        }
    }
}

impl TryFrom<String> for Color {
    type Error = ColorParseError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Color::parse(&s)
    }
}

impl From<Color> for String {
    fn from(c: Color) -> Self {
        format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FlexDirection {
    Row,
    #[default]
    Column,
    RowReverse,
    ColumnReverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AlignItems {
    FlexStart,
    FlexEnd,
    Center,
    Stretch,
    Baseline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum JustifyContent {
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// The subset of CSS supported by the engine. Every field is optional; `None` means
/// "engine default". Field names follow React Native / CSS-in-JS camelCase.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Style {
    // ---- Layout (→ Taffy) ----
    /// `none` removes the node and its subtree from layout, paint and hit-testing;
    /// `grid` lays its children out with the `grid*` properties below.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<Display>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<Dimension>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub right: Option<Dimension>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bottom: Option<Dimension>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<Dimension>,
    /// Shorthand for the four offsets; `top`/`right`/`bottom`/`left` override it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inset: Option<Inset>,
    /// Paint and hit-test order among siblings only (default 0); equal values keep tree
    /// order. It never lifts a node above its parent's siblings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub z_index: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<Dimension>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<Dimension>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_width: Option<Dimension>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_height: Option<Dimension>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flex_direction: Option<FlexDirection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flex_grow: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flex_shrink: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align_items: Option<AlignItems>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub justify_content: Option<JustifyContent>,
    /// Gap on both axes; `rowGap`/`columnGap` override it per axis.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row_gap: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column_gap: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid_template_columns: Option<Vec<GridTrack>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid_template_rows: Option<Vec<GridTrack>>,
    /// Size of implicit rows, cycled; `auto` when unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid_auto_rows: Option<Vec<GridTrack>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid_column: Option<GridLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid_row: Option<GridLine>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padding: Option<Edges>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin: Option<Edges>,

    // ---- Paint (→ Vello) ----
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_color: Option<Color>,
    /// A gradient painted over `backgroundColor`; `"none"` decodes to `None`.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "paint::deserialize_background_image"
    )]
    pub background_image: Option<Gradient>,
    /// Shorthand for the four corner radii; the `border*Radius` longhands override it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_radius: Option<CornerRadii>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_top_left_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_top_right_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_bottom_right_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_bottom_left_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_width: Option<f32>,
    /// A color or a gradient.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_color: Option<Paint>,
    /// Shadows in CSS order (the first is on top). `"none"` decodes to an empty list.
    /// A blurred shadow on a box whose corners differ uses their mean radius.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "paint::deserialize_box_shadows"
    )]
    pub box_shadow: Option<Vec<BoxShadow>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    /// Whether children (and a paragraph's glyphs) are clipped to the padding box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overflow: Option<Overflow>,

    // ---- Text (→ ui-engine text engine) ----
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f32>,
    /// Comma-separated family list, generics allowed (`"Inter, sans-serif"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_weight: Option<FontWeight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_style: Option<FontStyle>,
    /// Absolute line height in logical px (React Native semantics, not a multiplier).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_height: Option<LineHeight>,
    /// Extra advance between characters in logical px (may be negative).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letter_spacing: Option<f32>,
    /// Paragraph-level: only read on the paragraph root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_align: Option<TextAlign>,
    /// Paragraph-level base direction, inherited (resolved from the paragraph root).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    /// BCP 47 language of the text, inherited per span.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<LanguageTag>,
    /// Whether a paragraph can be selected; inherited, read on the paragraph root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_select: Option<UserSelect>,
    /// Selection highlight color; inherited (default `#3390ff66`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selection_color: Option<Color>,
    /// Caret color for a collapsed selection; inherited. Unset means no caret.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caret_color: Option<Color>,
}

impl Style {
    /// The offsets that apply: each edge property, else the `inset` shorthand.
    pub fn offsets(&self) -> Inset {
        let inset = self.inset.unwrap_or_default();
        Inset {
            top: self.top.or(inset.top),
            right: self.right.or(inset.right),
            bottom: self.bottom.or(inset.bottom),
            left: self.left.or(inset.left),
        }
    }

    /// The corner radii that apply: each longhand, else the `borderRadius` shorthand
    /// (0 when neither is set). Not yet fitted to the box.
    pub fn corner_radii(&self) -> CornerRadii {
        let base = self.border_radius.unwrap_or_default();
        CornerRadii {
            top_left: self.border_top_left_radius.unwrap_or(base.top_left),
            top_right: self.border_top_right_radius.unwrap_or(base.top_right),
            bottom_right: self.border_bottom_right_radius.unwrap_or(base.bottom_right),
            bottom_left: self.border_bottom_left_radius.unwrap_or(base.bottom_left),
        }
    }

    /// True if any property that affects text *shaping* differs between `self` and
    /// `other` (color, opacity and alignment do not require re-shaping). `display`
    /// counts because a hidden nested text drops its runs from the paragraph.
    pub fn text_shaping_differs(&self, other: &Style) -> bool {
        self.display != other.display
            || self.font_size != other.font_size
            || self.font_family != other.font_family
            || self.font_weight != other.font_weight
            || self.font_style != other.font_style
            || self.line_height != other.line_height
            || self.letter_spacing != other.letter_spacing
            || self.direction != other.direction
            || self.lang != other.lang
    }
}

/// Font weight in `1..=1000`. Wire format: a number, `"normal"` (400) or `"bold"` (700).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "FontWeightRepr", into = "u16")]
pub struct FontWeight(u16);

impl FontWeight {
    pub const NORMAL: FontWeight = FontWeight(400);
    pub const BOLD: FontWeight = FontWeight(700);

    /// Returns `None` outside `1..=1000`.
    pub const fn new(value: u16) -> Option<Self> {
        if value >= 1 && value <= 1000 {
            Some(Self(value))
        } else {
            None
        }
    }

    pub const fn value(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid fontWeight {0}: expected a number in 1..=1000, \"normal\" or \"bold\"")]
pub struct FontWeightParseError(String);

#[derive(Deserialize)]
#[serde(untagged)]
enum FontWeightRepr {
    Number(f64),
    Keyword(String),
}

impl TryFrom<FontWeightRepr> for FontWeight {
    type Error = FontWeightParseError;
    fn try_from(value: FontWeightRepr) -> Result<Self, Self::Error> {
        match value {
            FontWeightRepr::Number(n) if n.fract() == 0.0 && (1.0..=1000.0).contains(&n) => {
                Ok(FontWeight(n as u16))
            }
            FontWeightRepr::Number(n) => Err(FontWeightParseError(n.to_string())),
            FontWeightRepr::Keyword(k) => match k.as_str() {
                "normal" => Ok(FontWeight::NORMAL),
                "bold" => Ok(FontWeight::BOLD),
                _ => Err(FontWeightParseError(format!("{k:?}"))),
            },
        }
    }
}

impl From<FontWeight> for u16 {
    fn from(w: FontWeight) -> Self {
        w.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
}

/// How a node is placed. Unlike CSS, an absolute node's containing block is always its
/// parent's padding box (React Native / Yoga semantics).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    /// In the parent's flow, shifted by its offsets without moving its siblings.
    #[default]
    Relative,
    /// Out of the parent's flow, placed against its padding box by its offsets.
    Absolute,
}

/// CSS `display`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Display {
    #[default]
    Flex,
    /// Lays the children out with CSS Grid (`box` nodes only).
    Grid,
    None,
}

/// CSS `overflow`, one value for both axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    /// Clips like `Hidden`, and its content moves by a native-owned scroll offset.
    Scroll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextAlign {
    #[default]
    Start,
    End,
    Left,
    Right,
    Center,
}

/// Whether the text of a paragraph can be selected with the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UserSelect {
    #[default]
    None,
    Text,
}

/// Base direction of a paragraph. `Auto` takes it from the first strong character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    Ltr,
    Rtl,
    #[default]
    Auto,
}

/// A structurally valid BCP 47 language tag (`"ja"`, `"zh-Hant-TW"`): subtags of 1 to 8
/// ASCII letters or digits separated by `-`, the first made of letters only. Whether the
/// tag names a real language is left to the text engine.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LanguageTag(String);

impl LanguageTag {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid lang {0:?}: expected a BCP 47 language tag such as \"en\" or \"zh-Hant\"")]
pub struct LanguageTagParseError(String);

impl TryFrom<String> for LanguageTag {
    type Error = LanguageTagParseError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        let subtag_ok =
            |t: &str| (1..=8).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric());
        let mut subtags = s.split('-');
        let first_ok = subtags
            .next()
            .is_some_and(|t| subtag_ok(t) && t.bytes().all(|b| b.is_ascii_alphabetic()));
        if first_ok && subtags.all(subtag_ok) {
            Ok(Self(s))
        } else {
            Err(LanguageTagParseError(s))
        }
    }
}

impl From<LanguageTag> for String {
    fn from(tag: LanguageTag) -> Self {
        tag.0
    }
}

/// A strictly positive line height in logical px.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct LineHeight(f32);

impl LineHeight {
    /// Returns `None` unless `px` is finite and greater than zero.
    pub fn new(px: f32) -> Option<Self> {
        (px.is_finite() && px > 0.0).then_some(Self(px))
    }

    pub const fn px(self) -> f32 {
        self.0
    }
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid lineHeight {0}: expected a positive number of logical pixels")]
pub struct LineHeightParseError(f32);

impl TryFrom<f32> for LineHeight {
    type Error = LineHeightParseError;
    fn try_from(px: f32) -> Result<Self, Self::Error> {
        LineHeight::new(px).ok_or(LineHeightParseError(px))
    }
}

impl From<LineHeight> for f32 {
    fn from(l: LineHeight) -> Self {
        l.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_styles() {
        let s =
            style(r##"{"userSelect":"text","selectionColor":"#ffcc0080","caretColor":"#000"}"##)
                .unwrap();
        assert_eq!(s.user_select, Some(UserSelect::Text));
        assert_eq!(s.selection_color, Some(Color::rgba(0xff, 0xcc, 0, 0x80)));
        assert_eq!(s.caret_color, Some(Color::BLACK));
        assert_eq!(
            style(r#"{"userSelect":"none"}"#).unwrap().user_select,
            Some(UserSelect::None)
        );
        assert!(style(r#"{"userSelect":"all"}"#).is_err());
        assert!(style(r#"{"caretColor":"black"}"#).is_err());
        assert!(
            !Style::default().text_shaping_differs(&s),
            "selection styles do not re-shape"
        );
    }

    #[test]
    fn direction_and_language() {
        let s = style(r#"{"direction":"rtl","lang":"ar"}"#).unwrap();
        assert_eq!(s.direction, Some(Direction::Rtl));
        assert_eq!(s.lang.as_ref().map(LanguageTag::as_str), Some("ar"));
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            r#"{"direction":"rtl","lang":"ar"}"#
        );
        for value in ["ltr", "auto"] {
            assert!(
                style(&format!(r#"{{"direction":"{value}"}}"#)).is_ok(),
                "{value}"
            );
        }
    }

    #[test]
    fn region_and_script_subtags() {
        let s = style(r#"{"lang":"zh-Hant-TW"}"#).unwrap();
        assert_eq!(s.lang.as_ref().map(LanguageTag::as_str), Some("zh-Hant-TW"));
    }

    #[test]
    fn malformed_language() {
        for tag in [
            "en_US",
            "",
            "-en",
            "en-",
            "1en",
            "en--US",
            "toolongtag",
            "ja-\u{e9}",
        ] {
            let err = style(&format!(r#"{{"lang":"{tag}"}}"#)).unwrap_err();
            assert!(err.to_string().contains("lang"), "{tag}: {err}");
        }
    }

    #[test]
    fn unsupported_direction() {
        assert!(style(r#"{"direction":"ttb"}"#).is_err());
    }

    #[test]
    fn direction_and_lang_require_reshaping() {
        let base = Style::default();
        let rtl = Style {
            direction: Some(Direction::Rtl),
            ..Style::default()
        };
        assert!(base.text_shaping_differs(&rtl));
        let ja = style(r#"{"lang":"ja"}"#).unwrap();
        assert!(base.text_shaping_differs(&ja));
    }

    fn style(json: &str) -> Result<Style, serde_json::Error> {
        serde_json::from_str(json)
    }

    #[test]
    fn decodes_full_text_style() {
        let s = style(
            r#"{"fontFamily":"Inter, sans-serif","fontWeight":600,"fontStyle":"italic",
                "lineHeight":24,"letterSpacing":-0.5,"textAlign":"center"}"#,
        )
        .unwrap();
        assert_eq!(s.font_family.as_deref(), Some("Inter, sans-serif"));
        assert_eq!(s.font_weight, FontWeight::new(600));
        assert_eq!(s.font_style, Some(FontStyle::Italic));
        assert_eq!(s.line_height.map(LineHeight::px), Some(24.0));
        assert_eq!(s.letter_spacing, Some(-0.5));
        assert_eq!(s.text_align, Some(TextAlign::Center));
    }

    #[test]
    fn font_weight_keywords_and_range() {
        assert_eq!(
            style(r#"{"fontWeight":"bold"}"#).unwrap().font_weight,
            Some(FontWeight::BOLD)
        );
        assert_eq!(
            style(r#"{"fontWeight":"normal"}"#).unwrap().font_weight,
            Some(FontWeight::NORMAL)
        );
        assert_eq!(
            style(r#"{"fontWeight":1000}"#).unwrap().font_weight,
            FontWeight::new(1000)
        );
        assert!(style(r#"{"fontWeight":0}"#).is_err());
        assert!(style(r#"{"fontWeight":1001}"#).is_err());
        assert!(style(r#"{"fontWeight":450.5}"#).is_err());
        assert!(style(r#"{"fontWeight":"heavy"}"#).is_err());
    }

    #[test]
    fn rejects_unsupported_alignment_and_bad_line_height() {
        assert!(style(r#"{"textAlign":"justify"}"#).is_err());
        assert!(style(r#"{"fontStyle":"oblique"}"#).is_err());
        assert!(style(r#"{"lineHeight":-4}"#).is_err());
        assert!(style(r#"{"lineHeight":0}"#).is_err());
    }

    #[test]
    fn round_trips_text_style() {
        let s = style(r#"{"fontWeight":"bold","lineHeight":20,"textAlign":"end"}"#).unwrap();
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(
            json,
            r#"{"fontWeight":700,"lineHeight":20.0,"textAlign":"end"}"#
        );
    }

    #[test]
    fn shaping_vs_paint_only_changes() {
        let base = style(r##"{"fontSize":14,"color":"#000000"}"##).unwrap();
        let recolored =
            style(r##"{"fontSize":14,"color":"#ff0000","textAlign":"center"}"##).unwrap();
        let resized = style(r##"{"fontSize":16,"color":"#000000"}"##).unwrap();
        assert!(!base.text_shaping_differs(&recolored));
        assert!(base.text_shaping_differs(&resized));
    }

    #[test]
    fn positioning_values() {
        let s = style(r#"{"position":"absolute","top":0,"right":"10%","zIndex":2}"#).unwrap();
        assert_eq!(s.position, Some(Position::Absolute));
        assert_eq!(s.top, Some(Dimension::Points(0.0)));
        assert_eq!(s.right, Some(Dimension::Percent(0.1)));
        assert_eq!(s.z_index, Some(2));
        assert_eq!(
            style(r#"{"position":"relative"}"#).unwrap().position,
            Some(Position::Relative)
        );
    }

    #[test]
    fn inset_shorthand_and_edge_overrides() {
        let all = style(r#"{"inset":0}"#).unwrap();
        assert_eq!(all.offsets(), Inset::all(Dimension::Points(0.0)));

        let overridden = style(r#"{"inset":0,"left":20}"#).unwrap();
        assert_eq!(
            overridden.offsets(),
            Inset {
                left: Some(Dimension::Points(20.0)),
                ..Inset::all(Dimension::Points(0.0))
            }
        );

        let partial = style(r#"{"inset":{"top":"auto","bottom":"5%"}}"#).unwrap();
        assert_eq!(
            partial.offsets(),
            Inset {
                top: Some(Dimension::Auto),
                bottom: Some(Dimension::Percent(0.05)),
                ..Inset::default()
            }
        );
        assert_eq!(Style::default().offsets(), Inset::default());
    }

    #[test]
    fn invalid_positioning_values() {
        assert!(style(r#"{"position":"fixed"}"#).is_err());
        assert!(style(r#"{"zIndex":1.5}"#).is_err());
        assert!(style(r#"{"inset":"middle"}"#).is_err());
    }

    #[test]
    fn display_values() {
        let hidden = style(r#"{"display":"none"}"#).unwrap();
        assert_eq!(hidden.display, Some(Display::None));
        assert_eq!(
            serde_json::to_string(&hidden).unwrap(),
            r#"{"display":"none"}"#
        );
        assert_eq!(
            style(r#"{"display":"flex"}"#).unwrap().display,
            Some(Display::Flex)
        );
        let grid = style(r#"{"display":"grid"}"#).unwrap();
        assert_eq!(grid.display, Some(Display::Grid));
        assert_eq!(
            serde_json::to_string(&grid).unwrap(),
            r#"{"display":"grid"}"#
        );
        assert!(style(r#"{"display":"inline"}"#).is_err());
    }

    #[test]
    fn grid_container() {
        let s =
            style(r#"{"display":"grid","gridTemplateColumns":[200,"1fr","1fr"],"columnGap":8}"#)
                .unwrap();
        assert_eq!(s.display, Some(Display::Grid));
        assert_eq!(
            s.grid_template_columns,
            Some(vec![
                GridTrack::Points(200.0),
                GridTrack::Fr(1.0),
                GridTrack::Fr(1.0)
            ])
        );
        assert_eq!(s.column_gap, Some(8.0));
        assert_eq!(s.row_gap, None);
        // One invalid track rejects the whole style, like any other invalid value.
        assert!(style(r#"{"gridTemplateRows":[10,"repeat(2, 1fr)"]}"#).is_err());
    }

    #[test]
    fn grid_placement() {
        let s = style(r#"{"gridColumn":{"start":1,"span":2},"gridRow":3}"#).unwrap();
        assert_eq!(
            s.grid_column,
            Some(GridLine {
                start: Some(1),
                end: None,
                span: Some(2)
            })
        );
        assert_eq!(
            s.grid_row,
            Some(GridLine {
                start: Some(3),
                ..GridLine::default()
            })
        );
    }

    #[test]
    fn corner_radius_values() {
        let uniform = style(r#"{"borderRadius":8}"#).unwrap();
        assert_eq!(uniform.corner_radii(), CornerRadii::all(8.0));
        assert_eq!(
            serde_json::to_string(&uniform).unwrap(),
            r#"{"borderRadius":8.0}"#
        );

        let top = style(r#"{"borderRadius":{"topLeft":12,"topRight":12}}"#).unwrap();
        assert_eq!(
            top.corner_radii(),
            CornerRadii {
                top_left: 12.0,
                top_right: 12.0,
                bottom_right: 0.0,
                bottom_left: 0.0
            }
        );
        let json = serde_json::to_string(&top).unwrap();
        assert_eq!(
            json,
            r#"{"borderRadius":{"topLeft":12.0,"topRight":12.0,"bottomRight":0.0,"bottomLeft":0.0}}"#
        );
        assert_eq!(style(&json).unwrap(), top);

        let overridden = style(r#"{"borderRadius":8,"borderBottomLeftRadius":0}"#).unwrap();
        assert_eq!(
            overridden.corner_radii(),
            CornerRadii {
                bottom_left: 0.0,
                ..CornerRadii::all(8.0)
            }
        );
        assert_eq!(Style::default().corner_radii(), CornerRadii::all(0.0));
        assert!(style(r#"{"borderRadius":"8px"}"#).is_err());
    }

    #[test]
    fn color_forms() {
        assert_eq!(
            style(r##"{"backgroundColor":"#f00"}"##)
                .unwrap()
                .background_color,
            Some(Color::rgb(255, 0, 0))
        );
        assert_eq!(
            style(r##"{"backgroundColor":"#0003"}"##)
                .unwrap()
                .background_color,
            Some(Color::rgba(0, 0, 0, 51))
        );
        assert_eq!(
            style(r##"{"backgroundColor":"#11223344"}"##)
                .unwrap()
                .background_color,
            Some(Color::rgba(0x11, 0x22, 0x33, 0x44))
        );
        assert!(style(r#"{"backgroundColor":"red"}"#).is_err());
        assert!(style(r##"{"backgroundColor":"#12345"}"##).is_err());
        assert!(style(r##"{"backgroundColor":"#aé"}"##).is_err());
    }

    #[test]
    fn overflow_values() {
        assert_eq!(
            style(r#"{"overflow":"hidden"}"#).unwrap().overflow,
            Some(Overflow::Hidden)
        );
        assert_eq!(
            style(r#"{"overflow":"visible"}"#).unwrap().overflow,
            Some(Overflow::Visible)
        );
        assert_eq!(
            style(r#"{"overflow":"scroll"}"#).unwrap().overflow,
            Some(Overflow::Scroll)
        );
        assert!(style(r#"{"overflow":"auto"}"#).is_err());
        assert_eq!(serde_json::to_string(&Style::default()).unwrap(), "{}");
        let hidden = Style {
            overflow: Some(Overflow::Hidden),
            ..Style::default()
        };
        assert_eq!(
            serde_json::to_string(&hidden).unwrap(),
            r#"{"overflow":"hidden"}"#
        );
    }
}
