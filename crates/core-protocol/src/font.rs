//! Font faces that JS registers for the whole app (an `@font-face` equivalent).

use serde::{Deserialize, Serialize};

use crate::{FontStyle, FontWeight};

/// A font file shipped with the app, registered under `family`.
///
/// `src` is relative to the directory of the app bundle. It never reaches outside it:
/// absolute paths and `..` segments are rejected at decode time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "FontFaceRepr")]
pub struct FontFace {
    pub family: String,
    pub src: String,
    /// Overrides the weight read from the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<FontWeight>,
    /// Overrides the style read from the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<FontStyle>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FontFaceRepr {
    family: String,
    src: String,
    #[serde(default)]
    weight: Option<FontWeight>,
    #[serde(default)]
    style: Option<FontStyle>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FontFaceError {
    #[error("font family must not be empty")]
    EmptyFamily,
    #[error("font src {0:?} must be a relative path inside the bundle directory")]
    InvalidSrc(String),
}

impl TryFrom<FontFaceRepr> for FontFace {
    type Error = FontFaceError;
    fn try_from(repr: FontFaceRepr) -> Result<Self, Self::Error> {
        if repr.family.trim().is_empty() {
            return Err(FontFaceError::EmptyFamily);
        }
        if !is_bundle_relative(&repr.src) {
            return Err(FontFaceError::InvalidSrc(repr.src));
        }
        Ok(Self {
            family: repr.family,
            src: repr.src,
            weight: repr.weight,
            style: repr.style,
        })
    }
}

/// `/`-separated, not absolute, no `..`, no backslashes or drive prefixes (so the rule
/// is the same on every OS).
fn is_bundle_relative(src: &str) -> bool {
    !src.is_empty()
        && !src.starts_with('/')
        && !src.contains('\\')
        && !src.contains(':')
        && src.split('/').all(|segment| segment != "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(json: &str) -> Result<FontFace, serde_json::Error> {
        serde_json::from_str(json)
    }

    #[test]
    fn minimal_descriptor() {
        let face = decode(r#"{ "family": "Inter", "src": "fonts/Inter-Regular.ttf" }"#).unwrap();
        assert_eq!(
            face,
            FontFace {
                family: "Inter".to_owned(),
                src: "fonts/Inter-Regular.ttf".to_owned(),
                weight: None,
                style: None,
            }
        );
    }

    #[test]
    fn weight_and_style_override() {
        let face =
            decode(r#"{ "family": "Inter", "src": "a.ttf", "weight": "bold", "style": "italic" }"#)
                .unwrap();
        assert_eq!(face.weight, Some(FontWeight::BOLD));
        assert_eq!(face.style, Some(FontStyle::Italic));
    }

    #[test]
    fn path_outside_the_bundle() {
        for src in [
            "../secrets/font.ttf",
            "fonts/../../a.ttf",
            "/usr/share/fonts/a.ttf",
            "C:/Windows/Fonts/a.ttf",
            "fonts\\a.ttf",
            "",
        ] {
            let json = format!(r#"{{ "family": "Inter", "src": {src:?} }}"#);
            let err = decode(&json).unwrap_err();
            assert!(err.to_string().contains("relative path"), "{src}: {err}");
        }
    }

    #[test]
    fn empty_family() {
        let err = decode(r#"{ "family": "", "src": "a.ttf" }"#).unwrap_err();
        assert!(err.to_string().contains("family"), "{err}");
    }

    #[test]
    fn round_trip() {
        let face = decode(r#"{ "family": "Inter", "src": "a.ttf", "weight": 600 }"#).unwrap();
        assert_eq!(
            serde_json::to_string(&face).unwrap(),
            r#"{"family":"Inter","src":"a.ttf","weight":600}"#
        );
    }
}
