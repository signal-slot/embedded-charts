//! Error bars with ranges that overflow `f32` and with extents, set through the
//! public fields, that are not valid magnitudes.
#![cfg(feature = "error-bars")]

use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::BinaryColor, prelude::*, primitives::Rectangle,
};

/// Default margins are 10, so the plot area is pixels 10..=53 on both axes.
const SIZE: u32 = 64;

/// Values that the field documentation rules out; each must count as 0.
const INVALID: [f32; 4] = [f32::NAN, -3.0, -f32::MAX, f32::NEG_INFINITY];

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(SIZE, SIZE))
}

fn renderer() -> ErrorBarRenderer<BinaryColor> {
    ErrorBarRenderer::builder().color(BinaryColor::On).build()
}

fn square(min: f32, max: f32) -> DataBounds<f32, f32> {
    DataBounds {
        min_x: min,
        max_x: max,
        min_y: min,
        max_y: max,
    }
}

fn data(points: &[(f32, f32, ErrorValue)]) -> ErrorBarData<8> {
    let mut d = ErrorBarData::new();
    for &(x, y, e) in points {
        d.push(ErrorPoint::new(Point2D::new(x, y), e)).unwrap();
    }
    d
}

/// Draws with `bounds`, or with those of the data when `None`.
fn draw(d: &ErrorBarData<8>, bounds: Option<DataBounds<f32, f32>>) -> MockDisplay<BinaryColor> {
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    match bounds {
        Some(b) => renderer().draw_with_bounds(d, viewport(), &b, &mut display),
        None => renderer().draw(d, viewport(), &mut display),
    }
    .unwrap();
    display
}

fn on(display: &MockDisplay<BinaryColor>, x: i32, y: i32) -> bool {
    display.get_pixel(Point::new(x, y)) == Some(BinaryColor::On)
}

fn near(actual: i32, expected: f32) -> bool {
    (actual as f32 - expected).abs() <= 1.0
}

/// An error with all four extents 1, except `side`, which is `value`.
fn with_side(side: usize, value: f32) -> ErrorValue {
    let mut e = [1.0; 4];
    e[side] = value;
    ErrorValue {
        y_minus: e[0],
        y_plus: e[1],
        x: Some((e[2], e[3])),
    }
}

#[test]
fn range_wider_than_f32_max_maps_across_the_plot_area() {
    let b = square(-f32::MAX, f32::MAX);
    // (value, x pixel, y pixel)
    for (v, sx, sy) in [
        (-f32::MAX, 10.0, 53.0),
        (0.0, 31.5, 31.5),
        (f32::MAX, 53.0, 10.0),
    ] {
        let p = renderer().to_screen(v, v, viewport(), &b);
        assert!(near(p.x, sx) && near(p.y, sy), "{v:e} -> {p:?}");
    }
}

#[test]
fn range_wider_than_f32_max_draws_points_and_whiskers_in_place() {
    let none = ErrorValue::symmetric(0.0);
    let d = data(&[
        (-f32::MAX, -f32::MAX, none),
        (0.0, 0.0, ErrorValue::symmetric(f32::MAX / 2.0)),
        (f32::MAX, f32::MAX, none),
    ]);
    let display = draw(&d, None);
    let b = d.bounds().unwrap();
    let middle = renderer().to_screen(0.0, 0.0, viewport(), &b);
    assert!(near(middle.x, 31.5) && near(middle.y, 31.5), "{middle:?}");
    assert!(on(&display, 10, 53));
    assert!(on(&display, 53, 10));
    // The whisker of the middle point spans half of the plot height.
    let rows: Vec<i32> = (0..SIZE as i32)
        .filter(|&y| on(&display, middle.x, y))
        .collect();
    let (top, bottom) = (rows[0], rows[rows.len() - 1]);
    assert!(near(top, 20.75) && near(bottom, 42.25), "{top}..{bottom}");
}

#[test]
fn invalid_extent_draws_like_zero_on_that_side() {
    let points = |e| data(&[(2.0, 2.0, ErrorValue::symmetric(0.0)), (6.0, 6.0, e)]);
    for side in 0..4 {
        for bad in INVALID {
            for bounds in [Some(square(0.0, 10.0)), None] {
                let got = draw(&points(with_side(side, bad)), bounds);
                let want = draw(&points(with_side(side, 0.0)), bounds);
                assert!(got == want, "side {side}, extent {bad}, {bounds:?}");
            }
        }
    }
}

#[test]
fn bounds_treat_an_invalid_extent_as_zero() {
    for side in 0..4 {
        for bad in INVALID {
            let got = data(&[(6.0, 6.0, with_side(side, bad))]).bounds();
            let want = data(&[(6.0, 6.0, with_side(side, 0.0))]).bounds();
            assert_eq!(got, want, "side {side}, extent {bad}");
        }
    }
}

#[test]
fn infinite_extent_is_left_out_of_bounds_and_drawn_to_the_viewport_edge() {
    for side in 0..4 {
        let d = data(&[(5.0, 5.0, with_side(side, f32::INFINITY))]);
        let without = data(&[(5.0, 5.0, with_side(side, 0.0))]);
        assert_eq!(d.bounds(), without.bounds(), "side {side}");

        let display = draw(&d, Some(square(0.0, 10.0)));
        let c = renderer().to_screen(5.0, 5.0, viewport(), &square(0.0, 10.0));
        let last = SIZE as i32 - 1;
        // The end of the whisker, and the direction its cap would run in.
        let (end, across) = match side {
            0 => (Point::new(c.x, last), Point::new(2, 0)),
            1 => (Point::new(c.x, 0), Point::new(2, 0)),
            2 => (Point::new(0, c.y), Point::new(0, 2)),
            _ => (Point::new(last, c.y), Point::new(0, 2)),
        };
        assert!(on(&display, end.x, end.y), "side {side}: whisker");
        for p in [end - across, end + across] {
            assert!(!on(&display, p.x, p.y), "side {side}: cap at {p:?}");
        }
    }
}
