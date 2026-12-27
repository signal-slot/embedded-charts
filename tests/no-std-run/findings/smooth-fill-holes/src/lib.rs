//! Filled lines and curves that turn back in x, and a count of the background
//! pixels left under them. See README.md. No allocator, no `std`.
#![no_std]

mod frame;

use core::fmt::{self, Write};

use embedded_charts::chart::{
    traits::{Chart, ChartBuilder, Margins},
    CurveChart, LineChart,
};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::math::{interpolation::InterpolationType, Math, Number};
use embedded_graphics::{
    geometry::{OriginDimensions, Point},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

pub use frame::Frame;

pub type Series = StaticDataSeries<Point2D, 256>;

#[derive(Clone, Copy)]
pub enum Kind {
    /// `LineChart`, not smoothed.
    Straight,
    /// `LineChart` with `smooth(true)` and this many subdivisions.
    Smooth(u32),
    /// `CurveChart` with 8 subdivisions.
    Curve(InterpolationType),
}

pub const KINDS: [(&str, Kind); 6] = [
    ("line-straight", Kind::Straight),
    ("line-smooth-8", Kind::Smooth(8)),
    ("line-smooth-16", Kind::Smooth(16)),
    ("curve-cubic", Kind::Curve(InterpolationType::CubicSpline)),
    (
        "curve-catmull-rom",
        Kind::Curve(InterpolationType::CatmullRom),
    ),
    ("curve-bezier", Kind::Curve(InterpolationType::Bezier)),
];

/// The smallest known data with the fault.
pub const STEP: [(f32, f32); 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (20.0, 10.0)];

pub const DATA: [(&str, &[(f32, f32)]); 4] = [
    ("step", &STEP),
    (
        "close",
        &[(0.0, 10.0), (5.0, 20.0), (5.5, 90.0), (10.0, 95.0)],
    ),
    (
        "even",
        &[(0.0, 10.0), (3.0, 90.0), (6.0, 30.0), (9.0, 60.0)],
    ),
    // Not sorted: the line itself runs back, below its first segment and
    // then above it.
    ("back", &[(0.0, 5.0), (10.0, 5.0), (2.0, 0.0), (8.0, 10.0)]),
];

pub fn load(points: &[(f32, f32)], series: &mut Series) {
    series.clear();
    for &(x, y) in points {
        // Four points each.
        let _ = series.push(Point2D::new(x, y));
    }
}

/// Draws a red line over a blue area on black.
pub fn draw(kind: Kind, fill: bool, series: &Series, frame: &mut Frame) -> bool {
    frame.clear();
    let viewport = Rectangle::new(Point::zero(), frame.size());
    let margins = Margins::all(margin(kind) as u32);
    match kind {
        Kind::Straight | Kind::Smooth(_) => {
            let mut chart = LineChart::builder()
                .line_color(Rgb565::RED)
                .margins(margins);
            if fill {
                chart = chart.fill_area(Rgb565::BLUE);
            }
            if let Kind::Smooth(subdivisions) = kind {
                chart = chart.smooth(true).smooth_subdivisions(subdivisions);
            }
            chart
                .build()
                .is_ok_and(|c| c.draw(series, c.config(), viewport, frame).is_ok())
        }
        Kind::Curve(interpolation) => {
            let mut chart = CurveChart::builder()
                .interpolation_type(interpolation)
                .line_color(Rgb565::RED)
                .margins(margins);
            if fill {
                chart = chart.fill_area(Rgb565::BLUE);
            }
            chart
                .build()
                .is_ok_and(|c| c.draw(series, c.config(), viewport, frame).is_ok())
        }
    }
}

/// Without axes a curve chart always uses the default margins.
fn margin(kind: Kind) -> i32 {
    match kind {
        Kind::Curve(_) => Margins::default().top as i32,
        _ => 6,
    }
}

/// Background pixels in the plot area although the line runs above them in
/// their column and in both columns next to it.
fn holes(kind: Kind, frame: &Frame) -> usize {
    let size = frame.size();
    let (width, height, margin) = (size.width as i32, size.height as i32, margin(kind));
    let line_top = |x| (0..height).find(|&y| frame.at(x, y) == Rgb565::RED);
    (1..width - 1)
        .map(|x| {
            let (Some(a), Some(b), Some(c)) = (line_top(x - 1), line_top(x), line_top(x + 1))
            else {
                return 0;
            };
            let roof = a.max(b).max(c).max(margin - 1);
            (roof + 1..height - margin)
                .filter(|&y| frame.at(x, y) == Rgb565::BLACK)
                .count()
        })
        .sum()
}

/// One line per picture, after a line with the maths backend.
pub fn pictures(series: &mut Series, frame: &mut Frame, out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "backend number={} provider={}",
        core::any::type_name::<Number>(),
        core::any::type_name_of_val(&Math::backend())
    )?;
    for (kind_name, kind) in KINDS {
        for (data_name, points) in DATA {
            load(points, series);
            let drawn = draw(kind, true, series, frame);
            writeln!(
                out,
                "picture {kind_name}/{data_name} drawn={drawn} checksum={:08x} filled={} holes={}",
                frame.checksum(),
                frame.count(Rgb565::BLUE),
                holes(kind, frame)
            )?;
        }
    }
    Ok(())
}
