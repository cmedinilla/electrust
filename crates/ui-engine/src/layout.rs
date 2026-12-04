//! Style translation (protocol → Taffy) and absolute layout rects.

use core_protocol as proto;
use taffy::prelude::*;
use taffy::{Overflow, Point};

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

/// Translates engine-agnostic protocol style into a Taffy style.
///
/// Defaults intentionally follow React Native (column direction, `flex-shrink: 0`)
/// rather than CSS, which is the more predictable model for app UIs. `kind` is kept for
/// kind-specific defaults; `text` nodes are leaves, so flex settings only matter for
/// `box` nodes.
pub(crate) fn to_taffy(_kind: proto::NodeKind, style: &proto::Style) -> Style {
    let mut s = Style {
        display: match style.display.unwrap_or_default() {
            proto::Display::Flex => Display::Flex,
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
    if let Some(g) = style.gap {
        s.gap = Size {
            width: LengthPercentage::length(g),
            height: LengthPercentage::length(g),
        };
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
    if style.overflow == Some(proto::Overflow::Hidden) {
        // `Hidden` (not `Clip`) so a flex item's automatic minimum size is 0, as in CSS.
        s.overflow = Point {
            x: Overflow::Hidden,
            y: Overflow::Hidden,
        };
    }
    s
}
