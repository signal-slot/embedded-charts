//! The ends of an error bar are placed from the value and its extent, not from
//! their sum rounded to `f32`. Around 20 that rounding moves an end by up to
//! 0.000001, more than a pixel in a narrow plot. No maths backend is involved,
//! so this holds for all of them.

#![cfg(feature = "error-bars")]

use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

/// Every write is one `fill_solid`: per point the y whisker, its top and bottom
/// cap, the x whisker, its left and right cap.
#[derive(Default)]
struct Fills(Vec<Rectangle>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(201, 201)
    }
}

impl DrawTarget for Fills {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
        &mut self,
        _: I,
    ) -> Result<(), Self::Error> {
        panic!("whiskers and caps are rectangles");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: BinaryColor) -> Result<(), Self::Error> {
        self.0.push(*area);
        Ok(())
    }
}

const VIEWPORT: Rectangle = Rectangle::new(Point::zero(), Size::new(201, 201));
/// Fractions of the range, the ends first.
const PLACES: [f64; 5] = [0.0, 1.0, 0.3025, 0.7975, 0.5525];

/// The extent of every error bar, as the library receives it.
fn extent(range: f64) -> f32 {
    (0.1 * range) as f32
}

/// Points on a diagonal of `range` around `centre`.
fn data(centre: f64, range: f64) -> ErrorBarData<8> {
    let mut data = ErrorBarData::new();
    let error = extent(range);
    for u in PLACES {
        let v = (centre + range * (u - 0.5)) as f32;
        let error = ErrorValue::symmetric(error).with_x(error);
        data.push(ErrorPoint::new(Point2D::new(v, v), error))
            .unwrap();
    }
    data
}

fn renderer() -> ErrorBarRenderer<BinaryColor> {
    ErrorBarRenderer::builder()
        .color(BinaryColor::On)
        .cap_width(1)
        .margins(Margins::all(0))
        .build()
}

/// Rows of the top and bottom caps, columns of the left and right ones.
fn ends(fills: &Fills) -> Vec<[i32; 4]> {
    assert_eq!(fills.0.len() % 6, 0, "a cap is missing");
    let at = |r: &Rectangle| r.top_left;
    fills
        .0
        .chunks(6)
        .map(|w| [at(&w[1]).y, at(&w[2]).y, at(&w[4]).x, at(&w[5]).x])
        .collect()
}

/// The same places in `f64`, within the exact `lo..hi`.
fn exact_ends(data: &ErrorBarData<8>, lo: f64, hi: f64) -> Vec<[f64; 4]> {
    let place = |v: f64| (v - lo) / (hi - lo) * 200.0;
    data.iter()
        .map(|p| {
            let (v, e) = (f64::from(p.point.y), f64::from(p.error.y_plus));
            let (low, high) = (place(v - e), place(v + e));
            [200.0 - high, 200.0 - low, low, high]
        })
        .collect()
}

/// The exact extent of the values with their errors.
fn exact_bounds(data: &ErrorBarData<8>) -> (f64, f64) {
    data.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        let (v, e) = (f64::from(p.point.y), f64::from(p.error.y_plus));
        (lo.min(v - e), hi.max(v + e))
    })
}

fn check(name: &str, drawn: &[[i32; 4]], exact: &[[f64; 4]]) {
    assert_eq!(drawn.len(), exact.len(), "{name}: a cap is missing");
    for (drawn, exact) in drawn.iter().zip(exact) {
        for (&got, &want) in drawn.iter().zip(exact) {
            assert!(
                (f64::from(got) - want).abs() <= 1.01,
                "{name}: an end is at {got}, exact {want:.2}"
            );
        }
    }
}

const NARROW: [(f64, f64); 5] = [
    (20.0, 2.0e-4),
    (20.0, 1.0e-4),
    (20.0, 5.0e-5),
    (1000.0, 1.0e-2),
    (-20.0, 2.0e-4),
];

#[test]
fn ends_in_a_narrow_range_are_within_a_pixel() {
    for (centre, range) in NARROW {
        let data = data(centre, range);
        let (lo, hi) = exact_bounds(&data);
        let mut target = Fills::default();
        renderer().draw(&data, VIEWPORT, &mut target).unwrap();
        check(
            &format!("{range} around {centre}"),
            &ends(&target),
            &exact_ends(&data, lo, hi),
        );
    }
}

#[test]
fn ends_in_narrow_given_bounds_are_within_a_pixel() {
    for (centre, range) in NARROW {
        let data = data(centre, range);
        let (lo, hi) = ((centre - range) as f32, (centre + range) as f32);
        let bounds = DataBounds::new(lo, hi, lo, hi).unwrap();
        let mut target = Fills::default();
        renderer()
            .draw_with_bounds(&data, VIEWPORT, &bounds, &mut target)
            .unwrap();
        check(
            &format!("{range} around {centre}, given bounds"),
            &ends(&target),
            &exact_ends(&data, lo.into(), hi.into()),
        );
    }
}

/// The step of `f32` at 20.
const STEP: f64 = 1.0 / 524_288.0;

/// Points at 20 plus `v` steps with an error of `e` steps.
fn in_steps(points: &[(f64, f64)]) -> ErrorBarData<8> {
    let mut data = ErrorBarData::new();
    for (v, e) in points {
        let (v, e) = ((20.0 + v * STEP) as f32, (e * STEP) as f32);
        data.push(ErrorPoint::new(
            Point2D::new(v, v),
            ErrorValue::symmetric(e).with_x(e),
        ))
        .unwrap();
    }
    data
}

/// Points without an error make the bounds exact `f32` values. The other point
/// has an end 0.45 steps, about 3.5 pixels, inside the lower or upper bound. The
/// sum rounds to the bound, but the end does not lie on it.
#[test]
fn an_end_that_rounds_to_a_bound_is_not_moved_onto_it() {
    for (side, middle) in [("lower", (10.0, 9.55)), ("upper", (16.0, 9.55))] {
        let data = in_steps(&[(0.0, 0.0), middle, (26.0, 0.0)]);
        let own = data.bounds().unwrap();
        let mut target = Fills::default();
        renderer().draw(&data, VIEWPORT, &mut target).unwrap();
        let (lo, hi) = exact_bounds(&data);
        check(side, &ends(&target), &exact_ends(&data, lo, hi));

        // The bounds of the data, and bounds that share one side with them.
        let (lo, hi) = (own.min_y, own.max_y);
        let four = (4.0 * STEP) as f32;
        for (lo, hi) in [(lo, hi), (lo, hi + four), (lo - four, hi)] {
            let bounds = DataBounds::new(lo, hi, lo, hi).unwrap();
            let mut target = Fills::default();
            renderer()
                .draw_with_bounds(&data, VIEWPORT, &bounds, &mut target)
                .unwrap();
            check(
                &format!("{side}, given {lo:?}..{hi:?}"),
                &ends(&target),
                &exact_ends(&data, lo.into(), hi.into()),
            );
        }
    }
}

/// The bounds of the data count on each axis alone: rounded, they still put the
/// outermost ends on the edges, and the others within a pixel of the exact place.
#[test]
fn bounds_of_the_data_are_exact_on_each_axis() {
    // The exact bounds are 0.45 steps inside 20 and 20 plus 26 steps.
    let data = in_steps(&[(10.0, 9.55), (13.0, 2.0), (16.0, 9.55)]);
    let own = data.bounds().unwrap();
    let (lo, hi) = exact_bounds(&data);
    let own_ends = exact_ends(&data, lo, hi);
    let (wide_lo, wide_hi) = (own.min_y - 1.0e-4, own.max_y + 1.0e-4);
    let wide_ends = exact_ends(&data, wide_lo.into(), wide_hi.into());
    for (own_x, own_y) in [(true, true), (true, false), (false, true)] {
        let range = |own_axis| {
            if own_axis {
                (own.min_y, own.max_y)
            } else {
                (wide_lo, wide_hi)
            }
        };
        let ((x0, x1), (y0, y1)) = (range(own_x), range(own_y));
        let bounds = DataBounds::new(x0, x1, y0, y1).unwrap();
        let mut target = Fills::default();
        renderer()
            .draw_with_bounds(&data, VIEWPORT, &bounds, &mut target)
            .unwrap();
        let exact: Vec<[f64; 4]> = (0..data.len())
            .map(|i| {
                let x = if own_x { own_ends[i] } else { wide_ends[i] };
                let y = if own_y { own_ends[i] } else { wide_ends[i] };
                [y[0], y[1], x[2], x[3]]
            })
            .collect();
        let drawn = ends(&target);
        check(&format!("own x {own_x}, own y {own_y}"), &drawn, &exact);
        if own_x {
            assert_eq!((drawn[0][2], drawn[2][3]), (0, 200));
        }
        if own_y {
            assert_eq!((drawn[0][1], drawn[2][0]), (200, 0));
        }
    }
}

/// In an ordinary range the ends are where `to_screen` puts the `f32` sums, also
/// when a sum rounds to a given bound, like 9.9 + 0.1 to 10.
#[test]
fn ends_in_an_ordinary_range_do_not_move() {
    for (lo, hi) in [(5.0_f32, 10.0_f32), (0.0, 10.0), (9.0, 11.0), (-3.0, 17.0)] {
        let bounds = DataBounds::new(lo, hi, lo, hi).unwrap();
        for tenth in 1..50 {
            let e = 0.1_f32;
            let v = lo + (hi - lo) * tenth as f32 / 50.0;
            for v in [v, lo + e, hi - e] {
                let mut data = ErrorBarData::<1>::new();
                let error = ErrorValue::symmetric(e).with_x(e);
                data.push(ErrorPoint::new(Point2D::new(v, v), error))
                    .unwrap();
                let mut target = Fills::default();
                renderer()
                    .draw_with_bounds(&data, VIEWPORT, &bounds, &mut target)
                    .unwrap();
                let at = |v: f32| renderer().to_screen(v, v, VIEWPORT, &bounds);
                let (low, high) = (at(v - e), at(v + e));
                // An end beyond the bounds has no cap.
                if low.x >= 0 && high.x <= 200 {
                    assert_eq!(
                        ends(&target),
                        [[high.y, low.y, low.x, high.x]],
                        "{v} in {lo}..{hi}"
                    );
                }
            }
        }
    }
}

/// The outermost ends lie on the first and last pixel, with the bounds of the
/// data passed on as `f32` too.
#[test]
fn the_outermost_ends_touch_the_edges() {
    for (centre, range) in [(0.3, 0.7), (20.0, 3.3), (1.0e6, 7.0), (-0.1, 1.0e-3)] {
        let data = data(centre, range);
        let mut own = Fills::default();
        renderer().draw(&data, VIEWPORT, &mut own).unwrap();
        let mut given = Fills::default();
        renderer()
            .draw_with_bounds(&data, VIEWPORT, &data.bounds().unwrap(), &mut given)
            .unwrap();
        for fills in [own, given] {
            let ends = ends(&fills);
            assert_eq!(
                [ends[0][1], ends[0][2]],
                [200, 0],
                "{range} around {centre}"
            );
            assert_eq!(
                [ends[1][0], ends[1][3]],
                [0, 200],
                "{range} around {centre}"
            );
        }
    }
}

/// An error too small to change the value in `f32` leaves the bounds of the data
/// empty. Such an axis is drawn in the middle, not stretched over the plot.
#[test]
fn an_error_below_the_f32_steps_does_not_fill_the_plot() {
    let data = in_steps(&[(0.0, 0.001)]);
    let own = data.bounds().unwrap();
    assert_eq!((own.min_y, own.max_y), (20.0, 20.0));
    let mut target = Fills::default();
    renderer().draw(&data, VIEWPORT, &mut target).unwrap();
    assert_eq!(ends(&target), [[100; 4]]);
}

/// The exact ends that stand for the rounded bounds of the data are those of the
/// same axis, also where x and y hold different values.
#[test]
fn bounds_of_the_data_are_exact_where_x_and_y_differ() {
    let mut data = ErrorBarData::<8>::new();
    for (v, e) in [(10.0, 9.55), (16.0, 9.55)] {
        let e = (e * STEP) as f32;
        let (x, y) = ((20.0 + v * STEP) as f32, (24.0 + v * STEP) as f32);
        data.push(ErrorPoint::new(
            Point2D::new(x, y),
            ErrorValue::symmetric(e).with_x(e),
        ))
        .unwrap();
    }
    let mut target = Fills::default();
    renderer().draw(&data, VIEWPORT, &mut target).unwrap();
    let ends = ends(&target);
    // The lowest ends in y and x, then the highest.
    assert_eq!((ends[0][1], ends[0][2]), (200, 0));
    assert_eq!((ends[1][0], ends[1][3]), (0, 200));
}
