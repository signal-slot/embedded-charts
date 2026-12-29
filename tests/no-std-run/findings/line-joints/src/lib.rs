//! Wide lines that turn, drawn by every chart that draws a line segment by
//! segment. See README.md. No allocator, no `std`.
#![no_std]

mod frame;

use core::fmt::{self, Write};

use embedded_charts::chart::{
    traits::{Chart, ChartBuilder},
    AnimatedStackedLineChart, ConnectionStyle, CurveChart, LineChart, LinePattern, ScatterChart,
    StackedData,
};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::math::{Math, Number};
use embedded_graphics::{
    geometry::{OriginDimensions, Point},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

pub use frame::{Frame, SIDE};

pub type Series = StaticDataSeries<Point2D, 256>;

/// The default margins of every chart: the plot is 101 pixels wide and high,
/// so that a value of the data below is a pixel.
pub const MARGIN: i32 = 10;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Line,
    SmoothedLine,
    /// `CurveChart` with its default interpolation.
    Curve,
    /// Two layers with half of each value.
    Stacked,
    /// Connection lines with markers of size 0.
    Scatter,
    /// The same with the default markers, 6 pixels wide.
    ScatterMarkers,
    ScatterDashed,
}

pub const KINDS: [(&str, Kind); 7] = [
    ("line", Kind::Line),
    ("line-smoothed", Kind::SmoothedLine),
    ("curve", Kind::Curve),
    ("stacked", Kind::Stacked),
    ("scatter", Kind::Scatter),
    ("scatter-markers", Kind::ScatterMarkers),
    ("scatter-dashed", Kind::ScatterDashed),
];

pub type Points = [(f32, f32)];

/// Evenly spaced in x, because stacked charts ignore x. The y values are even,
/// so that half of one is a whole pixel.
pub const DATA: [(&str, &Points); 4] = [
    ("peak", &[(0.0, 0.0), (50.0, 100.0), (100.0, 0.0)]),
    ("valley", &[(0.0, 100.0), (50.0, 0.0), (100.0, 100.0)]),
    (
        "mixed",
        &[
            (0.0, 0.0),
            (25.0, 30.0),
            (50.0, 0.0),
            (75.0, 20.0),
            (100.0, 100.0),
        ],
    ),
    (
        "step",
        &[
            (0.0, 0.0),
            (25.0, 2.0),
            (50.0, 94.0),
            (75.0, 100.0),
            (100.0, 100.0),
        ],
    ),
];

/// Line widths from 1 to this.
pub const WIDTHS: u32 = 10;

fn load(points: &Points, scale: f32, series: &mut Series) {
    series.clear();
    for &(x, y) in points {
        // A handful of points: they fit.
        let _ = series.push(Point2D::new(x, y * scale));
    }
}

/// Draws a red line on black. The upper layer of a stacked chart is green.
pub fn draw(
    kind: Kind,
    points: &Points,
    width: u32,
    series: &mut Series,
    frame: &mut Frame,
) -> bool {
    frame.clear();
    let viewport = Rectangle::new(Point::zero(), frame.size());
    load(points, 1.0, series);
    match kind {
        Kind::Line | Kind::SmoothedLine => LineChart::builder()
            .line_color(Rgb565::RED)
            .line_width(width)
            .smooth(kind == Kind::SmoothedLine)
            .build()
            .is_ok_and(|c| c.draw(series, c.config(), viewport, frame).is_ok()),
        Kind::Curve => CurveChart::builder()
            .line_color(Rgb565::RED)
            .line_width(width)
            .build()
            .is_ok_and(|c| c.draw(series, c.config(), viewport, frame).is_ok()),
        Kind::Stacked => {
            load(points, 0.5, series);
            let mut data = StackedData::new();
            data.add_layer(series.clone(), "lower", Rgb565::RED).is_ok()
                && data
                    .add_layer(series.clone(), "upper", Rgb565::GREEN)
                    .is_ok()
                && AnimatedStackedLineChart::builder()
                    .line_width(width)
                    .build()
                    .is_ok_and(|c| c.draw(&data, c.config(), viewport, frame).is_ok())
        }
        Kind::Scatter | Kind::ScatterMarkers | Kind::ScatterDashed => {
            let mut chart = ScatterChart::builder().with_connections(ConnectionStyle {
                color: Rgb565::RED,
                width,
                pattern: if kind == Kind::ScatterDashed {
                    LinePattern::Dashed
                } else {
                    LinePattern::Solid
                },
            });
            if kind != Kind::ScatterMarkers {
                chart = chart.point_size(0);
            }
            chart
                .build()
                .is_ok_and(|c| c.draw(series, c.config(), viewport, frame).is_ok())
        }
    }
}

/// One line per picture, after a line with the maths backend.
/// `judge` sees every picture; what it returns ends the line.
pub fn pictures<T: fmt::Display>(
    series: &mut Series,
    frame: &mut Frame,
    out: &mut impl Write,
    judge: impl Fn(Kind, &Points, u32, &Frame) -> T,
) -> fmt::Result {
    writeln!(
        out,
        "backend number={} provider={}",
        core::any::type_name::<Number>(),
        core::any::type_name_of_val(&Math::backend())
    )?;
    for (kind_name, kind) in KINDS {
        for (data_name, points) in DATA {
            for width in 1..=WIDTHS {
                let drawn = draw(kind, points, width, series, frame);
                writeln!(
                    out,
                    "picture {kind_name}/{data_name}/w{width} drawn={drawn} checksum={:08x} lit={}{}",
                    frame.checksum(),
                    frame.lit(),
                    judge(kind, points, width, frame)
                )?;
            }
        }
    }
    Ok(())
}
