//! Turns protocol gradients into Vello brushes laid out in a node's border box.

use core_protocol::{
    Color, ColorStop, Gradient, HorizontalSide, LinearDirection, LinearGradient, RadialGradient,
    RadialShape, RadialSize, VerticalSide,
};
use vello::kurbo::{Affine, Point, Rect, Vec2};
use vello::peniko::{self, Brush, Extend};

/// Smallest span, as a fraction of the gradient line, given to stops that all sit at one
/// position (a hard edge), so the ramp never has zero length.
const MIN_SPAN: f32 = 1e-4;

/// A brush and the brush transform to draw it with.
pub(crate) struct GradientBrush {
    pub brush: Brush,
    pub transform: Option<Affine>,
}

impl GradientBrush {
    fn solid(c: Color) -> Self {
        GradientBrush {
            brush: Brush::Solid(vcolor(c)),
            transform: None,
        }
    }
}

fn vcolor(c: Color) -> peniko::Color {
    peniko::Color::from_rgba8(c.r, c.g, c.b, c.a)
}

/// The brush for `gradient` laid out in `rect` (logical px).
pub(crate) fn gradient_brush(gradient: &Gradient, rect: Rect) -> GradientBrush {
    match gradient {
        Gradient::Linear(g) => linear_brush(g, rect),
        Gradient::Radial(g) => radial_brush(g, rect),
    }
}

/// Unit vector of a linear gradient's direction (y points down).
pub(crate) fn linear_direction(direction: LinearDirection, width: f64, height: f64) -> Vec2 {
    match direction {
        LinearDirection::Angle(deg) => {
            let rad = (deg as f64).to_radians();
            Vec2::new(rad.sin(), -rad.cos())
        }
        LinearDirection::To { x, y } => {
            let sx = match x {
                Some(HorizontalSide::Left) => -1.0,
                Some(HorizontalSide::Right) => 1.0,
                None => 0.0,
            };
            let sy = match y {
                Some(VerticalSide::Top) => -1.0,
                Some(VerticalSide::Bottom) => 1.0,
                None => 0.0,
            };
            // A corner: perpendicular to the diagonal joining the two other corners, so
            // the 50% line runs through them ("magic corners"). A side: just that axis.
            let v = if sx != 0.0 && sy != 0.0 {
                Vec2::new(sx * height, sy * width)
            } else {
                Vec2::new(sx, sy)
            };
            let len = v.hypot();
            if len > 0.0 {
                v / len
            } else {
                Vec2::new(0.0, 1.0)
            }
        }
    }
}

fn linear_brush(g: &LinearGradient, rect: Rect) -> GradientBrush {
    let (w, h) = (rect.width(), rect.height());
    let d = linear_direction(g.direction, w, h);
    // The length that puts 0% and 100% on the corners farthest along the line.
    let length = (w * d.x).abs() + (h * d.y).abs();
    let mut stops = resolve_stops(&g.stops, length as f32);
    let (first, last) = span(&mut stops);
    let start_at = rect.center() - d * (length / 2.0);
    let start = start_at + d * (length * first as f64);
    let end = start_at + d * (length * last as f64);
    let gradient = peniko::Gradient::new_linear(start, end)
        .with_extend(Extend::Pad)
        .with_stops(normalized(&stops, first, last).as_slice());
    GradientBrush {
        brush: Brush::Gradient(gradient),
        transform: None,
    }
}

/// Horizontal and vertical radii of a radial gradient centered at `c` in `rect`.
pub(crate) fn radial_radii(g: &RadialGradient, rect: Rect, c: Point) -> (f64, f64) {
    let (left, right) = ((c.x - rect.x0).abs(), (rect.x1 - c.x).abs());
    let (top, bottom) = ((c.y - rect.y0).abs(), (rect.y1 - c.y).abs());
    let closest = (left.min(right), top.min(bottom));
    let farthest = (left.max(right), top.max(bottom));
    let corner = |pick_far: bool| {
        // Offsets from the center to the closest or farthest corner.
        let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
        let dist = |(x, y): (f64, f64)| x.hypot(y);
        let mut best = corners[0];
        for c in corners {
            let better = if pick_far {
                dist(c) > dist(best)
            } else {
                dist(c) < dist(best)
            };
            if better {
                best = c;
            }
        }
        best
    };
    match (g.shape, g.size) {
        (RadialShape::Circle, RadialSize::ClosestSide) => {
            let r = closest.0.min(closest.1);
            (r, r)
        }
        (RadialShape::Circle, RadialSize::FarthestSide) => {
            let r = farthest.0.max(farthest.1);
            (r, r)
        }
        (RadialShape::Circle, RadialSize::ClosestCorner) => {
            let r = corner(false);
            (r.0.hypot(r.1), r.0.hypot(r.1))
        }
        (RadialShape::Circle, RadialSize::FarthestCorner) => {
            let r = corner(true);
            (r.0.hypot(r.1), r.0.hypot(r.1))
        }
        (RadialShape::Ellipse, RadialSize::ClosestSide) => closest,
        (RadialShape::Ellipse, RadialSize::FarthestSide) => farthest,
        (RadialShape::Ellipse, size) => {
            // Through the corner, with the aspect ratio of the matching `*-side` size.
            let far = size == RadialSize::FarthestCorner;
            let (sx, sy) = if far { farthest } else { closest };
            let (a, b) = corner(far);
            if sx <= 0.0 || sy <= 0.0 {
                return (0.0, 0.0);
            }
            let k = sx / sy;
            let ry = ((a / k).powi(2) + b.powi(2)).sqrt();
            (k * ry, ry)
        }
    }
}

fn radial_brush(g: &RadialGradient, rect: Rect) -> GradientBrush {
    let center = Point::new(
        rect.x0 + g.center_x.resolve(rect.width() as f32) as f64,
        rect.y0 + g.center_y.resolve(rect.height() as f32) as f64,
    );
    let (rx, ry) = radial_radii(g, rect, center);
    let last_color = g
        .stops
        .last()
        .map(|s| s.color)
        .unwrap_or(Color::TRANSPARENT);
    if !(rx > 0.0 && ry > 0.0) {
        // A degenerate shape: everything is past the last stop.
        return GradientBrush::solid(last_color);
    }
    let mut stops = resolve_stops(&g.stops, rx as f32);
    cut_below_zero(&mut stops);
    let (_, last) = span(&mut stops);
    // Peniko's radial gradient starts at radius 0, so only the end can be stretched.
    let radius = rx * last as f64;
    let gradient = peniko::Gradient::new_radial(Point::ZERO, radius as f32)
        .with_extend(Extend::Pad)
        .with_stops(normalized(&stops, 0.0, last).as_slice());
    GradientBrush {
        brush: Brush::Gradient(gradient),
        // Peniko's radial gradient is a circle: scale it into the ellipse.
        transform: Some(
            Affine::translate(center.to_vec2()) * Affine::scale_non_uniform(1.0, ry / rx),
        ),
    }
}

/// Positions of each stop as fractions of `length`, filled in and made monotonic as CSS
/// does: a missing first stop is 0, a missing last one 1, missing middle ones are spread
/// evenly between their neighbors, and a position below an earlier one is raised to it.
pub(crate) fn resolve_stops(stops: &[ColorStop], length: f32) -> Vec<(f32, Color)> {
    let n = stops.len();
    let mut positions: Vec<Option<f32>> = stops
        .iter()
        .map(|s| {
            s.position.map(|p| {
                if length > 0.0 {
                    p.resolve(length) / length
                } else {
                    0.0
                }
            })
        })
        .collect();
    if let Some(first) = positions.first_mut() {
        first.get_or_insert(0.0);
    }
    if let Some(last) = positions.last_mut() {
        last.get_or_insert(1.0);
    }
    let mut max_so_far = f32::NEG_INFINITY;
    for p in positions.iter_mut().flatten() {
        *p = p.max(max_so_far);
        max_so_far = *p;
    }
    let mut i = 0;
    while i < n {
        if positions[i].is_some() {
            i += 1;
            continue;
        }
        // positions[0] is always set, so i >= 1 and a later set position exists.
        let prev = positions[i - 1].unwrap_or(0.0);
        let mut j = i;
        while positions[j].is_none() {
            j += 1;
        }
        let next = positions[j].unwrap_or(prev);
        let gaps = (j - i + 1) as f32;
        for (k, p) in positions[i..j].iter_mut().enumerate() {
            *p = Some(prev + (next - prev) * (k + 1) as f32 / gaps);
        }
        i = j;
    }
    positions
        .into_iter()
        .zip(stops)
        .map(|(p, s)| (p.unwrap_or(0.0), s.color))
        .collect()
}

/// First and last position. When they meet (a hard edge), the last stop is moved
/// [`MIN_SPAN`] further so the ramp keeps a length.
fn span(stops: &mut [(f32, Color)]) -> (f32, f32) {
    let first = stops.first().map_or(0.0, |s| s.0);
    let Some(last) = stops.last_mut() else {
        return (0.0, 1.0);
    };
    last.0 = last.0.max(first + MIN_SPAN);
    (first, last.0)
}

/// Maps positions from `first..last` onto `0..1`.
fn normalized(stops: &[(f32, Color)], first: f32, last: f32) -> Vec<peniko::ColorStop> {
    let range = (last - first).max(MIN_SPAN);
    stops
        .iter()
        .map(|(p, c)| peniko::ColorStop::from((((p - first) / range).clamp(0.0, 1.0), vcolor(*c))))
        .collect()
}

/// Drops stops before 0, replacing them with the color interpolated at 0.
fn cut_below_zero(stops: &mut Vec<(f32, Color)>) {
    let Some(first_inside) = stops.iter().position(|s| s.0 >= 0.0) else {
        // Every stop is before 0: the last color fills everything.
        if let Some(&(_, c)) = stops.last() {
            *stops = vec![(0.0, c), (MIN_SPAN, c)];
        }
        return;
    };
    if first_inside == 0 {
        return;
    }
    let (p0, c0) = stops[first_inside - 1];
    let (p1, c1) = stops[first_inside];
    let t = if p1 > p0 { -p0 / (p1 - p0) } else { 1.0 };
    let at_zero = (0.0, lerp_premultiplied(c0, c1, t));
    stops.splice(0..first_inside, [at_zero]);
}

/// Interpolates in premultiplied sRGB, like the gradient ramp itself.
fn lerp_premultiplied(a: Color, b: Color, t: f32) -> Color {
    let (aa, ba) = (a.a as f32 / 255.0, b.a as f32 / 255.0);
    let alpha = aa + (ba - aa) * t;
    let channel = |x: u8, y: u8| {
        let pre = x as f32 * aa + (y as f32 * ba - x as f32 * aa) * t;
        if alpha > 0.0 {
            (pre / alpha).round().clamp(0.0, 255.0) as u8
        } else {
            0
        }
    };
    Color::rgba(
        channel(a.r, b.r),
        channel(a.g, b.g),
        channel(a.b, b.b),
        (alpha * 255.0).round() as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_protocol::LengthPercentage;
    use vello::peniko::GradientKind;

    fn g(json: &str) -> Gradient {
        serde_json::from_str(json).expect("valid gradient")
    }

    fn linear_points(brush: &GradientBrush) -> (Point, Point, Vec<f32>) {
        let Brush::Gradient(gradient) = &brush.brush else {
            panic!("expected a gradient brush");
        };
        let GradientKind::Linear(pos) = gradient.kind else {
            panic!("expected a linear gradient");
        };
        let offsets = gradient.stops.iter().map(|s| s.offset).collect();
        (pos.start, pos.end, offsets)
    }

    fn close(a: Point, b: Point) -> bool {
        (a - b).hypot() < 1e-6
    }

    #[test]
    fn horizontal_gradient_spans_the_box() {
        let rect = Rect::new(10.0, 20.0, 210.0, 120.0);
        let brush = gradient_brush(&g(r##""linear-gradient(to right, #000, #fff)""##), rect);
        let (start, end, offsets) = linear_points(&brush);
        assert!(close(start, Point::new(10.0, 70.0)), "{start:?}");
        assert!(close(end, Point::new(210.0, 70.0)), "{end:?}");
        assert_eq!(offsets, vec![0.0, 1.0]);
    }

    #[test]
    fn default_direction_is_top_to_bottom() {
        let rect = Rect::new(0.0, 0.0, 200.0, 100.0);
        let brush = gradient_brush(&g(r##""linear-gradient(#000, #fff)""##), rect);
        let (start, end, _) = linear_points(&brush);
        assert!(close(start, Point::new(100.0, 0.0)), "{start:?}");
        assert!(close(end, Point::new(100.0, 100.0)), "{end:?}");
    }

    #[test]
    fn corner_gradient_on_a_wide_box() {
        let rect = Rect::new(0.0, 0.0, 200.0, 100.0);
        let brush = gradient_brush(&g(r##""linear-gradient(to top right, #000, #fff)""##), rect);
        let (start, end, _) = linear_points(&brush);
        // Fraction along the line of a point.
        let t = |p: Point| (p - start).dot(end - start) / (end - start).hypot2();
        assert!(t(Point::new(0.0, 100.0)).abs() < 1e-9, "bottom-left is 0%");
        assert!(
            (t(Point::new(200.0, 0.0)) - 1.0).abs() < 1e-9,
            "top-right is 100%"
        );
        assert!(
            (t(Point::new(0.0, 0.0)) - 0.5).abs() < 1e-9,
            "top-left is 50%"
        );
        assert!(
            (t(Point::new(200.0, 100.0)) - 0.5).abs() < 1e-9,
            "bottom-right is 50%"
        );
    }

    #[test]
    fn angled_line_reaches_the_far_corners() {
        let rect = Rect::new(0.0, 0.0, 200.0, 100.0);
        let brush = gradient_brush(&g(r##""linear-gradient(45deg, #000, #fff)""##), rect);
        let (start, end, _) = linear_points(&brush);
        let t = |p: Point| (p - start).dot(end - start) / (end - start).hypot2();
        assert!(t(Point::new(0.0, 100.0)).abs() < 1e-9);
        assert!((t(Point::new(200.0, 0.0)) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn closest_side_circle() {
        let rect = Rect::new(0.0, 0.0, 100.0, 60.0);
        let Gradient::Radial(radial) = g(r##""radial-gradient(circle closest-side, #000, #fff)""##)
        else {
            panic!("expected a radial gradient");
        };
        assert_eq!(radial_radii(&radial, rect, rect.center()), (30.0, 30.0));
        let brush = gradient_brush(&Gradient::Radial(radial), rect);
        let Brush::Gradient(gradient) = &brush.brush else {
            panic!("expected a gradient brush");
        };
        let GradientKind::Radial(pos) = gradient.kind else {
            panic!("expected a radial gradient");
        };
        assert_eq!(pos.end_radius, 30.0);
        assert_eq!(
            brush.transform,
            Some(Affine::translate((50.0, 30.0)) * Affine::scale_non_uniform(1.0, 1.0))
        );
    }

    #[test]
    fn ellipse_sizes() {
        let rect = Rect::new(0.0, 0.0, 100.0, 60.0);
        let radial = |size: &str| {
            let Gradient::Radial(r) = g(&format!(
                r##"{{"type":"radial","size":"{size}","stops":["#000","#fff"]}}"##
            )) else {
                panic!("expected a radial gradient");
            };
            radial_radii(&r, rect, rect.center())
        };
        assert_eq!(radial("closest-side"), (50.0, 30.0));
        let (rx, ry) = radial("farthest-corner");
        // Same aspect ratio as the sides, passing through the corner (50, 30).
        assert!((rx / ry - 50.0 / 30.0).abs() < 1e-9);
        assert!(((50.0 / rx).powi(2) + (30.0 / ry).powi(2) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn degenerate_radial_is_the_last_color() {
        let rect = Rect::new(0.0, 0.0, 100.0, 60.0);
        let brush = gradient_brush(
            &g(r##""radial-gradient(circle closest-side at left, #000, #f00)""##),
            rect,
        );
        assert!(matches!(brush.brush, Brush::Solid(_)));
    }

    fn stop(color: Color, position: Option<f32>) -> ColorStop {
        ColorStop {
            color,
            position: position.map(LengthPercentage::Percent),
        }
    }

    #[test]
    fn evenly_spaced_stops() {
        let red = Color::rgb(255, 0, 0);
        let resolved = resolve_stops(
            &[
                stop(red, None),
                stop(Color::WHITE, None),
                stop(Color::BLACK, None),
            ],
            100.0,
        );
        let positions: Vec<f32> = resolved.iter().map(|s| s.0).collect();
        assert_eq!(positions, vec![0.0, 0.5, 1.0]);

        let gaps = resolve_stops(
            &[
                stop(red, Some(0.2)),
                stop(red, None),
                stop(red, None),
                stop(red, Some(0.8)),
            ],
            100.0,
        );
        let positions: Vec<f32> = gaps.iter().map(|s| s.0).collect();
        assert!((positions[1] - 0.4).abs() < 1e-6 && (positions[2] - 0.6).abs() < 1e-6);
    }

    #[test]
    fn hard_edge() {
        let resolved = resolve_stops(
            &[
                stop(Color::rgb(255, 0, 0), Some(0.6)),
                stop(Color::rgb(0, 0, 255), Some(0.4)),
            ],
            100.0,
        );
        assert_eq!(resolved[0].0, 0.6);
        assert_eq!(resolved[1].0, 0.6);
        let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
        let brush = gradient_brush(
            &g(r##""linear-gradient(to right, #f00 60%, #00f 40%)""##),
            rect,
        );
        let (start, end, offsets) = linear_points(&brush);
        // The edge gets a ramp of `MIN_SPAN` (0.01px on a 100px line).
        assert!(
            (start.x - 60.0).abs() < 0.02 && (end.x - 60.0).abs() < 0.02,
            "{start:?} {end:?}"
        );
        assert_eq!(offsets, vec![0.0, 1.0]);
    }

    #[test]
    fn px_positions_resolve_against_the_line() {
        let resolved = resolve_stops(
            &[
                ColorStop {
                    color: Color::BLACK,
                    position: Some(LengthPercentage::Points(50.0)),
                },
                stop(Color::WHITE, None),
            ],
            200.0,
        );
        assert_eq!(resolved[0].0, 0.25);
    }

    #[test]
    fn positions_past_the_ends_stretch_the_line() {
        let rect = Rect::new(0.0, 0.0, 100.0, 10.0);
        let brush = gradient_brush(
            &g(r##""linear-gradient(to right, #000 -50%, #fff 150%)""##),
            rect,
        );
        let (start, end, offsets) = linear_points(&brush);
        assert!((start.x + 50.0).abs() < 1e-3 && (end.x - 150.0).abs() < 1e-3);
        assert_eq!(offsets, vec![0.0, 1.0]);
    }

    #[test]
    fn fade_to_transparent_keeps_the_hue() {
        let mid = lerp_premultiplied(Color::rgb(255, 0, 0), Color::TRANSPARENT, 0.5);
        assert_eq!(mid, Color::rgba(255, 0, 0, 128));
        let brush = gradient_brush(
            &g(r##""linear-gradient(#ff0000, #0000)""##),
            Rect::new(0.0, 0.0, 10.0, 10.0),
        );
        let Brush::Gradient(gradient) = &brush.brush else {
            panic!("expected a gradient brush");
        };
        assert_eq!(
            gradient.interpolation_alpha_space,
            peniko::InterpolationAlphaSpace::Premultiplied
        );
    }

    #[test]
    fn radial_stops_before_zero_are_cut() {
        let mut stops = vec![(-1.0, Color::BLACK), (1.0, Color::WHITE)];
        cut_below_zero(&mut stops);
        assert_eq!(stops[0].0, 0.0);
        assert_eq!(stops[0].1, Color::rgb(128, 128, 128));
        assert_eq!(stops[1], (1.0, Color::WHITE));
    }
}
