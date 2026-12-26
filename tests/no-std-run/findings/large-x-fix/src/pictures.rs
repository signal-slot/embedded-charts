//! Seeded pictures at small values, to compare two trees of the library and two
//! maths backends.

use core::fmt::{self, Write};

use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::traits::{Chart, ChartBuilder};
use embedded_charts::chart::{CurveChart, LineChart, MarkerShape, MarkerStyle};
use embedded_charts::data::Point2D;
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

use crate::{Frame, Series};

/// Pictures of each kind and look.
const SEEDS: u32 = 500;

const KINDS: [&str; 5] = ["integers", "tenths", "thousandths", "fractions", "tiny"];
const LOOKS: [&str; 6] = ["plain", "smooth", "area", "markers", "axes", "curve"];

/// xorshift32
struct Random(u32);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 8) % n
    }

    /// An `f32` from 0 to below 1.
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
}

fn fill(kind: &str, random: &mut Random, series: &mut Series) {
    series.clear();
    let start = random.below(2000) as i32 - 1000;
    let mut x = 0.0;
    for i in 0..2 + random.below(63) as i32 {
        let whole = random.below(2001) as i32 - 1000;
        let (px, py) = match kind {
            "integers" => ((start + i) as f32, whole as f32),
            "tenths" => ((start + i) as f32 * 0.1, whole as f32 * 0.1),
            "thousandths" => ((start + i) as f32 * 0.001, whole as f32 * 0.001),
            // Uneven steps of up to 1, and any y from 0 to 10.
            "fractions" => {
                x += random.unit();
                (x, random.unit() * 10.0)
            }
            // Spans of a few hundredths.
            _ => (i as f32 * 0.001, random.unit() * 0.05),
        };
        let _ = series.push(Point2D::new(px, py));
    }
}

/// An axis range that cuts off a part of the data; neither ticks nor labels.
fn axis(
    orientation: AxisOrientation,
    values: impl Iterator<Item = f32>,
) -> LinearAxis<f32, Rgb565> {
    let (min, max) = values.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    LinearAxis::new(min, min + (max - min) * 0.75, orientation, position)
        .show_ticks(false)
        .show_labels(false)
}

fn draw(look: &str, series: &Series, frame: &mut Frame) -> bool {
    frame.clear();
    let line = LineChart::builder().line_color(Rgb565::GREEN);
    let line = match look {
        "curve" => {
            return CurveChart::<Rgb565>::builder()
                .line_color(Rgb565::GREEN)
                .subdivisions(4)
                .build()
                .is_ok_and(|c| c.draw(series, c.config(), Frame::area(), frame).is_ok())
        }
        "smooth" => line.smooth(true).smooth_subdivisions(4),
        "area" => line.fill_area(Rgb565::RED),
        "markers" => line.with_markers(MarkerStyle {
            shape: MarkerShape::Square,
            size: 3,
            color: Rgb565::RED,
            visible: true,
        }),
        "axes" => line
            .with_x_axis(axis(
                AxisOrientation::Horizontal,
                series.iter().map(|p| p.x),
            ))
            .with_y_axis(axis(AxisOrientation::Vertical, series.iter().map(|p| p.y))),
        _ => line,
    };
    line.build()
        .is_ok_and(|c| c.draw(series, c.config(), Frame::area(), frame).is_ok())
}

/// One line per picture: `picture <kind> <look> <seed> <ok> <lit> <checksum>`.
pub fn write(out: &mut impl Write) -> fmt::Result {
    let mut series = Series::new();
    let mut frame = Frame::new();
    for kind in KINDS {
        for seed in 1..=SEEDS {
            fill(
                kind,
                &mut Random(seed.wrapping_mul(0x9e37_79b9)),
                &mut series,
            );
            for look in LOOKS {
                let ok = draw(look, &series, &mut frame);
                let (lit, sum) = (frame.lit(), frame.checksum());
                writeln!(out, "picture {kind} {look} {seed} {ok} {lit} {sum:08x}")?;
            }
        }
    }
    Ok(())
}
