//! CSS Grid values: track sizes and item placements.
//!
//! Like the rest of the protocol these are engine-agnostic; `ui-engine` translates them
//! into Taffy's grid types. Templates are plain JSON arrays of tracks: repetition
//! (`repeat()`) is done in JS, e.g. `Array(3).fill("1fr")`.

use serde::{Deserialize, Serialize};

/// The size of one grid track.
///
/// Wire format: a number (logical px), `"25%"`, `"1fr"`, `"auto"`, `"min-content"`,
/// `"max-content"`, or `{ "min": <track>, "max": <track> }` for `minmax(min, max)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "GridTrackRepr", into = "GridTrackRepr")]
pub enum GridTrack {
    Points(f32),
    /// Fraction of the grid's content box (`"25%"` → `0.25`).
    Percent(f32),
    /// A share of the free space (`"2fr"` → `2.0`).
    Fr(f32),
    Auto,
    MinContent,
    MaxContent,
    /// `minmax(min, max)`. `min` is never `Fr` or `MinMax`, and `max` is never `MinMax`.
    MinMax {
        min: Box<GridTrack>,
        max: Box<GridTrack>,
    },
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid grid track {0}")]
pub struct GridTrackParseError(String);

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum GridTrackRepr {
    Number(f32),
    Text(String),
    MinMax {
        min: Box<GridTrackRepr>,
        max: Box<GridTrackRepr>,
    },
}

/// A finite, non-negative number, or `None`.
fn size(value: f32) -> Option<f32> {
    (value.is_finite() && value >= 0.0).then_some(value)
}

fn parse_keyword_or_unit(text: &str) -> Option<GridTrack> {
    let t = text.trim();
    let number = |s: &str| s.trim().parse::<f32>().ok().and_then(size);
    match t {
        "auto" => Some(GridTrack::Auto),
        "min-content" => Some(GridTrack::MinContent),
        "max-content" => Some(GridTrack::MaxContent),
        _ => {
            if let Some(fr) = t.strip_suffix("fr") {
                number(fr).map(GridTrack::Fr)
            } else if let Some(pct) = t.strip_suffix('%') {
                number(pct).map(|p| GridTrack::Percent(p / 100.0))
            } else {
                number(t.strip_suffix("px").unwrap_or(t)).map(GridTrack::Points)
            }
        }
    }
}

impl TryFrom<GridTrackRepr> for GridTrack {
    type Error = GridTrackParseError;
    fn try_from(value: GridTrackRepr) -> Result<Self, Self::Error> {
        match value {
            GridTrackRepr::Number(n) => size(n)
                .map(GridTrack::Points)
                .ok_or_else(|| GridTrackParseError(format!("{n}: sizes must be >= 0"))),
            GridTrackRepr::Text(s) => parse_keyword_or_unit(&s).ok_or_else(|| {
                GridTrackParseError(format!(
                    "{s:?}: expected a number, \"<n>%\", \"<n>fr\", \"auto\", \"min-content\", \"max-content\" or {{ min, max }}"
                ))
            }),
            GridTrackRepr::MinMax { min, max } => {
                let min = GridTrack::try_from(*min)?;
                let max = GridTrack::try_from(*max)?;
                if matches!(min, GridTrack::Fr(_) | GridTrack::MinMax { .. }) {
                    return Err(GridTrackParseError(
                        "minmax: the min cannot be a flex fraction or another minmax".into(),
                    ));
                }
                if matches!(max, GridTrack::MinMax { .. }) {
                    return Err(GridTrackParseError(
                        "minmax: the max cannot be another minmax".into(),
                    ));
                }
                Ok(GridTrack::MinMax {
                    min: Box::new(min),
                    max: Box::new(max),
                })
            }
        }
    }
}

impl From<GridTrack> for GridTrackRepr {
    fn from(value: GridTrack) -> Self {
        match value {
            GridTrack::Points(n) => GridTrackRepr::Number(n),
            GridTrack::Percent(p) => GridTrackRepr::Text(format!("{}%", p * 100.0)),
            GridTrack::Fr(f) => GridTrackRepr::Text(format!("{f}fr")),
            GridTrack::Auto => GridTrackRepr::Text("auto".into()),
            GridTrack::MinContent => GridTrackRepr::Text("min-content".into()),
            GridTrack::MaxContent => GridTrackRepr::Text("max-content".into()),
            GridTrack::MinMax { min, max } => GridTrackRepr::MinMax {
                min: Box::new((*min).into()),
                max: Box::new((*max).into()),
            },
        }
    }
}

/// Where a grid item sits on one axis (`gridColumn` or `gridRow`).
///
/// Wire format: a line number (`2`, or `-1` for the last explicit line), meaning the
/// start line, or `{ "start"?, "end"?, "span"? }`. Lines are 1-based and never 0; a span
/// is at least 1. When both lines are set, `span` is ignored, as in CSS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "GridLineRepr", into = "GridLineRepr")]
pub struct GridLine {
    pub start: Option<i16>,
    pub end: Option<i16>,
    pub span: Option<u16>,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid grid placement: {0}")]
pub struct GridLineParseError(String);

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum GridLineRepr {
    Line(i64),
    Placement(PlacementRepr),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacementRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    span: Option<i64>,
}

fn line(value: i64) -> Result<i16, GridLineParseError> {
    match i16::try_from(value) {
        Ok(0) => Err(GridLineParseError("line 0 does not exist".into())),
        Ok(line) => Ok(line),
        Err(_) => Err(GridLineParseError(format!("line {value} is out of range"))),
    }
}

impl TryFrom<GridLineRepr> for GridLine {
    type Error = GridLineParseError;
    fn try_from(value: GridLineRepr) -> Result<Self, Self::Error> {
        match value {
            GridLineRepr::Line(n) => Ok(GridLine {
                start: Some(line(n)?),
                ..GridLine::default()
            }),
            GridLineRepr::Placement(p) => Ok(GridLine {
                start: p.start.map(line).transpose()?,
                end: p.end.map(line).transpose()?,
                span: p
                    .span
                    .map(|s| match u16::try_from(s) {
                        Ok(0) | Err(_) => {
                            Err(GridLineParseError(format!("span {s} must be in 1..=65535")))
                        }
                        Ok(span) => Ok(span),
                    })
                    .transpose()?,
            }),
        }
    }
}

impl From<GridLine> for GridLineRepr {
    fn from(value: GridLine) -> Self {
        match value {
            GridLine {
                start: Some(start),
                end: None,
                span: None,
            } => GridLineRepr::Line(start.into()),
            GridLine { start, end, span } => GridLineRepr::Placement(PlacementRepr {
                start: start.map(i64::from),
                end: end.map(i64::from),
                span: span.map(i64::from),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(json: &str) -> Result<GridTrack, serde_json::Error> {
        serde_json::from_str(json)
    }

    fn placement(json: &str) -> Result<GridLine, serde_json::Error> {
        serde_json::from_str(json)
    }

    #[test]
    fn track_values() {
        assert_eq!(track("100").unwrap(), GridTrack::Points(100.0));
        assert_eq!(track(r#""25%""#).unwrap(), GridTrack::Percent(0.25));
        assert_eq!(track(r#""1fr""#).unwrap(), GridTrack::Fr(1.0));
        assert_eq!(track(r#""0.5fr""#).unwrap(), GridTrack::Fr(0.5));
        assert_eq!(track(r#""auto""#).unwrap(), GridTrack::Auto);
        assert_eq!(track(r#""min-content""#).unwrap(), GridTrack::MinContent);
        assert_eq!(track(r#""max-content""#).unwrap(), GridTrack::MaxContent);
    }

    #[test]
    fn minmax_track() {
        assert_eq!(
            track(r#"{ "min": 100, "max": "1fr" }"#).unwrap(),
            GridTrack::MinMax {
                min: Box::new(GridTrack::Points(100.0)),
                max: Box::new(GridTrack::Fr(1.0)),
            }
        );
    }

    #[test]
    fn invalid_tracks() {
        for json in [
            r#""repeat(3, 1fr)""#,
            r#""-1fr""#,
            r#"{ "min": "1fr", "max": 100 }"#,
            r#"{ "min": 10, "max": { "min": 1, "max": 2 } }"#,
            r#"{ "min": 10 }"#,
            "-5",
            r#""fr""#,
            "true",
        ] {
            assert!(track(json).is_err(), "{json} should not decode");
        }
    }

    #[test]
    fn tracks_round_trip() {
        for json in [
            "100.0",
            r#""25%""#,
            r#""2fr""#,
            r#""min-content""#,
            r#"{"min":100.0,"max":"1fr"}"#,
        ] {
            let decoded = track(json).unwrap();
            assert_eq!(serde_json::to_string(&decoded).unwrap(), json);
        }
    }

    #[test]
    fn placement_values() {
        assert_eq!(
            placement("3").unwrap(),
            GridLine {
                start: Some(3),
                ..GridLine::default()
            }
        );
        assert_eq!(
            placement(r#"{ "start": 1, "span": 2 }"#).unwrap(),
            GridLine {
                start: Some(1),
                end: None,
                span: Some(2)
            }
        );
        // Negative line: from the first to the last explicit line.
        assert_eq!(
            placement(r#"{ "start": 1, "end": -1 }"#).unwrap(),
            GridLine {
                start: Some(1),
                end: Some(-1),
                span: None
            }
        );
        assert_eq!(placement("{}").unwrap(), GridLine::default());
    }

    #[test]
    fn invalid_placements() {
        for json in [
            "0",
            r#"{ "start": 0 }"#,
            r#"{ "span": 0 }"#,
            r#"{ "span": -2 }"#,
            "40000",
            r#"{ "span": 70000 }"#,
            r#"{ "start": 1, "stop": 2 }"#,
            "1.5",
            r#""2""#,
        ] {
            assert!(placement(json).is_err(), "{json} should not decode");
        }
    }

    #[test]
    fn placements_round_trip() {
        for json in [
            "3",
            r#"{"start":1,"span":2}"#,
            r#"{"start":1,"end":-1}"#,
            "{}",
        ] {
            let decoded = placement(json).unwrap();
            assert_eq!(serde_json::to_string(&decoded).unwrap(), json);
        }
    }
}
