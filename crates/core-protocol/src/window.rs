//! Windows: ids, the options JS opens them with, and window-level events.

use serde::{Deserialize, Serialize};

/// Identifier of a window. Allocated by the JS side; [`MAIN_WINDOW_ID`] is reserved
/// for the main window, which the native side opens at startup.
pub type WindowId = u32;

/// The main window. Closing it exits the application.
pub const MAIN_WINDOW_ID: WindowId = 0;

/// Options of a window opened from JS. Every field is optional on the wire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "WindowOptionsRepr")]
pub struct WindowOptions {
    pub title: String,
    /// Initial inner size in logical pixels (always positive).
    pub width: f32,
    pub height: f32,
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "Electrust".to_owned(),
            width: 800.0,
            height: 600.0,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WindowOptionsRepr {
    title: Option<String>,
    width: Option<f32>,
    height: Option<f32>,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("window size must be a positive number of logical pixels, got {0}")]
pub struct WindowSizeError(f32);

impl TryFrom<WindowOptionsRepr> for WindowOptions {
    type Error = WindowSizeError;
    fn try_from(repr: WindowOptionsRepr) -> Result<Self, Self::Error> {
        let defaults = Self::default();
        let size = |value: Option<f32>, default: f32| match value {
            None => Ok(default),
            Some(px) if px.is_finite() && px > 0.0 => Ok(px),
            Some(px) => Err(WindowSizeError(px)),
        };
        Ok(Self {
            title: repr.title.unwrap_or(defaults.title),
            width: size(repr.width, defaults.width)?,
            height: size(repr.height, defaults.height)?,
        })
    }
}

/// What happened to a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowEventKind {
    /// The native side closed the window (the user did) without JS asking for it.
    Closed,
}

/// Native → JS window-level event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowEvent {
    pub window: WindowId,
    pub kind: WindowEventKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_options_take_defaults() {
        let options: WindowOptions = serde_json::from_str(r#"{ "title": "Details" }"#).unwrap();
        assert_eq!(
            options,
            WindowOptions {
                title: "Details".to_owned(),
                width: 800.0,
                height: 600.0
            }
        );
        let empty: WindowOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, WindowOptions::default());
    }

    #[test]
    fn rejects_non_positive_sizes() {
        for json in [r#"{ "width": 0 }"#, r#"{ "height": -5 }"#] {
            let err = serde_json::from_str::<WindowOptions>(json).unwrap_err();
            assert!(err.to_string().contains("positive"), "{err}");
        }
    }

    #[test]
    fn serializes_close_event() {
        let event = WindowEvent {
            window: 2,
            kind: WindowEventKind::Closed,
        };
        assert_eq!(
            serde_json::to_string(&event).unwrap(),
            r#"{"window":2,"kind":"closed"}"#
        );
    }
}
