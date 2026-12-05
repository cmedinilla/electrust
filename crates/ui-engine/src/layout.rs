//! Style translation (protocol → Taffy) and absolute layout rects.

use core_protocol as proto;
use taffy::prelude::*;
use taffy::{
    GridPlacement, GridTemplateComponent, MaxTrackSizingFunction, MinMax, MinTrackSizingFunction,
    Overflow, Point,
};

/// Window content size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
}

/// Absolute (window-space, logical px) border box of a node after layout.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LayoutRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LayoutRect {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.width && py < self.y + self.height
    }

    /// The overlap of both rects (zero-sized when they do not overlap).
    pub(crate) fn intersection(&self, other: &LayoutRect) -> LayoutRect {
        let (x0, y0) = (self.x.max(other.x), self.y.max(other.y));
        let x1 = (self.x + self.width).min(other.x + other.width);
        let y1 = (self.y + self.height).min(other.y + other.height);
        LayoutRect {
            x: x0,
            y: y0,
            width: (x1 - x0).max(0.0),
            height: (y1 - y0).max(0.0),
        }
    }
}

/// True if the node clips its children (and a paragraph's glyphs) to its padding box.
/// Paint and hit-testing share this rule, so what is clipped away is never hit.
pub(crate) fn clips_content(style: &proto::Style) -> bool {
    matches!(
        style.overflow,
        Some(proto::Overflow::Hidden | proto::Overflow::Scroll)
    )
}

fn dimension(d: proto::Dimension) -> Dimension {
    match d {
        proto::Dimension::Points(v) => Dimension::length(v),
        proto::Dimension::Percent(p) => Dimension::percent(p),
        proto::Dimension::Auto => Dimension::auto(),
    }
}

fn lpa(d: proto::Dimension) -> LengthPercentageAuto {
    match d {
        proto::Dimension::Points(v) => LengthPercentageAuto::length(v),
        proto::Dimension::Percent(p) => LengthPercentageAuto::percent(p),
        proto::Dimension::Auto => LengthPercentageAuto::auto(),
    }
}

fn edges_lp(e: proto::Edges) -> Rect<LengthPercentage> {
    Rect {
        left: LengthPercentage::length(e.left),
        right: LengthPercentage::length(e.right),
        top: LengthPercentage::length(e.top),
        bottom: LengthPercentage::length(e.bottom),
    }
}

fn edges_lpa(e: proto::Edges) -> Rect<LengthPercentageAuto> {
    Rect {
        left: LengthPercentageAuto::length(e.left),
        right: LengthPercentageAuto::length(e.right),
        top: LengthPercentageAuto::length(e.top),
        bottom: LengthPercentageAuto::length(e.bottom),
    }
}

/// Taffy's string type for named grid lines (its own alias is crate-private). Named lines
/// are not in the protocol, so this only has to match `Style`'s default parameter.
type GridName = String;

/// The min side of a track. The decoder never puts `fr` or `minmax` here.
fn min_track(track: &proto::GridTrack) -> MinTrackSizingFunction {
    match track {
        proto::GridTrack::Points(v) => MinTrackSizingFunction::length(*v),
        proto::GridTrack::Percent(p) => MinTrackSizingFunction::percent(*p),
        proto::GridTrack::MinContent => MinTrackSizingFunction::min_content(),
        proto::GridTrack::MaxContent => MinTrackSizingFunction::max_content(),
        proto::GridTrack::Auto | proto::GridTrack::Fr(_) | proto::GridTrack::MinMax { .. } => {
            MinTrackSizingFunction::auto()
        }
    }
}

/// The max side of a track. The decoder never puts `minmax` here.
fn max_track(track: &proto::GridTrack) -> MaxTrackSizingFunction {
    match track {
        proto::GridTrack::Points(v) => MaxTrackSizingFunction::length(*v),
        proto::GridTrack::Percent(p) => MaxTrackSizingFunction::percent(*p),
        proto::GridTrack::Fr(f) => MaxTrackSizingFunction::fr(*f),
        proto::GridTrack::MinContent => MaxTrackSizingFunction::min_content(),
        proto::GridTrack::MaxContent => MaxTrackSizingFunction::max_content(),
        proto::GridTrack::Auto | proto::GridTrack::MinMax { .. } => MaxTrackSizingFunction::auto(),
    }
}

fn track(track: &proto::GridTrack) -> TrackSizingFunction {
    match track {
        proto::GridTrack::MinMax { min, max } => MinMax {
            min: min_track(min),
            max: max_track(max),
        },
        // As in CSS, a bare `<n>fr` is `minmax(auto, <n>fr)`.
        proto::GridTrack::Fr(_) => MinMax {
            min: MinTrackSizingFunction::auto(),
            max: max_track(track),
        },
        other => MinMax {
            min: min_track(other),
            max: max_track(other),
        },
    }
}

fn template(tracks: &[proto::GridTrack]) -> Vec<GridTemplateComponent<GridName>> {
    tracks
        .iter()
        .map(|t| GridTemplateComponent::Single(track(t)))
        .collect()
}

/// `{ start, end, span }` → Taffy lines: both lines win over `span`; one line plus
/// `span` spans from (or back from) that line; `span` alone auto-places the item.
fn placement(p: proto::GridLine) -> Line<GridPlacement<GridName>> {
    let at = |n: i16| GridPlacement::<GridName>::from_line_index(n);
    let span = p
        .span
        .map_or(GridPlacement::Auto, GridPlacement::<GridName>::from_span);
    match (p.start, p.end) {
        (Some(start), Some(end)) => Line {
            start: at(start),
            end: at(end),
        },
        (Some(start), None) => Line {
            start: at(start),
            end: span,
        },
        (None, Some(end)) => Line {
            start: span,
            end: at(end),
        },
        (None, None) => Line {
            start: span,
            end: GridPlacement::Auto,
        },
    }
}

/// Translates engine-agnostic protocol style into a Taffy style.
///
/// Defaults intentionally follow React Native (column direction, `flex-shrink: 0`)
/// rather than CSS, which is the more predictable model for app UIs. `kind` is kept for
/// kind-specific defaults; `text` nodes are leaves, so flex settings only matter for
/// `box` nodes.
pub(crate) fn to_taffy(kind: proto::NodeKind, style: &proto::Style) -> Style {
    let mut s = Style {
        display: match style.display.unwrap_or_default() {
            proto::Display::Flex => Display::Flex,
            // A `text` node is a paragraph leaf: it has no layout children to grid.
            proto::Display::Grid if kind != proto::NodeKind::Box => Display::Flex,
            proto::Display::Grid => Display::Grid,
            proto::Display::None => Display::None,
        },
        flex_direction: match style.flex_direction.unwrap_or_default() {
            proto::FlexDirection::Row => FlexDirection::Row,
            proto::FlexDirection::Column => FlexDirection::Column,
            proto::FlexDirection::RowReverse => FlexDirection::RowReverse,
            proto::FlexDirection::ColumnReverse => FlexDirection::ColumnReverse,
        },
        flex_grow: style.flex_grow.unwrap_or(0.0),
        flex_shrink: style.flex_shrink.unwrap_or(0.0),
        ..Style::default()
    };
    s.position = match style.position.unwrap_or_default() {
        proto::Position::Relative => taffy::Position::Relative,
        proto::Position::Absolute => taffy::Position::Absolute,
    };
    let offsets = style.offsets();
    let offset = |d: Option<proto::Dimension>| d.map_or(LengthPercentageAuto::auto(), lpa);
    s.inset = Rect {
        left: offset(offsets.left),
        right: offset(offsets.right),
        top: offset(offsets.top),
        bottom: offset(offsets.bottom),
    };
    s.size = Size {
        width: style.width.map(dimension).unwrap_or(Dimension::auto()),
        height: style.height.map(dimension).unwrap_or(Dimension::auto()),
    };
    s.min_size = Size {
        width: style
            .min_width
            .map(lpa)
            .unwrap_or(LengthPercentageAuto::auto()),
        height: style
            .min_height
            .map(lpa)
            .unwrap_or(LengthPercentageAuto::auto()),
    };
    if let Some(p) = style.padding {
        s.padding = edges_lp(p);
    }
    if let Some(m) = style.margin {
        s.margin = edges_lpa(m);
    }
    if let Some(bw) = style.border_width {
        s.border = edges_lp(proto::Edges::all(bw));
    }
    // `columnGap` is the gap between columns (the width axis), `rowGap` between rows.
    let gap = |axis: Option<f32>| LengthPercentage::length(axis.or(style.gap).unwrap_or(0.0));
    s.gap = Size {
        width: gap(style.column_gap),
        height: gap(style.row_gap),
    };
    if let Some(columns) = &style.grid_template_columns {
        s.grid_template_columns = template(columns);
    }
    if let Some(rows) = &style.grid_template_rows {
        s.grid_template_rows = template(rows);
    }
    if let Some(rows) = &style.grid_auto_rows {
        s.grid_auto_rows = rows.iter().map(track).collect();
    }
    if let Some(column) = style.grid_column {
        s.grid_column = placement(column);
    }
    if let Some(row) = style.grid_row {
        s.grid_row = placement(row);
    }
    if let Some(a) = style.align_items {
        s.align_items = match a {
            proto::AlignItems::FlexStart => AlignItems::FLEX_START,
            proto::AlignItems::FlexEnd => AlignItems::FLEX_END,
            proto::AlignItems::Center => AlignItems::CENTER,
            proto::AlignItems::Stretch => AlignItems::STRETCH,
            proto::AlignItems::Baseline => AlignItems::BASELINE,
        };
    }
    if let Some(j) = style.justify_content {
        s.justify_content = match j {
            proto::JustifyContent::FlexStart => JustifyContent::FLEX_START,
            proto::JustifyContent::FlexEnd => JustifyContent::FLEX_END,
            proto::JustifyContent::Center => JustifyContent::CENTER,
            proto::JustifyContent::SpaceBetween => JustifyContent::SPACE_BETWEEN,
            proto::JustifyContent::SpaceAround => JustifyContent::SPACE_AROUND,
            proto::JustifyContent::SpaceEvenly => JustifyContent::SPACE_EVENLY,
        };
    }
    match style.overflow {
        // `Hidden` (not `Clip`) so a flex item's automatic minimum size is 0, as in CSS.
        Some(proto::Overflow::Hidden) => {
            s.overflow = Point {
                x: Overflow::Hidden,
                y: Overflow::Hidden,
            };
        }
        // No scrollbars are drawn, so none take space: `Scroll` then lays out exactly
        // like `Hidden`, and Taffy reports the scrollable range.
        Some(proto::Overflow::Scroll) => {
            s.overflow = Point {
                x: Overflow::Scroll,
                y: Overflow::Scroll,
            };
            s.scrollbar_width = 0.0;
        }
        Some(proto::Overflow::Visible) | None => {}
    }
    s
}
