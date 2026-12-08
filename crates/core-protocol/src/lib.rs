//! # core-protocol
//!
//! The contract between the JavaScript world (React custom renderer running inside
//! V8) and the native world (scene tree, layout, GPU renderer).
//!
//! This crate is intentionally dependency-light: it only knows about `serde`. It must
//! never depend on `deno_core`, `taffy`, `vello` or `winit`, so both sides of the bridge
//! can evolve independently.
//!
//! * JS → Rust: a [`UiBatch`] (`Vec<UiCommand>`) per React commit, for one window, plus
//!   requests to open ([`WindowOptions`]) and close windows, and app-wide font
//!   registrations ([`FontFace`]).
//! * Rust → JS: [`UiEvent`]s produced by hit-testing native input, and [`WindowEvent`]s.
//!
//! The TypeScript mirror of these types lives in
//! `packages/react-renderer/src/protocol.ts` and **must be kept in sync**.

mod css;
mod font;
mod grid;
mod paint;
mod style;
mod window;

pub use css::CssParseError;
pub use font::{FontFace, FontFaceError};
pub use grid::{GridLine, GridLineParseError, GridTrack, GridTrackParseError};
pub use paint::{
    BoxShadow, ColorStop, Gradient, HorizontalSide, LengthPercentage, LengthPercentageError,
    LinearDirection, LinearGradient, Paint, PaintValueError, RadialGradient, RadialShape,
    RadialSize, VerticalSide,
};
pub use style::{
    AlignItems, Color, ColorParseError, CornerRadii, Dimension, DimensionParseError, Direction,
    Display, Edges, FlexDirection, FontStyle, FontWeight, FontWeightParseError, Inset,
    JustifyContent, LanguageTag, LanguageTagParseError, LineHeight, LineHeightParseError, Overflow,
    Position, Style, TextAlign, UserSelect,
};
pub use window::{
    MAIN_WINDOW_ID, WindowEvent, WindowEventKind, WindowId, WindowOptions, WindowSizeError,
};

use serde::{Deserialize, Serialize};

/// Identifier of a node in the retained scene tree.
///
/// Allocated by the JS side (monotonic counter), unique across windows. [`ROOT_NODE_ID`]
/// is reserved for each window's root container, which exists natively with the window.
pub type NodeId = u32;

/// The node id of the implicit root container (the window content area).
pub const ROOT_NODE_ID: NodeId = 0;

/// Kind of a host node. Maps 1:1 to the JSX intrinsic elements of the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    /// `<box>`: a flex/grid container with background, border radius, etc.
    Box,
    /// `<text>`: a text container. Its children are [`NodeKind::RawText`] nodes.
    Text,
    /// A raw string child created by React's `createTextInstance`.
    RawText,
}

/// Event types a node may subscribe to. Only listeners that are actually registered in
/// JS are announced to Rust, so hit-testing can skip non-interactive nodes cheaply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EventKind {
    Click,
    PointerDown,
    PointerUp,
    PointerEnter,
    PointerLeave,
    /// A scroll container's offset changed (input, `scrollTo` or clamping).
    Scroll,
    /// A paragraph's selection changed through input or a content change.
    SelectionChange,
}

/// Serializable props of a host node. Function props (event handlers) never cross the
/// bridge: they stay in JS and only their presence is announced through `listeners`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Props {
    pub style: Style,
    pub listeners: Vec<EventKind>,
    /// Optional stable test/debug identifier (`testID` in JSX).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_id: Option<String>,
}

/// A single mutation of the retained scene tree.
///
/// The wire format is an internally tagged JSON-like object, e.g.
/// `{ "op": "appendChild", "parent": 0, "child": 3 }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum UiCommand {
    /// Create a detached node. It becomes visible once appended to an attached parent.
    CreateNode {
        id: NodeId,
        kind: NodeKind,
        #[serde(default)]
        props: Props,
    },
    /// Replace the props of a node (React 19 `commitUpdate` hands us the full new props).
    UpdateProps { id: NodeId, props: Props },
    /// Append `child` as the last child of `parent` (moving it if already attached).
    AppendChild { parent: NodeId, child: NodeId },
    /// Insert `child` into `parent` right before `before`.
    InsertBefore {
        parent: NodeId,
        child: NodeId,
        before: NodeId,
    },
    /// Detach `child` from `parent` and destroy its whole subtree.
    RemoveChild { parent: NodeId, child: NodeId },
    /// Set the content of a [`NodeKind::RawText`] node.
    SetText { id: NodeId, text: String },
    /// Scroll a scroll container to (`x`, `y`) in logical px, clamped to its range after
    /// the next layout. A missing axis keeps its current offset. Ignored for nodes that
    /// are not scroll containers.
    ScrollTo {
        id: NodeId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        x: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        y: Option<f32>,
    },
    /// Select a range of the paragraph rooted at `id`, or clear its selection. Offsets
    /// are UTF-16 code units, clamped and snapped to grapheme boundaries when applied.
    SetSelection {
        id: NodeId,
        #[serde(flatten)]
        selection: SelectionRequest,
    },
}

/// What a `setSelection` command asks for. Wire format: `start` and `end` together, or
/// neither (clear); one without the other fails to decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SelectionRequestRepr", into = "SelectionRequestRepr")]
pub enum SelectionRequest {
    /// `start` is the anchor and `end` the focus, so `start` may be greater than `end`.
    Range {
        start: u32,
        end: u32,
    },
    Clear,
}

#[derive(Serialize, Deserialize)]
struct SelectionRequestRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end: Option<u32>,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("setSelection needs both `start` and `end`, or neither to clear")]
pub struct SelectionRequestError;

impl TryFrom<SelectionRequestRepr> for SelectionRequest {
    type Error = SelectionRequestError;
    fn try_from(repr: SelectionRequestRepr) -> Result<Self, Self::Error> {
        match (repr.start, repr.end) {
            (Some(start), Some(end)) => Ok(Self::Range { start, end }),
            (None, None) => Ok(Self::Clear),
            _ => Err(SelectionRequestError),
        }
    }
}

impl From<SelectionRequest> for SelectionRequestRepr {
    fn from(request: SelectionRequest) -> Self {
        match request {
            SelectionRequest::Range { start, end } => Self {
                start: Some(start),
                end: Some(end),
            },
            SelectionRequest::Clear => Self {
                start: None,
                end: None,
            },
        }
    }
}

/// One React commit worth of mutations, applied atomically by the UI engine.
pub type UiBatch = Vec<UiCommand>;

/// Pointer button, following the DOM `MouseEvent.button` numbering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PointerButton {
    Primary,
    Secondary,
    Auxiliary,
}

/// Native → JS event, produced after hit-testing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiEvent {
    /// The window the input happened in.
    pub window: WindowId,
    /// The deepest node under the pointer that listens to `kind`.
    pub target: NodeId,
    pub kind: EventKind,
    /// Pointer position in logical pixels, relative to the window.
    pub x: f32,
    pub y: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button: Option<PointerButton>,
    /// The target's new scroll offset, for `scroll` events only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_x: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_y: Option<f32>,
    /// The target's selection (UTF-16 anchor and focus), for `selectionChange` events
    /// only; both missing when the selection was cleared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection_start: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection_end: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_batch_from_js_shape() {
        let json = r##"[
            { "op": "createNode", "id": 1, "kind": "box",
              "props": { "style": { "width": 100, "height": "50%", "backgroundColor": "#ff0000",
                                    "padding": 8, "borderRadius": 6 },
                         "listeners": ["click"] } },
            { "op": "createNode", "id": 2, "kind": "rawText" },
            { "op": "setText", "id": 2, "text": "hello" },
            { "op": "appendChild", "parent": 1, "child": 2 },
            { "op": "appendChild", "parent": 0, "child": 1 },
            { "op": "insertBefore", "parent": 0, "child": 3, "before": 1 },
            { "op": "removeChild", "parent": 0, "child": 3 }
        ]"##;
        let batch: UiBatch = serde_json::from_str(json).expect("valid batch");
        assert_eq!(batch.len(), 7);
        match &batch[0] {
            UiCommand::CreateNode { id, kind, props } => {
                assert_eq!(*id, 1);
                assert_eq!(*kind, NodeKind::Box);
                assert_eq!(props.style.width, Some(Dimension::Points(100.0)));
                assert_eq!(props.style.height, Some(Dimension::Percent(0.5)));
                assert_eq!(props.style.background_color, Some(Color::rgb(255, 0, 0)));
                assert_eq!(props.style.padding, Some(Edges::all(8.0)));
                assert_eq!(props.listeners, vec![EventKind::Click]);
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn ignores_unknown_style_properties() {
        let style: Style =
            serde_json::from_str(r##"{"textShadow":"0 1px #000","width":10}"##).unwrap();
        assert_eq!(style.width, Some(Dimension::Points(10.0)));
    }

    #[test]
    fn deserializes_radii_shadows_and_gradients_from_js_shape() {
        let json = r##"[
            { "op": "updateProps", "id": 1,
              "props": { "style": {
                  "borderRadius": { "topLeft": 12, "topRight": 12 },
                  "borderBottomLeftRadius": 4,
                  "boxShadow": [{ "offsetY": 2, "blur": 8, "color": "#0003" }, "inset 0 1px #fff"],
                  "backgroundImage": { "type": "radial", "shape": "circle", "stops": ["#fff", "#000"] },
                  "borderWidth": 1,
                  "borderColor": "linear-gradient(to right, #f00, #00f)" },
                "listeners": [] } }
        ]"##;
        let batch: UiBatch = serde_json::from_str(json).expect("valid batch");
        let UiCommand::UpdateProps { props, .. } = &batch[0] else {
            panic!("unexpected {:?}", batch[0]);
        };
        let style = &props.style;
        assert_eq!(
            style.corner_radii(),
            CornerRadii {
                top_left: 12.0,
                top_right: 12.0,
                bottom_right: 0.0,
                bottom_left: 4.0
            }
        );
        let shadows = style.box_shadow.as_deref().unwrap_or_default();
        assert_eq!(shadows.len(), 2);
        assert!(shadows[1].inset);
        assert!(matches!(style.background_image, Some(Gradient::Radial(_))));
        assert!(matches!(style.border_color, Some(Paint::Gradient(_))));

        // An invalid value rejects the whole batch, like any other bad style value.
        let bad = json.replace("inset 0 1px #fff", "inset 0 1em #fff");
        assert!(serde_json::from_str::<UiBatch>(&bad).is_err());
    }

    #[test]
    fn serializes_event_for_js() {
        let ev = UiEvent {
            window: MAIN_WINDOW_ID,
            target: 4,
            kind: EventKind::Click,
            x: 1.0,
            y: 2.0,
            button: Some(PointerButton::Primary),
            scroll_x: None,
            scroll_y: None,
            selection_start: None,
            selection_end: None,
        };
        let json = serde_json::to_string(&ev).unwrap();
        assert_eq!(
            json,
            r#"{"window":0,"target":4,"kind":"click","x":1.0,"y":2.0,"button":"primary"}"#
        );
    }

    fn selection_event(selection: Option<(u32, u32)>) -> UiEvent {
        UiEvent {
            window: MAIN_WINDOW_ID,
            target: 7,
            kind: EventKind::SelectionChange,
            x: 40.0,
            y: 12.0,
            button: None,
            scroll_x: None,
            scroll_y: None,
            selection_start: selection.map(|s| s.0),
            selection_end: selection.map(|s| s.1),
        }
    }

    #[test]
    fn serializing_a_selection_change() {
        assert_eq!(
            serde_json::to_string(&selection_event(Some((6, 11)))).unwrap(),
            r#"{"window":0,"target":7,"kind":"selectionChange","x":40.0,"y":12.0,"selectionStart":6,"selectionEnd":11}"#
        );
    }

    #[test]
    fn serializing_a_cleared_selection() {
        let json = serde_json::to_string(&selection_event(None)).unwrap();
        assert!(json.contains(r#""kind":"selectionChange""#), "{json}");
        assert!(
            !json.contains("selectionStart") && !json.contains("selectionEnd"),
            "{json}"
        );
    }

    #[test]
    fn set_selection_select_a_range() {
        let cmd: UiCommand =
            serde_json::from_str(r#"{ "op": "setSelection", "id": 7, "start": 0, "end": 5 }"#)
                .unwrap();
        assert_eq!(
            cmd,
            UiCommand::SetSelection {
                id: 7,
                selection: SelectionRequest::Range { start: 0, end: 5 }
            }
        );
        assert_eq!(
            serde_json::to_string(&cmd).unwrap(),
            r#"{"op":"setSelection","id":7,"start":0,"end":5}"#
        );
    }

    #[test]
    fn set_selection_clear() {
        let cmd: UiCommand = serde_json::from_str(r#"{ "op": "setSelection", "id": 7 }"#).unwrap();
        assert_eq!(
            cmd,
            UiCommand::SetSelection {
                id: 7,
                selection: SelectionRequest::Clear
            }
        );
        assert_eq!(
            serde_json::to_string(&cmd).unwrap(),
            r#"{"op":"setSelection","id":7}"#
        );
    }

    #[test]
    fn set_selection_half_a_range() {
        for json in [
            r#"{ "op": "setSelection", "id": 7, "start": 2 }"#,
            r#"{ "op": "setSelection", "id": 7, "end": 2 }"#,
            r#"{ "op": "setSelection", "id": 7, "start": -1, "end": 2 }"#,
        ] {
            assert!(serde_json::from_str::<UiCommand>(json).is_err(), "{json}");
        }
    }

    #[test]
    fn deserializes_scroll_on_one_axis() {
        let cmd: UiCommand = serde_json::from_str(r#"{ "op": "scrollTo", "id": 5, "y": 120 }"#)
            .expect("valid scrollTo");
        assert_eq!(
            cmd,
            UiCommand::ScrollTo {
                id: 5,
                x: None,
                y: Some(120.0)
            }
        );
        assert_eq!(
            serde_json::to_string(&cmd).unwrap(),
            r#"{"op":"scrollTo","id":5,"y":120.0}"#
        );
    }

    #[test]
    fn serializes_scroll_event_for_js() {
        let ev = UiEvent {
            window: MAIN_WINDOW_ID,
            target: 5,
            kind: EventKind::Scroll,
            x: 0.0,
            y: 0.0,
            button: None,
            scroll_x: Some(0.0),
            scroll_y: Some(120.0),
            selection_start: None,
            selection_end: None,
        };
        assert_eq!(
            serde_json::to_string(&ev).unwrap(),
            r#"{"window":0,"target":5,"kind":"scroll","x":0.0,"y":0.0,"scrollX":0.0,"scrollY":120.0}"#
        );
    }
}
