//! Failing example: an axis with a tick step below 1 loses its ticks, and a
//! logarithmic axis loses the tick 0.01 with `fixed-point`. See README.md in
//! `tests/no-std-run/findings/tick-steps/`.
//!
//! Not part of any build. From the repository root, copy it next to the
//! library's tests, run it and remove the copy:
//!
//! ```sh
//! cp tests/no-std-run/findings/tick-steps/tick_steps.rs tests/
//! cargo test --no-default-features --features fixed-point,line --test tick_steps
//! rm tests/tick_steps.rs
//! ```
//!
//! Without `tick-steps.patch` every test but `steps_of_one_and_above_stay`
//! fails with each maths backend, except that `logarithmic_ticks_below_one`
//! passes with `libm-math` and `cordic-math`. With the patch all pass.

#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use embedded_charts::{
    axes::{
        traits::AxisValue, AxisOrientation, AxisPosition, LinearAxis, LinearTickGenerator,
        LogTickGenerator, TickGenerator,
    },
    chart::{
        traits::{Chart, ChartBuilder, Margins},
        LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

fn linear(count: usize, min: f32, max: f32) -> Vec<f32> {
    LinearTickGenerator::new(count)
        .generate_ticks(min, max, 32)
        .iter()
        .map(|tick| tick.value)
        .collect()
}

fn logarithmic(min: f32, max: f32) -> Vec<f32> {
    LogTickGenerator::new()
        .generate_ticks(min, max, 32)
        .iter()
        .map(|tick| tick.value)
        .collect()
}

#[test]
fn linear_ticks_below_one() {
    assert_eq!(linear(5, 0.0, 0.1), [0.0, 0.05, 0.1]);
    assert_eq!(linear(5, 0.0, 1.0), [0.0, 0.5, 1.0]);
    assert_eq!(linear(5, -1.0, 0.0), [-1.0, -0.5, 0.0]);
    assert_eq!(linear(5, -0.5, 0.5), [-0.5, 0.0, 0.5]);
    assert_eq!(linear(5, 0.0, 0.001), [0.0, 0.0005, 0.001]);
    // The step is below 1 for every range narrower than 4
    assert_eq!(linear(5, 0.0, 2.0), [0.0, 0.5, 1.0, 1.5, 2.0]);
    assert_eq!(linear(5, 0.0, 3.0), [0.0, 1.0, 2.0, 3.0]);
}

/// Adding 0.1 ten times gives more than 1, so the last tick needs care.
#[test]
fn last_tick_is_not_lost() {
    assert_eq!(
        linear(11, 0.0, 1.0),
        [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0]
    );
}

/// 1.7 - 1.3 is a little more than 0.4 in `f32`.
#[test]
fn rounded_range_keeps_its_step() {
    assert_eq!(linear(5, 1.3, 1.7), [1.3, 1.4, 1.5, 1.6, 1.7]);
}

#[test]
fn minor_ticks_below_one() {
    let ticks = LinearTickGenerator::new(5)
        .with_minor_ticks(4)
        .generate_ticks(0.0f32, 0.001, 32);
    let major = ticks.iter().filter(|tick| tick.is_major).count();
    assert_eq!((major, ticks.len() - major), (3, 8));
}

#[test]
fn integer_axis_has_steps_of_at_least_one() {
    for (max, expected) in [(1, &[0, 1][..]), (2, &[0, 1, 2]), (3, &[0, 1, 2, 3])] {
        for count in [5, 20] {
            let ticks: Vec<i32> = LinearTickGenerator::new(count)
                .generate_ticks(0, max, 32)
                .iter()
                .map(|tick| tick.value)
                .collect();
            assert_eq!(ticks, expected, "0..{max}, {count} ticks wanted");
        }
    }
}

#[test]
fn nice_step_below_one() {
    for (range, step) in [
        (0.0025, 0.005),
        (0.01, 0.01),
        (0.1, 0.1),
        (0.25, 0.5),
        (0.9, 1.0),
    ] {
        assert_eq!(f32::nice_step(range), step, "nice_step({range})");
    }
}

#[test]
fn logarithmic_ticks_below_one() {
    assert_eq!(logarithmic(0.01, 100.0), [0.01, 0.1, 1.0, 10.0, 100.0]);
    assert_eq!(logarithmic(0.001, 1.0), [0.001, 0.01, 0.1, 1.0]);
    assert_eq!(logarithmic(1e-6, 1e-3), [1e-6, 1e-5, 1e-4, 1e-3]);
}

/// Passes without the patch too: these results must not change.
#[test]
fn steps_of_one_and_above_stay() {
    assert_eq!(linear(5, 0.0, 10.0), [0.0, 5.0, 10.0]);
    assert_eq!(linear(5, 0.0, 4.0), [0.0, 1.0, 2.0, 3.0, 4.0]);
    assert_eq!(linear(5, -40.0, 0.0), [-40.0, -30.0, -20.0, -10.0, 0.0]);
    assert_eq!(linear(5, 0.0, 400.0), [0.0, 100.0, 200.0, 300.0, 400.0]);
    assert_eq!(logarithmic(1.0, 1000.0), [1.0, 10.0, 100.0, 1000.0]);
    // Extreme magnitudes still end, inside the range
    for (min, max) in [(0.0, 1e-12), (0.0, 1e30), (-1e30, 1e30), (1e-20, 2e-20)] {
        let ticks = linear(5, min, max);
        assert!(ticks.len() <= 32);
        assert!(ticks.iter().all(|tick| (min..=max).contains(tick)));
    }
}

const W: usize = 72;
const H: usize = 61;
/// Column of the y axis: the left margin of the chart
const AXIS_X: usize = 20;

struct Frame(Vec<Rgb565>);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if self.bounding_box().contains(p) {
                self.0[p.y as usize * W + p.x as usize] = color;
            }
        }
        Ok(())
    }
}

/// An ordinary line chart of values from 0 to 1 with a y axis. Run with
/// `-- --nocapture` to see the picture.
#[test]
fn line_chart_from_zero_to_one_has_y_ticks() {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (x, y) in [(0.0, 0.0), (1.0, 0.7), (2.0, 0.4), (3.0, 1.0)] {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let y_axis = LinearAxis::new(0.0, 1.0, AxisOrientation::Vertical, AxisPosition::Left);
    let chart = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .margins(Margins::new(5, 5, 5, AXIS_X as u32))
        .with_y_axis(y_axis)
        .build()
        .unwrap();
    let mut frame = Frame(vec![Rgb565::WHITE; W * H]);
    let viewport = Rectangle::new(Point::zero(), frame.size());
    chart
        .draw(&data, chart.config(), viewport, &mut frame)
        .unwrap();

    for row in frame.0.chunks(W) {
        let line: String = row
            .iter()
            .map(|&color| match color {
                Rgb565::WHITE => '.',
                Rgb565::GREEN => 'o',
                _ => '#',
            })
            .collect();
        println!("{line}");
    }

    // Three columns left of the axis there are only tick marks: the axis line
    // is narrower and the labels end further left.
    let rows: Vec<usize> = (0..H)
        .filter(|y| frame.0[y * W + AXIS_X - 3] != Rgb565::WHITE)
        .collect();
    // 1.0 at the top of the plot area, 0.5 in the middle, 0.0 at the bottom
    assert_eq!(rows, [5, 30, 55]);
}
