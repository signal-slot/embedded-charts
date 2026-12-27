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
    assert_eq!(fills.0.len(), 6 * PLACES.len(), "a cap is missing");
    let at = |r: &Rectangle| r.top_left;
    fills
        .0
        .chunks(6)
        .map(|w| [at(&w[1]).y, at(&w[2]).y, at(&w[4]).x, at(&w[5]).x])
        .collect()
}

/// The same places in `f64`, within the exact `lo..hi`.
fn exact_ends(data: &ErrorBarData<8>, e: f64, lo: f64, hi: f64) -> Vec<[f64; 4]> {
    let place = |v: f64| (v - lo) / (hi - lo) * 200.0;
    data.iter()
        .map(|p| {
            let v = f64::from(p.point.y);
            let (low, high) = (place(v - e), place(v + e));
            [200.0 - high, 200.0 - low, low, high]
        })
        .collect()
}

fn check(name: &str, drawn: &[[i32; 4]], exact: &[[f64; 4]]) {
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
        let e = f64::from(extent(range));
        // The exact extent of the values with their errors.
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for p in data.iter() {
            let v = f64::from(p.point.y);
            (lo, hi) = (lo.min(v - e), hi.max(v + e));
        }
        let mut target = Fills::default();
        renderer().draw(&data, VIEWPORT, &mut target).unwrap();
        check(
            &format!("{range} around {centre}"),
            &ends(&target),
            &exact_ends(&data, e, lo, hi),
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
            &exact_ends(&data, f64::from(extent(range)), lo.into(), hi.into()),
        );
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
