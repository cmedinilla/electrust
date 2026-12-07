//! Corner-radius geometry for painting: CSS radius fitting and the radii of the shapes
//! derived from a box (padding box, border stroke, shadows).

use core_protocol::CornerRadii;
use vello::kurbo::{Rect, RoundedRectRadii};

/// The radii of `radii` as CSS draws them on `rect`: negative radii count as 0, and when
/// two adjacent corners overflow their shared side, every radius is scaled down by the
/// same factor until all of them fit.
pub(crate) fn fit_radii(rect: Rect, radii: CornerRadii) -> RoundedRectRadii {
    let r = |v: f32| (v as f64).max(0.0);
    let (tl, tr, br, bl) = (
        r(radii.top_left),
        r(radii.top_right),
        r(radii.bottom_right),
        r(radii.bottom_left),
    );
    let (w, h) = (rect.width(), rect.height());
    let mut f: f64 = 1.0;
    for (side, sum) in [(w, tl + tr), (h, tr + br), (w, br + bl), (h, bl + tl)] {
        if sum > side {
            f = f.min(side / sum);
        }
    }
    RoundedRectRadii::new(tl * f, tr * f, br * f, bl * f)
}

fn map(radii: RoundedRectRadii, f: impl Fn(f64) -> f64) -> RoundedRectRadii {
    RoundedRectRadii::new(
        f(radii.top_left),
        f(radii.top_right),
        f(radii.bottom_right),
        f(radii.bottom_left),
    )
}

/// Radii of a shape `by` px inside one with `radii` (padding box, border stroke, inset
/// shadow), never negative.
pub(crate) fn shrink(radii: RoundedRectRadii, by: f64) -> RoundedRectRadii {
    map(radii, |r| (r - by).max(0.0))
}

/// Radii of an outer shadow grown by `spread`: square corners stay square, as in CSS.
pub(crate) fn spread_radii(radii: RoundedRectRadii, spread: f64) -> RoundedRectRadii {
    map(radii, |r| if r > 0.0 { (r + spread).max(0.0) } else { 0.0 })
}

/// The single radius used for a blurred shadow: Vello's blurred rounded rect has one
/// radius for all corners, so different corners use their mean.
pub(crate) fn single_radius(radii: RoundedRectRadii) -> f64 {
    (radii.top_left + radii.top_right + radii.bottom_right + radii.bottom_left) / 4.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn radii(tl: f32, tr: f32, br: f32, bl: f32) -> CornerRadii {
        CornerRadii {
            top_left: tl,
            top_right: tr,
            bottom_right: br,
            bottom_left: bl,
        }
    }

    #[test]
    fn pill_shape() {
        let fitted = fit_radii(Rect::new(0.0, 0.0, 100.0, 40.0), CornerRadii::all(30.0));
        assert_eq!(fitted, RoundedRectRadii::from_single_radius(20.0));
    }

    #[test]
    fn unequal_radii_keep_their_proportion() {
        let fitted = fit_radii(
            Rect::new(0.0, 0.0, 100.0, 100.0),
            radii(150.0, 50.0, 0.0, 0.0),
        );
        assert_eq!(fitted, RoundedRectRadii::new(75.0, 25.0, 0.0, 0.0));
    }

    #[test]
    fn radii_that_fit_are_unchanged_and_negatives_are_zero() {
        let fitted = fit_radii(
            Rect::new(0.0, 0.0, 100.0, 40.0),
            radii(12.0, 12.0, -3.0, 0.0),
        );
        assert_eq!(fitted, RoundedRectRadii::new(12.0, 12.0, 0.0, 0.0));
    }

    #[test]
    fn derived_radii() {
        let r = RoundedRectRadii::new(8.0, 0.0, 2.0, 4.0);
        assert_eq!(shrink(r, 3.0), RoundedRectRadii::new(5.0, 0.0, 0.0, 1.0));
        assert_eq!(
            spread_radii(r, 4.0),
            RoundedRectRadii::new(12.0, 0.0, 6.0, 8.0)
        );
        assert_eq!(
            spread_radii(r, -5.0),
            RoundedRectRadii::new(3.0, 0.0, 0.0, 0.0)
        );
        assert_eq!(single_radius(r), 3.5);
    }
}
