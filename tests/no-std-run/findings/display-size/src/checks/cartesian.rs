//! Charts that place points: line, smoothed line, curve, stacked line, scatter.

use embedded_charts::chart::{AnimatedStackedLineChart, StackedData};
use embedded_charts::chart::{PointShape, ScatterChart};
use embedded_charts::prelude::*;
use embedded_graphics::primitives::Rectangle;

use super::{color, config, key, margins};
use crate::canvas::{Record, EMPTY};
use crate::oracle::{abs, series, Bounds, Plot, Rng};
use crate::{Canvas, Report, Scratch, POINT_TOLERANCE};

const LINE: u8 = 0;
const MARKER: u8 = 1;
const SEEDS: [u32; 3] = [1, 2, 3];

fn view(c: &Canvas) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(c.w as u32, c.h as u32))
}

fn fills(n: u8) -> Record {
    let mut colors = [EMPTY; 8];
    colors[0] = key(n);
    Record::Fills(colors)
}

/// The recorded square markers must be at the places of `data`, in order.
fn markers(report: &mut Report, c: &Canvas, bounds: Bounds, data: &[Point2D]) {
    let plot = Plot::of(c.w, c.h);
    let mut drawn = c.calls_of(key(MARKER));
    for p in data {
        let Some(m) = drawn.next() else {
            report.require(false, "a_point_is_missing");
            return;
        };
        let (x, y) = bounds.place(plot, p.x.into(), p.y.into());
        report.add(abs(f64::from(m.x0 + 1) - x).max(abs(f64::from(m.y0 + 1) - y)));
    }
    report.require(drawn.next().is_none(), "an_extra_point");
}

/// Every data point's place is within a pixel of a marker, so the line must
/// pass through all markers and be one piece.
fn unbroken(report: &mut Report, c: &mut Canvas, stack: &mut [u32]) {
    match c.one_piece(key(LINE), key(MARKER), stack) {
        Some(whole) => report.require(whole, "a_gap_in_the_curve"),
        None => report.require(false, "scratch_too_small"),
    }
}

fn bounds_of(data: &[Point2D]) -> Bounds {
    let mut b = Bounds::NONE;
    for p in data {
        b.add(p.x.into(), p.y.into());
    }
    b
}

fn marker_style() -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape: MarkerShape::Square,
        size: 3,
        color: color(MARKER),
        visible: true,
    }
}

fn line_chart(report: &mut Report, c: &mut Canvas, s: &mut Scratch, n: usize, smooth: u32) {
    let mut builder = LineChart::builder()
        .line_color(color(LINE))
        .line_width(1)
        .margins(margins())
        .with_markers(marker_style());
    if smooth > 0 {
        builder = builder.smooth(true).smooth_subdivisions(smooth);
    }
    let Ok(chart) = builder.build() else {
        return report.require(false, "build_failed");
    };
    for seed in SEEDS {
        let data = series(n, seed);
        c.reset(fills(MARKER));
        let ok = chart.draw(&data, &config(), view(c), c).is_ok();
        report.require(ok, "draw_failed");
        report.require(!c.overflow, "record_too_small");
        markers(report, c, bounds_of(data.as_slice()), data.as_slice());
        unbroken(report, c, s.stack);
    }
}

pub fn line(c: &mut Canvas, s: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    for n in [8, 64, 256] {
        line_chart(&mut report, c, s, n, 0);
    }
    report
}

pub fn smooth_line(c: &mut Canvas, s: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    // (n - 1) * subdivisions + 1 is at most 256.
    for (n, sub) in [(8, 16), (32, 8), (64, 4)] {
        line_chart(&mut report, c, s, n, sub);
    }
    report
}

/// The bounds of the Catmull-Rom curve through `data` (tension 0.5, open), in
/// `f64`. The curve chart scales to these, not to those of the data.
fn curve_bounds(data: &[Point2D], subdivisions: u32) -> Bounds {
    let at = |i: usize| {
        let p = data[i.min(data.len() - 1)];
        (f64::from(p.x), f64::from(p.y))
    };
    let mut b = bounds_of(data);
    for i in 0..data.len() - 1 {
        let (p0, p1, p2, p3) = (at(i.saturating_sub(1)), at(i), at(i + 1), at(i + 2));
        for j in 1..subdivisions {
            let t = f64::from(j) / f64::from(subdivisions);
            let spline = |a: f64, b: f64, c: f64, d: f64| {
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            };
            b.add(
                spline(p0.0, p1.0, p2.0, p3.0),
                spline(p0.1, p1.1, p2.1, p3.1),
            );
        }
    }
    b
}

pub fn curve(c: &mut Canvas, s: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    for (n, sub) in [(8, 16), (32, 8), (64, 4)] {
        let Ok(chart) = CurveChart::builder()
            .line_color(color(LINE))
            .line_width(1)
            .interpolation_type(InterpolationType::CatmullRom)
            .subdivisions(sub)
            .margins(margins())
            .with_markers(marker_style())
            .build()
        else {
            report.require(false, "build_failed");
            return report;
        };
        for seed in SEEDS {
            let data = series(n, seed);
            c.reset(fills(MARKER));
            let ok = chart.draw(&data, &config(), view(c), c).is_ok();
            report.require(ok, "draw_failed");
            report.require(!c.overflow, "record_too_small");
            let bounds = curve_bounds(data.as_slice(), sub);
            markers(&mut report, c, bounds, data.as_slice());
            unbroken(&mut report, c, s.stack);
        }
    }
    report
}

pub fn scatter(c: &mut Canvas, _: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    let Ok(chart) = ScatterChart::builder()
        .point_shape(PointShape::Square)
        .point_size(3)
        .point_color(color(MARKER))
        .margins(margins())
        .build()
    else {
        report.require(false, "build_failed");
        return report;
    };
    for n in [12, 256] {
        for seed in SEEDS {
            let data = series(n, seed);
            c.reset(fills(MARKER));
            let ok = chart.draw(&data, &config(), view(c), c).is_ok();
            report.require(ok, "draw_failed");
            report.require(!c.overflow, "record_too_small");
            markers(&mut report, c, bounds_of(data.as_slice()), data.as_slice());
        }
    }
    report
}

const LAYERS: u8 = 8;

/// The line along the top of each layer must join the places of its points.
/// Every segment is one `draw_iter` call, whose box has the segment's ends as
/// corners.
pub fn stacked_line(c: &mut Canvas, _: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    let chart: AnimatedStackedLineChart<Rgb565> = match AnimatedStackedLineChart::builder()
        .line_width(1)
        .margins(margins())
        .build()
    {
        Ok(chart) => chart,
        Err(_) => {
            report.require(false, "build_failed");
            return report;
        }
    };
    let plot = Plot::of(c.w, c.h);
    for n in [8, 32, 256] {
        let mut data: StackedData<Point2D, 256> = StackedData::new();
        let mut values = [[0.0f32; 256]; LAYERS as usize];
        let mut rng = Rng::new(7);
        for layer in 0..LAYERS {
            let mut points = StaticDataSeries::<Point2D, 256>::new();
            for (i, value) in values[usize::from(layer)][..n].iter_mut().enumerate() {
                // 0..1000: a stack clamps to its baseline below zero.
                *value = core::hint::black_box((rng.value() + 100.0) * 10.0 / 11.0);
                let _ = points.push(Point2D::new(i as f32, *value));
            }
            report.require(
                data.add_layer(points, "s", color(layer)).is_ok(),
                "add_layer_failed",
            );
        }
        c.reset(Record::Pixels);
        let ok = chart.draw(&data, &config(), view(c), c).is_ok();
        report.require(ok, "draw_failed");
        report.require(!c.overflow, "record_too_small");

        let mut max = 0.0f64;
        for i in 0..n {
            max = max.max(values.iter().map(|l| f64::from(l[i])).sum());
        }
        let place = |layer: u8, i: usize| {
            let total: f64 = values[..=usize::from(layer)]
                .iter()
                .map(|l| f64::from(l[i]))
                .sum();
            (plot.x(i as f64 / (n - 1) as f64), plot.y(total / max))
        };
        for layer in 0..LAYERS {
            let mut drawn = c.calls_of(key(layer));
            for i in 1..n {
                let Some(call) = drawn.next() else {
                    report.require(false, "a_segment_is_missing");
                    break;
                };
                let ((ax, ay), (bx, by)) = (place(layer, i - 1), place(layer, i));
                report.add(
                    abs(f64::from(call.x0) - ax.min(bx))
                        .max(abs(f64::from(call.x1) - ax.max(bx)))
                        .max(abs(f64::from(call.y0) - ay.min(by)))
                        .max(abs(f64::from(call.y1) - ay.max(by))),
                );
            }
            report.require(drawn.next().is_none(), "an_extra_segment");
        }
    }
    report
}
