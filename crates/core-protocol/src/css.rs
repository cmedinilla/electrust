//! A narrow parser for the CSS string forms of `boxShadow` and gradients.
//!
//! It is not a general CSS parser: it understands exactly the grammars in the
//! `ui-protocol` spec (hex colors, px or unitless lengths, percentages, angles and the
//! gradient keywords) and rejects everything else, so a value is never half-understood.

use crate::paint::{
    BoxShadow, ColorStop, Gradient, LengthPercentage, LinearDirection, LinearGradient,
    RadialGradient, RadialShape, RadialSize,
};
use crate::style::Color;

#[derive(Debug, Clone, thiserror::Error)]
#[error("invalid CSS value {input:?}: {reason}")]
pub struct CssParseError {
    input: String,
    reason: String,
}

fn error(input: &str, reason: impl Into<String>) -> CssParseError {
    CssParseError {
        input: input.to_owned(),
        reason: reason.into(),
    }
}

/// Splits `s` on commas that are not inside parentheses. Every part is trimmed.
fn split_top_level(s: &str) -> Result<Vec<&str>, String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1).ok_or("unbalanced \")\"")?,
            ',' if depth == 0 => {
                parts.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err("unbalanced \"(\"".into());
    }
    parts.push(s[start..].trim());
    if parts.iter().any(|p| p.is_empty()) {
        return Err("empty item in a comma-separated list".into());
    }
    Ok(parts)
}

fn finite(n: f32) -> Option<f32> {
    n.is_finite().then_some(n)
}

/// `<n>` or `<n>px`.
fn parse_length(token: &str) -> Option<f32> {
    let number = token.strip_suffix("px").unwrap_or(token);
    // `"px"` alone would otherwise parse as an empty number.
    if number.is_empty() {
        return None;
    }
    number.parse::<f32>().ok().and_then(finite)
}

/// `<n>`, `<n>px` or `<n>%`.
fn parse_length_percentage(token: &str) -> Option<LengthPercentage> {
    match token.strip_suffix('%') {
        Some(pct) => pct
            .parse::<f32>()
            .ok()
            .and_then(finite)
            .map(|p| LengthPercentage::Percent(p / 100.0)),
        None => parse_length(token).map(LengthPercentage::Points),
    }
}

/// An angle in degrees from `<n>deg`, `<n>grad`, `<n>rad`, `<n>turn` or a bare `0`.
fn parse_angle(token: &str) -> Option<f32> {
    let (number, to_degrees): (&str, f32) = if let Some(n) = token.strip_suffix("deg") {
        (n, 1.0)
    } else if let Some(n) = token.strip_suffix("grad") {
        (n, 0.9)
    } else if let Some(n) = token.strip_suffix("rad") {
        (n, 180.0 / std::f32::consts::PI)
    } else if let Some(n) = token.strip_suffix("turn") {
        (n, 360.0)
    } else if token == "0" {
        ("0", 0.0)
    } else {
        return None;
    };
    if number.is_empty() {
        return None;
    }
    number
        .parse::<f32>()
        .ok()
        .and_then(|n| finite(n * to_degrees))
}

// ---- Shadows ----

/// Parses `"none"` or a comma-separated list of shadows.
pub(crate) fn parse_shadow_list(input: &str) -> Result<Vec<BoxShadow>, CssParseError> {
    let s = input.trim();
    if s == "none" {
        return Ok(Vec::new());
    }
    if s.is_empty() {
        return Err(error(input, "empty shadow"));
    }
    split_top_level(s)
        .map_err(|reason| error(input, reason))?
        .into_iter()
        .map(|part| parse_shadow(part).map_err(|reason| error(input, reason)))
        .collect()
}

/// `[inset] <x> <y> [<blur> [<spread>]] [<color>]`, with `inset` and the color allowed
/// on either side of the lengths.
fn parse_shadow(s: &str) -> Result<BoxShadow, String> {
    let mut lengths: Vec<f32> = Vec::with_capacity(4);
    let mut lengths_closed = false;
    let mut color = None;
    let mut inset = false;
    for token in s.split_whitespace() {
        if let Some(len) = parse_length(token) {
            if lengths_closed {
                return Err(format!("{s:?}: the lengths must be written together"));
            }
            lengths.push(len);
            continue;
        }
        lengths_closed |= !lengths.is_empty();
        if token == "inset" && !inset {
            inset = true;
        } else if token.starts_with('#') && color.is_none() {
            color = Some(Color::parse(token).map_err(|e| e.to_string())?);
        } else {
            return Err(format!("unexpected {token:?} in shadow {s:?}"));
        }
    }
    if !(2..=4).contains(&lengths.len()) {
        return Err(format!(
            "shadow {s:?} needs 2 to 4 lengths (x, y, blur, spread), got {}",
            lengths.len()
        ));
    }
    let at = |i: usize| lengths.get(i).copied().unwrap_or(0.0);
    BoxShadow {
        offset_x: at(0),
        offset_y: at(1),
        blur: at(2),
        spread: at(3),
        color,
        inset,
    }
    .validated()
}

// ---- Gradients ----

/// Parses `linear-gradient(...)` or `radial-gradient(...)`.
pub(crate) fn parse_gradient(input: &str) -> Result<Gradient, CssParseError> {
    let s = input.trim();
    let (radial, args) = if let Some(rest) = s.strip_prefix("linear-gradient(") {
        (false, rest)
    } else if let Some(rest) = s.strip_prefix("radial-gradient(") {
        (true, rest)
    } else {
        return Err(error(
            input,
            "expected linear-gradient(...) or radial-gradient(...)",
        ));
    };
    let args = args
        .strip_suffix(')')
        .ok_or_else(|| error(input, "missing closing \")\""))?;
    let parts = split_top_level(args).map_err(|reason| error(input, reason))?;
    let result = if radial {
        parse_radial(&parts)
    } else {
        parse_linear(&parts)
    };
    result.map_err(|reason| error(input, reason))
}

fn parse_linear(parts: &[&str]) -> Result<Gradient, String> {
    let (direction, stops) = match parts.split_first() {
        Some((first, rest)) => {
            if let Some(to) = first.strip_prefix("to ") {
                (LinearDirection::parse_to(to)?, rest)
            } else if let Some(angle) = parse_angle(first) {
                (LinearDirection::Angle(angle), rest)
            } else {
                (LinearDirection::DEFAULT, parts)
            }
        }
        None => (LinearDirection::DEFAULT, parts),
    };
    Ok(Gradient::Linear(LinearGradient {
        direction,
        stops: parse_stops(stops)?,
    }))
}

fn parse_radial(parts: &[&str]) -> Result<Gradient, String> {
    let mut shape = None;
    let mut size = None;
    let mut center = (LengthPercentage::CENTER, LengthPercentage::CENTER);
    let mut stops = parts;
    if let Some((first, rest)) = parts.split_first() {
        let starts_prelude = first.split_whitespace().next().is_some_and(|t| {
            t == "at" || RadialShape::parse(t).is_some() || RadialSize::parse(t).is_some()
        });
        if starts_prelude {
            stops = rest;
            let mut tokens = first.split_whitespace();
            while let Some(token) = tokens.next() {
                if token == "at" {
                    let position: Vec<&str> = tokens.by_ref().collect();
                    center = parse_position(&position)?;
                } else if let Some(s) = RadialShape::parse(token).filter(|_| shape.is_none()) {
                    shape = Some(s);
                } else if let Some(s) = RadialSize::parse(token).filter(|_| size.is_none()) {
                    size = Some(s);
                } else {
                    return Err(format!("unexpected {token:?} in {first:?}"));
                }
            }
        }
    }
    Ok(Gradient::Radial(RadialGradient {
        shape: shape.unwrap_or_default(),
        size: size.unwrap_or_default(),
        center_x: center.0,
        center_y: center.1,
        stops: parse_stops(stops)?,
    }))
}

/// `<x> [<y>]` where each is a keyword or a length-percentage; one value leaves the other
/// axis centered, and `top`/`bottom` first swaps the order as in CSS.
fn parse_position(tokens: &[&str]) -> Result<(LengthPercentage, LengthPercentage), String> {
    use LengthPercentage::Percent;
    let keyword = |t: &str| match t {
        "left" | "top" => Some(Percent(0.0)),
        "center" => Some(Percent(0.5)),
        "right" | "bottom" => Some(Percent(1.0)),
        _ => None,
    };
    let value = |t: &str| {
        keyword(t)
            .or_else(|| parse_length_percentage(t))
            .ok_or_else(|| format!("invalid position {t:?}"))
    };
    let is_vertical = |t: &str| matches!(t, "top" | "bottom");
    let is_horizontal = |t: &str| matches!(t, "left" | "right");
    match tokens {
        [one] if is_vertical(one) => Ok((Percent(0.5), value(one)?)),
        [one] => Ok((value(one)?, Percent(0.5))),
        [a, b] => {
            let (x, y) = if is_vertical(a) || is_horizontal(b) {
                (b, a)
            } else {
                (a, b)
            };
            if is_vertical(x) || is_horizontal(y) {
                return Err(format!("invalid position \"{a} {b}\""));
            }
            Ok((value(x)?, value(y)?))
        }
        _ => Err(format!(
            "\"at\" needs one or two position values, got {}",
            tokens.len()
        )),
    }
}

/// `<hex color> [<length-percentage>]`, at least two of them.
fn parse_stops(parts: &[&str]) -> Result<Vec<ColorStop>, String> {
    let stops = parts
        .iter()
        .map(|part| {
            let tokens: Vec<&str> = part.split_whitespace().collect();
            match tokens.as_slice() {
                [color] | [color, _] if color.starts_with('#') => Ok(ColorStop {
                    color: Color::parse(color).map_err(|e| e.to_string())?,
                    position: match tokens.get(1) {
                        Some(t) => Some(
                            parse_length_percentage(t)
                                .ok_or_else(|| format!("invalid stop position {t:?}"))?,
                        ),
                        None => None,
                    },
                }),
                _ => Err(format!(
                    "invalid color stop {part:?}: expected a hex color and an optional position"
                )),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    if stops.len() < 2 {
        return Err(format!("needs at least 2 color stops, got {}", stops.len()));
    }
    Ok(stops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::{HorizontalSide, VerticalSide};

    fn shadow(x: f32, y: f32, blur: f32, spread: f32) -> BoxShadow {
        BoxShadow {
            offset_x: x,
            offset_y: y,
            blur,
            spread,
            ..BoxShadow::default()
        }
    }

    #[test]
    fn css_shadow_list() {
        let shadows = parse_shadow_list("0 1px 2px #0002, 0 8px 24px -4px #0003").unwrap();
        assert_eq!(
            shadows,
            vec![
                BoxShadow {
                    color: Some(Color::rgba(0, 0, 0, 0x22)),
                    ..shadow(0.0, 1.0, 2.0, 0.0)
                },
                BoxShadow {
                    color: Some(Color::rgba(0, 0, 0, 0x33)),
                    ..shadow(0.0, 8.0, 24.0, -4.0)
                },
            ]
        );
    }

    #[test]
    fn inset_keyword_and_color_on_either_side() {
        let expected = BoxShadow {
            color: Some(Color::rgb(0xe3, 0xe6, 0xeb)),
            inset: true,
            ..shadow(0.0, 0.0, 0.0, 1.0)
        };
        assert_eq!(
            parse_shadow_list("inset 0 0 0 1px #e3e6eb").unwrap(),
            vec![expected]
        );
        assert_eq!(
            parse_shadow_list("#e3e6eb 0 0 0 1px inset").unwrap(),
            vec![expected]
        );
        assert_eq!(
            parse_shadow_list("2px 3px").unwrap(),
            vec![shadow(2.0, 3.0, 0.0, 0.0)]
        );
    }

    #[test]
    fn no_shadow() {
        assert_eq!(parse_shadow_list(" none ").unwrap(), vec![]);
    }

    #[test]
    fn unsupported_shadow_syntax() {
        for bad in [
            "0 2em 4px #000",
            "2px #000",
            "0 2px 4px rgba(0,0,0,.2)",
            "0 2px #000 4px",
            "inset inset 0 0",
            "0 0 #000 #fff",
            "0 1 2 3 4",
            "0 0 -1px",
            "",
            "0 0,",
            "0 0 px",
        ] {
            assert!(parse_shadow_list(bad).is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn angles() {
        assert_eq!(parse_angle("90deg"), Some(90.0));
        assert_eq!(parse_angle("0.25turn"), Some(90.0));
        assert_eq!(parse_angle("100grad"), Some(90.0));
        assert!((parse_angle("3.14159265rad").unwrap() - 180.0).abs() < 1e-3);
        assert_eq!(parse_angle("0"), Some(0.0));
        assert_eq!(parse_angle("90"), None);
        assert_eq!(parse_angle("deg"), None);
    }

    #[test]
    fn linear_string() {
        let g = parse_gradient("linear-gradient(135deg, #4c6ef5, #15aabf 80%)").unwrap();
        assert_eq!(
            g,
            Gradient::Linear(LinearGradient {
                direction: LinearDirection::Angle(135.0),
                stops: vec![
                    ColorStop {
                        color: Color::rgb(0x4c, 0x6e, 0xf5),
                        position: None
                    },
                    ColorStop {
                        color: Color::rgb(0x15, 0xaa, 0xbf),
                        position: Some(LengthPercentage::Percent(0.8))
                    },
                ],
            })
        );
        let Gradient::Linear(to) =
            parse_gradient("linear-gradient(to top right, #000, #fff)").unwrap()
        else {
            panic!("expected a linear gradient");
        };
        assert_eq!(
            to.direction,
            LinearDirection::To {
                x: Some(HorizontalSide::Right),
                y: Some(VerticalSide::Top)
            }
        );
        let Gradient::Linear(default) = parse_gradient("linear-gradient(#000, #fff 20px)").unwrap()
        else {
            panic!("expected a linear gradient");
        };
        assert_eq!(default.direction, LinearDirection::DEFAULT);
        assert_eq!(
            default.stops[1].position,
            Some(LengthPercentage::Points(20.0))
        );
    }

    #[test]
    fn radial_string() {
        let Gradient::Radial(r) =
            parse_gradient("radial-gradient(circle closest-side at 25% 75%, #fff, #000)").unwrap()
        else {
            panic!("expected a radial gradient");
        };
        assert_eq!(r.shape, RadialShape::Circle);
        assert_eq!(r.size, RadialSize::ClosestSide);
        assert_eq!(r.center_x, LengthPercentage::Percent(0.25));
        assert_eq!(r.center_y, LengthPercentage::Percent(0.75));

        let Gradient::Radial(r) =
            parse_gradient("radial-gradient(circle at top left, #fff, #0000)").unwrap()
        else {
            panic!("expected a radial gradient");
        };
        assert_eq!(r.size, RadialSize::FarthestCorner);
        assert_eq!(
            (r.center_x, r.center_y),
            (
                LengthPercentage::Percent(0.0),
                LengthPercentage::Percent(0.0)
            )
        );

        let Gradient::Radial(r) = parse_gradient("radial-gradient(#fff, #000)").unwrap() else {
            panic!("expected a radial gradient");
        };
        assert_eq!(r.shape, RadialShape::Ellipse);
        assert_eq!(r.center_x, LengthPercentage::CENTER);

        let Gradient::Radial(r) = parse_gradient("radial-gradient(at bottom, #fff, #000)").unwrap()
        else {
            panic!("expected a radial gradient");
        };
        assert_eq!(
            (r.center_x, r.center_y),
            (
                LengthPercentage::Percent(0.5),
                LengthPercentage::Percent(1.0)
            )
        );
    }

    #[test]
    fn unsupported_gradient_syntax() {
        for bad in [
            "repeating-linear-gradient(#000, #fff)",
            "conic-gradient(#000, #fff)",
            "linear-gradient(#000, 30%, #fff)",
            "linear-gradient(#000)",
            "linear-gradient(red, blue)",
            "linear-gradient(#000 10% 20%, #fff)",
            "linear-gradient(90, #000, #fff)",
            "linear-gradient(to top bottom, #000, #fff)",
            "linear-gradient(#000, #fff",
            "radial-gradient(circle 20px, #000, #fff)",
            "radial-gradient(circle circle, #000, #fff)",
            "radial-gradient(at left right, #000, #fff)",
            "radial-gradient(at 1 2 3, #000, #fff)",
            "radial-gradient(cover, #000, #fff)",
        ] {
            assert!(parse_gradient(bad).is_err(), "{bad:?} should fail");
        }
    }
}
