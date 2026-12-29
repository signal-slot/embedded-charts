//! The charts: named ones for each way a line can run, and seeded random ones.

use core::fmt::{self, Write};

use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::traits::{Chart, ChartBuilder, Margins};
use embedded_charts::chart::LineChart;
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::Rgb565,
    primitives::Rectangle,
};

use crate::Frame;

pub type Series = StaticDataSeries<Point2D, 256>;

/// Colours that nothing else in a chart has.
const FILL: Rgb565 = Rgb565::new(3, 7, 5);
const LINE: Rgb565 = Rgb565::new(9, 20, 3);

/// How a series is drawn.
#[derive(Clone, Copy)]
pub struct Look {
    pub frame: Size,
    pub viewport: Rectangle,
    pub margin: u32,
    pub fill: bool,
    /// Subdivisions of a smoothed line; 0 draws a straight one.
    pub smooth: u32,
    /// Axis ranges (x, then y) in place of the data's own range.
    pub ranges: Option<[(f32, f32); 2]>,
}

impl Look {
    /// The whole of a frame, filled, without margins.
    pub const fn filled(width: u32, height: u32, smooth: u32) -> Self {
        let frame = Size::new(width, height);
        Self {
            frame,
            viewport: Rectangle::new(Point::new(0, 0), frame),
            margin: 0,
            fill: true,
            smooth,
            ranges: None,
        }
    }
}

fn axis((min, max): (f32, f32), orientation: AxisOrientation) -> LinearAxis<f32, Rgb565> {
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    LinearAxis::new(min, max, orientation, position)
        .show_ticks(false)
        .show_labels(false)
}

pub fn chart(look: &Look) -> Option<LineChart<Rgb565>> {
    let mut chart = LineChart::builder()
        .line_color(LINE)
        .margins(Margins::all(look.margin));
    if look.fill {
        chart = chart.fill_area(FILL);
    }
    if look.smooth > 0 {
        chart = chart.smooth(true).smooth_subdivisions(look.smooth);
    }
    if let Some([x, y]) = look.ranges {
        chart = chart
            .with_x_axis(axis(x, AxisOrientation::Horizontal))
            .with_y_axis(axis(y, AxisOrientation::Vertical));
    }
    chart.build().ok()
}

pub fn draw(series: &Series, look: &Look, frame: &mut Frame) -> bool {
    frame.reset(look.frame);
    chart(look).is_some_and(|c| c.draw(series, c.config(), look.viewport, frame).is_ok())
}

pub fn load(points: &[(f32, f32)], series: &mut Series) {
    series.clear();
    for &(x, y) in points {
        // At most 256 points everywhere in this file.
        let _ = series.push(Point2D::new(x, y));
    }
}

/// Nine unevenly spaced points: the smoothed line steps back in x.
pub const UNEVEN: [(f32, f32); 9] = [
    (0.0, 3.0),
    (1.0, 9.0),
    (12.0, 2.0),
    (13.0, 7.0),
    (14.0, 5.0),
    (30.0, 10.0),
    (31.0, 0.0),
    (47.0, 6.0),
    (48.0, 4.0),
];

/// Twelve evenly spaced points.
pub const EVEN: [(f32, f32); 12] = [
    (0.0, 1.0),
    (1.0, 4.0),
    (2.0, 2.0),
    (3.0, 6.0),
    (4.0, 3.0),
    (5.0, 8.0),
    (6.0, 5.0),
    (7.0, 2.0),
    (8.0, 4.0),
    (9.0, 9.0),
    (10.0, 6.0),
    (11.0, 3.0),
];

const NAMED: [(&str, &[(f32, f32)]); 13] = [
    ("sorted-even", &EVEN),
    ("sorted-uneven", &UNEVEN),
    (
        "unsorted",
        &[
            (5.0, 1.0),
            (2.0, 8.0),
            (9.0, 3.0),
            (0.0, 6.0),
            (7.0, 9.0),
            (3.0, 0.0),
        ],
    ),
    (
        "falling",
        &[(9.0, 1.0), (6.0, 7.0), (5.0, 2.0), (1.0, 9.0), (0.0, 4.0)],
    ),
    (
        "repeated-x",
        &[
            (0.0, 2.0),
            (0.0, 7.0),
            (4.0, 3.0),
            (4.0, 9.0),
            (4.0, 1.0),
            (8.0, 5.0),
            (8.0, 5.0),
        ],
    ),
    (
        "repeated-x-unsorted",
        &[
            (4.0, 2.0),
            (4.0, 7.0),
            (8.0, 3.0),
            (8.0, 9.0),
            (4.0, 1.0),
            (0.0, 5.0),
            (0.0, 0.0),
            (4.0, 6.0),
        ],
    ),
    ("one-x", &[(3.0, 2.0), (3.0, 9.0), (3.0, 0.0)]),
    ("two-points", &[(0.0, 1.0), (1.0, 5.0)]),
    ("two-points-falling", &[(1.0, 1.0), (0.0, 5.0)]),
    ("two-equal-points", &[(1.0, 1.0), (1.0, 1.0)]),
    ("one-point", &[(1.0, 1.0)]),
    ("three-uneven", &[(0.0, 0.0), (1.0, 5.0), (12.0, 1.0)]),
    (
        "spiral",
        &[
            (5.0, 5.0),
            (6.0, 6.0),
            (4.0, 7.0),
            (3.0, 3.0),
            (8.0, 2.0),
            (9.0, 9.0),
            (1.0, 10.0),
            (0.0, 0.0),
            (11.0, 1.0),
        ],
    ),
];

/// The places a named line is drawn in.
fn places(smooth: u32) -> [(&'static str, Look); 7] {
    let full = Look::filled(128, 64, smooth);
    let part = |x, y, w, h| Look {
        viewport: Rectangle::new(Point::new(x, y), Size::new(w, h)),
        ..full
    };
    [
        ("full", full),
        // The line leaves the chart area on all sides, and starts outside.
        (
            "cut",
            Look {
                ranges: Some([(2.5, 7.0), (2.0, 6.5)]),
                margin: 9,
                ..full
            },
        ),
        // The whole line is left or right of the chart area.
        (
            "beside",
            Look {
                ranges: Some([(-9.0, -1.0), (0.0, 9.0)]),
                ..full
            },
        ),
        ("off-frame", part(-40, -11, 131, 90)),
        ("one-column", part(30, 5, 1, 50)),
        ("one-row", part(3, 30, 100, 1)),
        ("wide", Look::filled(1024, 64, smooth)),
    ]
}

/// xorshift32
struct Random(u32);

impl Random {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) % n
    }

    /// From `low` to `low + span`, in steps of 1/16.
    fn value(&mut self, low: i32, span: u32) -> f32 {
        low as f32 + self.below(span * 16 + 1) as f32 / 16.0
    }
}

/// Fills `series` with a random line and returns a random look for it.
fn random(seed: u32, series: &mut Series) -> Look {
    let r = &mut Random(seed.wrapping_mul(0x9e37_79b9));
    let n = 2 + r.below(15);
    series.clear();
    let kind = r.below(4);
    let mut x = 0.0;
    for i in 0..n {
        x = match kind {
            // Rising in even steps, and in steps of very different length.
            0 => i as f32,
            1 => {
                let far = r.below(3) == 0;
                x + r.value(0, if far { 40 } else { 2 })
            }
            // Any order, and any order with many equal values.
            2 => r.value(-20, 40),
            _ => r.below(4) as f32,
        };
        let _ = series.push(Point2D::new(x, r.value(-10, 20)));
    }
    let size = |r: &mut Random| Size::new(1 + r.below(128), 1 + r.below(64));
    let whole = Look::filled(128, 64, 0);
    Look {
        viewport: match r.below(3) {
            0 => whole.viewport,
            1 => Rectangle::new(Point::zero(), size(r)),
            _ => Rectangle::new(
                Point::new(r.below(100) as i32 - 50, r.below(60) as i32 - 30),
                size(r),
            ),
        },
        margin: r.below(3) * 4,
        smooth: if r.below(3) == 0 { 0 } else { 1 + r.below(16) },
        ranges: (r.below(4) == 0).then(|| {
            let (x, y) = (r.value(-10, 10), r.value(-8, 8));
            [(x, x + 1.0 + r.value(0, 15)), (y, y + 1.0 + r.value(0, 10))]
        }),
        ..whole
    }
}

/// Random lines.
pub const SEEDS: u32 = 600;

/// Calls `f` for every chart, with a name for it.
pub fn for_each(
    series: &mut Series,
    mut f: impl FnMut(fmt::Arguments<'_>, &Series, &Look) -> fmt::Result,
) -> fmt::Result {
    for (name, points) in NAMED {
        load(points, series);
        for smooth in [0, 3, 8] {
            for (place, look) in places(smooth) {
                f(format_args!("{name}/{place}/{smooth}"), series, &look)?;
            }
        }
    }
    for seed in 1..=SEEDS {
        let look = random(seed, series);
        f(format_args!("random/{seed}/{}", look.smooth), series, &look)?;
    }
    Ok(())
}

/// One line per picture.
pub fn pictures(series: &mut Series, frame: &mut Frame, out: &mut impl Write) -> fmt::Result {
    for_each(series, |name, series, look| {
        let ok = draw(series, look, frame);
        writeln!(
            out,
            "picture {name} ok={ok} fill={} lit={} written={} checksum={:08x}",
            frame.count(FILL),
            frame.lit(),
            frame.written,
            frame.checksum()
        )
    })
}
