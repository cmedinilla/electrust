//! Paint values: box shadows, gradients and the color-or-gradient [`Paint`].
//!
//! Each value has an object wire form and a CSS string form (parsed in [`crate::css`]);
//! both decode to the same type, and serialization always produces the object form.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::css::{self, CssParseError};
use crate::style::{Color, ColorParseError, Dimension};

/// A length in logical px or a percentage of a reference length (`"50%"` → `0.5`).
/// Wire format: a number, `"<n>px"` or `"<n>%"`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Dimension", into = "Dimension")]
pub enum LengthPercentage {
    Points(f32),
    Percent(f32),
}

impl LengthPercentage {
    pub const CENTER: LengthPercentage = LengthPercentage::Percent(0.5);

    /// The length in px against a `reference` length for percentages.
    pub fn resolve(self, reference: f32) -> f32 {
        match self {
            LengthPercentage::Points(p) => p,
            LengthPercentage::Percent(f) => f * reference,
        }
    }
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid length {0:?}: expected a number, \"<n>px\" or \"<n>%\"")]
pub struct LengthPercentageError(String);

impl TryFrom<Dimension> for LengthPercentage {
    type Error = LengthPercentageError;
    fn try_from(d: Dimension) -> Result<Self, Self::Error> {
        match d {
            Dimension::Points(p) if p.is_finite() => Ok(LengthPercentage::Points(p)),
            Dimension::Percent(f) if f.is_finite() => Ok(LengthPercentage::Percent(f)),
            other => Err(LengthPercentageError(format!("{other:?}"))),
        }
    }
}

impl From<LengthPercentage> for Dimension {
    fn from(l: LengthPercentage) -> Self {
        match l {
            LengthPercentage::Points(p) => Dimension::Points(p),
            LengthPercentage::Percent(f) => Dimension::Percent(f),
        }
    }
}

// ---- Box shadows ----

/// One box shadow. Lengths are logical px; `blur` is never negative. A shadow without
/// `color` uses the node's resolved text color, like CSS `currentColor`.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    pub inset: bool,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum PaintValueError {
    #[error(transparent)]
    Css(#[from] CssParseError),
    #[error(transparent)]
    Color(#[from] ColorParseError),
    #[error("invalid shadow: {0}")]
    Shadow(String),
    #[error("invalid gradient: {0}")]
    Gradient(String),
}

impl BoxShadow {
    /// Checks that every length is finite and `blur` is not negative.
    pub(crate) fn validated(self) -> Result<Self, String> {
        let lengths = [self.offset_x, self.offset_y, self.blur, self.spread];
        if lengths.iter().any(|l| !l.is_finite()) {
            return Err("lengths must be finite".into());
        }
        if self.blur < 0.0 {
            return Err(format!("blur {} must be >= 0", self.blur));
        }
        Ok(self)
    }
}

/// A field of the shadow object form. Kept raw so that errors keep their message (an
/// untagged enum would replace them with "did not match any variant").
#[derive(Deserialize)]
#[serde(untagged)]
enum ShadowField {
    Number(f32),
    Bool(bool),
    Text(String),
}

/// The object form as a map: a derived struct would also accept a JSON array, which
/// would make `[1, 2]` a shadow instead of a (bad) list of shadows.
type BoxShadowObject = BTreeMap<String, ShadowField>;

fn shadow_from_object(o: BoxShadowObject) -> Result<BoxShadow, PaintValueError> {
    let number = |key: &str| match o.get(key) {
        None => Ok(0.0),
        Some(ShadowField::Number(n)) => Ok(*n),
        Some(_) => Err(PaintValueError::Shadow(format!("{key:?} must be a number"))),
    };
    let color = match o.get("color") {
        None => None,
        Some(ShadowField::Text(c)) => Some(Color::parse(c)?),
        Some(_) => {
            return Err(PaintValueError::Shadow(
                "\"color\" must be a color string".into(),
            ));
        }
    };
    let inset = match o.get("inset") {
        None => false,
        Some(ShadowField::Bool(b)) => *b,
        Some(_) => {
            return Err(PaintValueError::Shadow(
                "\"inset\" must be a boolean".into(),
            ));
        }
    };
    BoxShadow {
        offset_x: number("offsetX")?,
        offset_y: number("offsetY")?,
        blur: number("blur")?,
        spread: number("spread")?,
        color,
        inset,
    }
    .validated()
    .map_err(PaintValueError::Shadow)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ShadowItemRepr {
    Text(String),
    Object(BoxShadowObject),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ShadowsRepr {
    One(ShadowItemRepr),
    Many(Vec<ShadowItemRepr>),
}

impl ShadowItemRepr {
    fn push_into(self, out: &mut Vec<BoxShadow>) -> Result<(), PaintValueError> {
        match self {
            ShadowItemRepr::Text(s) => out.extend(css::parse_shadow_list(&s)?),
            ShadowItemRepr::Object(o) => out.push(shadow_from_object(o)?),
        }
        Ok(())
    }
}

/// Decodes `boxShadow`: an object, a CSS string or an array of either, flattened in
/// order. `"none"` decodes to an empty list.
pub(crate) fn deserialize_box_shadows<'de, D>(d: D) -> Result<Option<Vec<BoxShadow>>, D::Error>
where
    D: Deserializer<'de>,
{
    let Some(repr) = Option::<ShadowsRepr>::deserialize(d)? else {
        return Ok(None);
    };
    let items = match repr {
        ShadowsRepr::One(item) => vec![item],
        ShadowsRepr::Many(items) => items,
    };
    let mut shadows = Vec::with_capacity(items.len());
    for item in items {
        item.push_into(&mut shadows)
            .map_err(serde::de::Error::custom)?;
    }
    Ok(Some(shadows))
}

// ---- Gradients ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HorizontalSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalSide {
    Top,
    Bottom,
}

/// Direction of a linear gradient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LinearDirection {
    /// Degrees, clockwise from "up" (0 points to the top, 90 to the right).
    Angle(f32),
    /// `to <side>` or `to <corner>`. The angle of a corner depends on the box, so it is
    /// resolved at paint time. At least one of the two is set.
    To {
        x: Option<HorizontalSide>,
        y: Option<VerticalSide>,
    },
}

impl LinearDirection {
    /// `to bottom`, the CSS default.
    pub const DEFAULT: LinearDirection = LinearDirection::Angle(180.0);

    /// Parses `"top"`, `"right"`, `"top right"`, `"right top"`, ... (no `to` prefix).
    pub(crate) fn parse_to(s: &str) -> Result<Self, String> {
        let mut x = None;
        let mut y = None;
        let mut count = 0;
        for word in s.split_whitespace() {
            count += 1;
            match word {
                "left" if x.is_none() => x = Some(HorizontalSide::Left),
                "right" if x.is_none() => x = Some(HorizontalSide::Right),
                "top" if y.is_none() => y = Some(VerticalSide::Top),
                "bottom" if y.is_none() => y = Some(VerticalSide::Bottom),
                _ => return Err(format!("invalid direction \"to {s}\"")),
            }
        }
        if count == 0 {
            return Err("\"to\" needs a side or a corner".into());
        }
        Ok(LinearDirection::To { x, y })
    }

    fn to_text(x: Option<HorizontalSide>, y: Option<VerticalSide>) -> String {
        let y = y.map(|y| match y {
            VerticalSide::Top => "top",
            VerticalSide::Bottom => "bottom",
        });
        let x = x.map(|x| match x {
            HorizontalSide::Left => "left",
            HorizontalSide::Right => "right",
        });
        [y, x].into_iter().flatten().collect::<Vec<_>>().join(" ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RadialShape {
    #[default]
    Ellipse,
    Circle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RadialSize {
    ClosestSide,
    ClosestCorner,
    FarthestSide,
    #[default]
    FarthestCorner,
}

impl RadialShape {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        match s {
            "ellipse" => Some(RadialShape::Ellipse),
            "circle" => Some(RadialShape::Circle),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            RadialShape::Ellipse => "ellipse",
            RadialShape::Circle => "circle",
        }
    }
}

impl RadialSize {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        match s {
            "closest-side" => Some(RadialSize::ClosestSide),
            "closest-corner" => Some(RadialSize::ClosestCorner),
            "farthest-side" => Some(RadialSize::FarthestSide),
            "farthest-corner" => Some(RadialSize::FarthestCorner),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            RadialSize::ClosestSide => "closest-side",
            RadialSize::ClosestCorner => "closest-corner",
            RadialSize::FarthestSide => "farthest-side",
            RadialSize::FarthestCorner => "farthest-corner",
        }
    }
}

/// A color stop. `position` is along the gradient line (linear) or the horizontal ray
/// (radial); a missing position is filled in at paint time, as in CSS.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorStop {
    pub color: Color,
    pub position: Option<LengthPercentage>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradient {
    pub direction: LinearDirection,
    pub stops: Vec<ColorStop>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RadialGradient {
    pub shape: RadialShape,
    pub size: RadialSize,
    pub center_x: LengthPercentage,
    pub center_y: LengthPercentage,
    pub stops: Vec<ColorStop>,
}

/// A linear or radial gradient with at least two stops.
///
/// Wire format: `{ "type": "linear", "angle"? | "to"?, "stops" }`,
/// `{ "type": "radial", "shape"?, "size"?, "center"?, "stops" }`, or a CSS
/// `linear-gradient(...)` / `radial-gradient(...)` string.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "GradientRepr", into = "GradientRepr")]
pub enum Gradient {
    Linear(LinearGradient),
    Radial(RadialGradient),
}

impl Gradient {
    pub fn stops(&self) -> &[ColorStop] {
        match self {
            Gradient::Linear(g) => &g.stops,
            Gradient::Radial(g) => &g.stops,
        }
    }

    pub(crate) fn validated(self) -> Result<Self, PaintValueError> {
        if self.stops().len() < 2 {
            return Err(PaintValueError::Gradient(format!(
                "needs at least 2 color stops, got {}",
                self.stops().len()
            )));
        }
        if let Gradient::Linear(LinearGradient {
            direction: LinearDirection::Angle(a),
            ..
        }) = &self
            && !a.is_finite()
        {
            return Err(PaintValueError::Gradient("angle must be finite".into()));
        }
        Ok(self)
    }
}

/// A raw length: a number or a string, validated after the untagged match.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum RawLength {
    Number(f32),
    Text(String),
}

impl RawLength {
    fn decode(self) -> Result<LengthPercentage, PaintValueError> {
        let dimension = match self {
            RawLength::Number(n) => Dimension::Points(n),
            RawLength::Text(s) => Dimension::try_from_text(&s)
                .map_err(|e| PaintValueError::Gradient(e.to_string()))?,
        };
        LengthPercentage::try_from(dimension).map_err(|e| PaintValueError::Gradient(e.to_string()))
    }

    fn encode(l: LengthPercentage) -> Self {
        match l {
            LengthPercentage::Points(p) => RawLength::Number(p),
            LengthPercentage::Percent(f) => RawLength::Text(format!("{}%", f * 100.0)),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum StopRepr {
    Color(String),
    Object {
        color: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<RawLength>,
    },
}

impl StopRepr {
    fn decode(self) -> Result<ColorStop, PaintValueError> {
        let (color, position) = match self {
            StopRepr::Color(c) => (c, None),
            StopRepr::Object { color, position } => (color, position),
        };
        Ok(ColorStop {
            color: Color::parse(&color)?,
            position: position.map(RawLength::decode).transpose()?,
        })
    }

    fn encode(stop: &ColorStop) -> Self {
        StopRepr::Object {
            color: stop.color.into(),
            position: stop.position.map(RawLength::encode),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct CenterRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    x: Option<RawLength>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    y: Option<RawLength>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum GradientObject {
    Linear {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        angle: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
        stops: Vec<StopRepr>,
    },
    Radial {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shape: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        center: Option<CenterRepr>,
        stops: Vec<StopRepr>,
    },
}

/// A gradient (object or CSS string), or for [`Paint`] also a color string.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum GradientRepr {
    Text(String),
    Object(GradientObject),
}

fn decode_stops(stops: Vec<StopRepr>) -> Result<Vec<ColorStop>, PaintValueError> {
    stops.into_iter().map(StopRepr::decode).collect()
}

impl TryFrom<GradientObject> for Gradient {
    type Error = PaintValueError;
    fn try_from(o: GradientObject) -> Result<Self, Self::Error> {
        let gradient = match o {
            GradientObject::Linear { angle, to, stops } => {
                let direction = match (angle, to) {
                    (Some(_), Some(_)) => {
                        return Err(PaintValueError::Gradient(
                            "\"angle\" and \"to\" cannot both be set".into(),
                        ));
                    }
                    (Some(a), None) => LinearDirection::Angle(a),
                    (None, Some(to)) => {
                        LinearDirection::parse_to(&to).map_err(PaintValueError::Gradient)?
                    }
                    (None, None) => LinearDirection::DEFAULT,
                };
                Gradient::Linear(LinearGradient {
                    direction,
                    stops: decode_stops(stops)?,
                })
            }
            GradientObject::Radial {
                shape,
                size,
                center,
                stops,
            } => {
                let shape = match shape {
                    None => RadialShape::default(),
                    Some(s) => RadialShape::parse(&s).ok_or_else(|| {
                        PaintValueError::Gradient(format!(
                            "shape {s:?}: expected \"ellipse\" or \"circle\""
                        ))
                    })?,
                };
                let size = match size {
                    None => RadialSize::default(),
                    Some(s) => RadialSize::parse(&s).ok_or_else(|| {
                        PaintValueError::Gradient(format!(
                            "size {s:?}: expected closest-side, closest-corner, farthest-side or farthest-corner"
                        ))
                    })?,
                };
                let (cx, cy) = match center {
                    None => (None, None),
                    Some(c) => (c.x, c.y),
                };
                let coord = |raw: Option<RawLength>| {
                    raw.map(RawLength::decode)
                        .transpose()
                        .map(|c| c.unwrap_or(LengthPercentage::CENTER))
                };
                Gradient::Radial(RadialGradient {
                    shape,
                    size,
                    center_x: coord(cx)?,
                    center_y: coord(cy)?,
                    stops: decode_stops(stops)?,
                })
            }
        };
        gradient.validated()
    }
}

impl TryFrom<GradientRepr> for Gradient {
    type Error = PaintValueError;
    fn try_from(repr: GradientRepr) -> Result<Self, Self::Error> {
        match repr {
            GradientRepr::Text(s) => Ok(css::parse_gradient(&s)?.validated()?),
            GradientRepr::Object(o) => Gradient::try_from(o),
        }
    }
}

impl From<Gradient> for GradientRepr {
    fn from(g: Gradient) -> Self {
        GradientRepr::Object(match g {
            Gradient::Linear(l) => {
                let (angle, to) = match l.direction {
                    LinearDirection::Angle(a) => (Some(a), None),
                    LinearDirection::To { x, y } => (None, Some(LinearDirection::to_text(x, y))),
                };
                GradientObject::Linear {
                    angle,
                    to,
                    stops: l.stops.iter().map(StopRepr::encode).collect(),
                }
            }
            Gradient::Radial(r) => GradientObject::Radial {
                shape: Some(r.shape.as_str().into()),
                size: Some(r.size.as_str().into()),
                center: Some(CenterRepr {
                    x: Some(RawLength::encode(r.center_x)),
                    y: Some(RawLength::encode(r.center_y)),
                }),
                stops: r.stops.iter().map(StopRepr::encode).collect(),
            },
        })
    }
}

/// Decodes `backgroundImage`: a gradient, or `"none"` for no image.
pub(crate) fn deserialize_background_image<'de, D>(d: D) -> Result<Option<Gradient>, D::Error>
where
    D: Deserializer<'de>,
{
    match Option::<GradientRepr>::deserialize(d)? {
        None => Ok(None),
        Some(GradientRepr::Text(s)) if s.trim() == "none" => Ok(None),
        Some(repr) => Gradient::try_from(repr)
            .map(Some)
            .map_err(serde::de::Error::custom),
    }
}

/// A color or a gradient (`borderColor`). A string starting with `#` is a color; any
/// other string, or an object, is a gradient.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "GradientRepr", into = "GradientRepr")]
pub enum Paint {
    Color(Color),
    Gradient(Gradient),
}

impl TryFrom<GradientRepr> for Paint {
    type Error = PaintValueError;
    fn try_from(repr: GradientRepr) -> Result<Self, Self::Error> {
        match repr {
            GradientRepr::Text(s) if s.trim_start().starts_with('#') => {
                Ok(Paint::Color(Color::parse(&s)?))
            }
            other => Gradient::try_from(other).map(Paint::Gradient),
        }
    }
}

impl From<Paint> for GradientRepr {
    fn from(p: Paint) -> Self {
        match p {
            Paint::Color(c) => GradientRepr::Text(c.into()),
            Paint::Gradient(g) => g.into(),
        }
    }
}

impl From<Color> for Paint {
    fn from(c: Color) -> Self {
        Paint::Color(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::Style;

    fn style(json: &str) -> Result<Style, serde_json::Error> {
        serde_json::from_str(json)
    }

    fn gradient(json: &str) -> Result<Gradient, serde_json::Error> {
        serde_json::from_str(json)
    }

    fn stop(color: Color) -> ColorStop {
        ColorStop {
            color,
            position: None,
        }
    }

    // ---- Shadows ----

    #[test]
    fn shadow_object() {
        let s = style(r##"{"boxShadow":{"offsetY":4,"blur":12,"color":"#00000040"}}"##).unwrap();
        assert_eq!(
            s.box_shadow,
            Some(vec![BoxShadow {
                offset_y: 4.0,
                blur: 12.0,
                color: Some(Color::rgba(0, 0, 0, 0x40)),
                ..BoxShadow::default()
            }])
        );
    }

    #[test]
    fn several_shadows_flattened_in_order() {
        let s = style(r##"{"boxShadow":[{"blur":2},"inset 0 1px #fff, 1px 1px"]}"##).unwrap();
        let shadows = s.box_shadow.unwrap();
        assert_eq!(shadows.len(), 3);
        assert_eq!(shadows[0].blur, 2.0);
        assert!(!shadows[0].inset);
        assert!(shadows[1].inset);
        assert_eq!(shadows[1].color, Some(Color::WHITE));
        assert_eq!(shadows[2].offset_x, 1.0);
    }

    #[test]
    fn shadow_none_and_null() {
        assert_eq!(
            style(r#"{"boxShadow":"none"}"#).unwrap().box_shadow,
            Some(vec![])
        );
        assert_eq!(style(r#"{"boxShadow":null}"#).unwrap().box_shadow, None);
    }

    #[test]
    fn invalid_shadows() {
        let err = style(r#"{"boxShadow":{"blur":-1}}"#).unwrap_err();
        assert!(err.to_string().contains("blur"), "{err}");
        assert!(style(r#"{"boxShadow":{"color":"black"}}"#).is_err());
        assert!(style(r#"{"boxShadow":"0 2em 4px #000"}"#).is_err());
        assert!(style(r#"{"boxShadow":[1, 2]}"#).is_err());
    }

    #[test]
    fn shadow_string_round_trip() {
        let s = style(r##"{"boxShadow":"0 2px 8px #0003"}"##).unwrap();
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(
            json,
            r##"{"boxShadow":[{"offsetX":0.0,"offsetY":2.0,"blur":8.0,"spread":0.0,"color":"#00000033","inset":false}]}"##
        );
        assert_eq!(style(&json).unwrap(), s);
    }

    // ---- Gradients ----

    #[test]
    fn linear_angle() {
        assert_eq!(
            gradient(r##"{"type":"linear","angle":90,"stops":["#000","#fff"]}"##).unwrap(),
            Gradient::Linear(LinearGradient {
                direction: LinearDirection::Angle(90.0),
                stops: vec![stop(Color::BLACK), stop(Color::WHITE)],
            })
        );
        let Gradient::Linear(default) =
            gradient(r##"{"type":"linear","stops":["#000","#fff"]}"##).unwrap()
        else {
            panic!("expected a linear gradient");
        };
        assert_eq!(default.direction, LinearDirection::DEFAULT);
    }

    #[test]
    fn linear_corner_direction() {
        let Gradient::Linear(g) =
            gradient(r##"{"type":"linear","to":"bottom left","stops":["#000","#fff"]}"##).unwrap()
        else {
            panic!("expected a linear gradient");
        };
        assert_eq!(
            g.direction,
            LinearDirection::To {
                x: Some(HorizontalSide::Left),
                y: Some(VerticalSide::Bottom)
            }
        );
    }

    #[test]
    fn conflicting_or_bad_direction() {
        let err = gradient(r##"{"type":"linear","angle":45,"to":"top","stops":["#000","#fff"]}"##)
            .unwrap_err();
        assert!(err.to_string().contains("angle"), "{err}");
        assert!(gradient(r##"{"type":"linear","to":"up","stops":["#000","#fff"]}"##).is_err());
        assert!(gradient(r##"{"type":"linear","to":"","stops":["#000","#fff"]}"##).is_err());
    }

    #[test]
    fn radial_circle_at_corner() {
        assert_eq!(
            gradient(
                r##"{"type":"radial","shape":"circle","center":{"x":0,"y":0},"stops":["#fff","#0000"]}"##
            )
            .unwrap(),
            Gradient::Radial(RadialGradient {
                shape: RadialShape::Circle,
                size: RadialSize::FarthestCorner,
                center_x: LengthPercentage::Points(0.0),
                center_y: LengthPercentage::Points(0.0),
                stops: vec![stop(Color::WHITE), stop(Color::TRANSPARENT)],
            })
        );
        let Gradient::Radial(defaults) =
            gradient(r##"{"type":"radial","center":{"y":"25%"},"stops":["#fff","#000"]}"##)
                .unwrap()
        else {
            panic!("expected a radial gradient");
        };
        assert_eq!(defaults.shape, RadialShape::Ellipse);
        assert_eq!(defaults.center_x, LengthPercentage::CENTER);
        assert_eq!(defaults.center_y, LengthPercentage::Percent(0.25));
    }

    #[test]
    fn unsupported_radial_values() {
        assert!(gradient(r##"{"type":"radial","size":"cover","stops":["#fff","#000"]}"##).is_err());
        assert!(
            gradient(r##"{"type":"radial","center":{"x":"auto"},"stops":["#fff","#000"]}"##)
                .is_err()
        );
        assert!(
            gradient(r##"{"type":"radial","shape":"square","stops":["#fff","#000"]}"##).is_err()
        );
        assert!(gradient(r##"{"type":"conic","stops":["#fff","#000"]}"##).is_err());
    }

    #[test]
    fn positioned_stop() {
        let g = gradient(
            r##"{"type":"linear","stops":[{"color":"#4c6ef5","position":"30%"},{"color":"#fff","position":120}]}"##,
        )
        .unwrap();
        assert_eq!(g.stops()[0].position, Some(LengthPercentage::Percent(0.3)));
        assert_eq!(g.stops()[1].position, Some(LengthPercentage::Points(120.0)));
        assert!(
            gradient(r##"{"type":"linear","stops":[{"color":"#000","position":"auto"},"#fff"]}"##)
                .is_err()
        );
    }

    #[test]
    fn too_few_stops() {
        let err = gradient(r##"{"type":"linear","stops":["#000"]}"##).unwrap_err();
        assert!(err.to_string().contains("2 color stops"), "{err}");
        assert!(gradient(r##"{"type":"radial","stops":[]}"##).is_err());
    }

    #[test]
    fn string_equals_object_form() {
        let from_string = gradient(r##""linear-gradient(135deg, #4c6ef5, #15aabf 80%)""##).unwrap();
        let from_object = gradient(
            r##"{"type":"linear","angle":135,"stops":["#4c6ef5",{"color":"#15aabf","position":"80%"}]}"##,
        )
        .unwrap();
        assert_eq!(from_string, from_object);
    }

    #[test]
    fn gradient_round_trips_as_object() {
        for source in [
            r##""linear-gradient(to top right, #000, #fff 20px)""##,
            r##""radial-gradient(circle closest-side at 25% 75%, #fff, #000)""##,
            r##""linear-gradient(45deg, #000 10%, #fff)""##,
        ] {
            let g = gradient(source).unwrap();
            let json = serde_json::to_string(&g).unwrap();
            assert!(json.starts_with('{'), "{json}");
            assert_eq!(gradient(&json).unwrap(), g, "{json}");
        }
    }

    // ---- Style properties ----

    #[test]
    fn background_image_values() {
        let s = style(r##"{"backgroundImage":"linear-gradient(#fff, #eee)"}"##).unwrap();
        assert!(matches!(s.background_image, Some(Gradient::Linear(_))));
        assert_eq!(
            style(r#"{"backgroundImage":"none"}"#)
                .unwrap()
                .background_image,
            None
        );
        assert!(style(r#"{"backgroundImage":"url(a.png)"}"#).is_err());
    }

    #[test]
    fn border_paint_values() {
        let s = style(r##"{"borderWidth":2,"borderColor":"linear-gradient(90deg, #f00, #00f)"}"##)
            .unwrap();
        assert!(matches!(
            s.border_color,
            Some(Paint::Gradient(Gradient::Linear(_)))
        ));
        let color = style(r##"{"borderColor":"#e3e6eb"}"##).unwrap();
        assert_eq!(
            color.border_color,
            Some(Paint::Color(Color::rgb(0xe3, 0xe6, 0xeb)))
        );
        assert_eq!(
            serde_json::to_string(&color).unwrap(),
            r##"{"borderColor":"#e3e6ebff"}"##
        );
        assert!(style(r#"{"borderColor":"red"}"#).is_err());
        assert!(style(r##"{"borderColor":"#12"}"##).is_err());
    }

    #[test]
    fn shadow_and_gradient_together() {
        let s = style(
            r##"{"boxShadow":"0 2px 8px #0003","backgroundImage":"linear-gradient(#fff, #eee)","width":10}"##,
        )
        .unwrap();
        assert_eq!(s.box_shadow.map(|v| v.len()), Some(1));
        assert!(s.background_image.is_some());
        assert!(s.width.is_some());
    }
}
