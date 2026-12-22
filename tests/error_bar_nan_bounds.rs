//! `ErrorBarData::bounds` ignores what is not finite, so one missing sample
//! cannot poison the range and hide the rest of the chart.
#![cfg(feature = "error-bars")]

use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_charts::error::{ChartError, DataError};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::BinaryColor, prelude::*, primitives::Rectangle,
};

const NON_FINITE: [f32; 3] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

fn point(x: f32, y: f32) -> ErrorPoint {
    ErrorPoint::new(Point2D::new(x, y), ErrorValue::symmetric(0.5))
}

fn data(points: &[ErrorPoint]) -> ErrorBarData<8> {
    let mut d = ErrorBarData::new();
    for p in points {
        d.push(*p).unwrap();
    }
    d
}

fn finite_points() -> [ErrorPoint; 3] {
    [point(0.0, 1.0), point(1.0, 4.0), point(2.0, 2.0)]
}

fn bits(b: DataBounds<f32, f32>) -> [u32; 4] {
    [
        b.min_x.to_bits(),
        b.max_x.to_bits(),
        b.min_y.to_bits(),
        b.max_y.to_bits(),
    ]
}

fn bounds_of(points: &[ErrorPoint]) -> [u32; 4] {
    bits(data(points).bounds().unwrap())
}

fn expect(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> [u32; 4] {
    bits(DataBounds {
        min_x,
        max_x,
        min_y,
        max_y,
    })
}

fn draw(d: &ErrorBarData<8>) -> MockDisplay<BinaryColor> {
    let renderer = ErrorBarRenderer::<BinaryColor>::builder()
        .color(BinaryColor::On)
        .build();
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    renderer
        .draw(
            d,
            Rectangle::new(Point::zero(), Size::new(64, 64)),
            &mut display,
        )
        .unwrap();
    display
}

#[test]
fn non_finite_point_is_ignored_wherever_it_is() {
    let finite = finite_points();
    let want = expect(0.0, 2.0, 0.5, 4.5);
    assert_eq!(bounds_of(&finite), want);
    for bad in NON_FINITE {
        for (x, y) in [(bad, 3.0), (1.5, bad), (bad, bad)] {
            for position in 0..=finite.len() {
                let mut points = finite.to_vec();
                // Huge extents: none of a skipped point may reach the range.
                points.insert(
                    position,
                    ErrorPoint::new(
                        Point2D::new(x, y),
                        ErrorValue::symmetric(100.0).with_x(100.0),
                    ),
                );
                assert_eq!(bounds_of(&points), want, "({x}, {y}) at {position}");
            }
        }
    }
}

#[test]
fn leading_nan_point_draws_the_same_pixels() {
    let finite = finite_points();
    let mut with_nan = vec![point(f32::NAN, f32::NAN)];
    with_nan.extend_from_slice(&finite);
    draw(&data(&with_nan)).assert_eq(&draw(&data(&finite)));
}

#[test]
fn non_finite_extent_is_left_out() {
    let p = Point2D::new(3.0, 5.0);
    for bad in NON_FINITE {
        let good = ErrorValue {
            y_minus: 1.0,
            y_plus: 2.0,
            x: Some((0.25, 0.75)),
        };
        // The fields are public, so the constructors' sanitising can be bypassed.
        let cases = [
            (
                ErrorValue {
                    y_minus: bad,
                    ..good
                },
                expect(2.75, 3.75, 5.0, 7.0),
            ),
            (
                ErrorValue {
                    y_plus: bad,
                    ..good
                },
                expect(2.75, 3.75, 4.0, 5.0),
            ),
            (
                ErrorValue {
                    x: Some((bad, 0.75)),
                    ..good
                },
                expect(3.0, 3.75, 4.0, 7.0),
            ),
            (
                ErrorValue {
                    x: Some((0.25, bad)),
                    ..good
                },
                expect(2.75, 3.0, 4.0, 7.0),
            ),
        ];
        for (error, want) in cases {
            assert_eq!(bounds_of(&[ErrorPoint::new(p, error)]), want, "{error:?}");
        }
    }
    let infinite = ErrorValue::symmetric(f32::INFINITY).with_x(f32::INFINITY);
    assert_eq!(
        bounds_of(&[ErrorPoint::new(p, infinite)]),
        expect(3.0, 3.0, 5.0, 5.0)
    );
}

#[test]
fn overflowing_sum_is_clamped_to_the_f32_range() {
    let m = f32::MAX;
    for (x, y) in [(m, m), (-m, -m), (m, -m), (-m, m)] {
        let p = ErrorPoint::new(Point2D::new(x, y), ErrorValue::symmetric(m).with_x(m));
        let b = data(&[p]).bounds().unwrap();
        for v in [b.min_x, b.max_x, b.min_y, b.max_y] {
            assert!(v.is_finite(), "({x}, {y}): {b:?}");
        }
        assert_eq!(
            (b.min_x, b.max_x),
            if x > 0.0 { (0.0, m) } else { (-m, 0.0) }
        );
        assert_eq!(
            (b.min_y, b.max_y),
            if y > 0.0 { (0.0, m) } else { (-m, 0.0) }
        );
        draw(&data(&[p, point(0.0, 0.0)]));
    }
}

#[test]
fn no_finite_point_is_insufficient_data() {
    let d = data(&[point(f32::NAN, 1.0), point(1.0, f32::INFINITY)]);
    assert_eq!(
        d.bounds().map(bits),
        Err(ChartError::DataError(DataError::InsufficientData))
    );
    assert_eq!(
        ErrorBarData::<8>::new().bounds().map(bits),
        Err(ChartError::InsufficientData)
    );
    // Drawing such data stays a successful no-op.
    draw(&d).assert_eq(&MockDisplay::new());
}
