//! Charts made of rectangles: bar, stacked bar, heatmap, box plot, error bars.

use embedded_charts::chart::{AnimatedStackedBarChart, StackedData};
use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::prelude::*;
use embedded_graphics::primitives::Rectangle;

use super::{color, config, key, margins};
use crate::canvas::{Call, Record, EMPTY, NO_CALL};
use crate::oracle::{abs, series, Bounds, Plot, Rng, HIGH, LOW};
use crate::{Canvas, Report, Scratch, POINT_TOLERANCE};

const SEEDS: [u32; 3] = [1, 2, 3];

fn view(c: &Canvas) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(c.w as u32, c.h as u32))
}

fn fills(n: u8) -> Record {
    let mut colors = [EMPTY; 8];
    for (i, c) in colors.iter_mut().enumerate().take(usize::from(n)) {
        *c = key(i as u8);
    }
    Record::Fills(colors)
}

/// The next recorded call of `color`, or `NO_CALL` and a fault.
fn next<'a>(report: &mut Report, calls: &mut impl Iterator<Item = &'a Call>) -> Call {
    match calls.next() {
        Some(call) => *call,
        None => {
            report.require(false, "a_rectangle_is_missing");
            NO_CALL
        }
    }
}

/// Columns or rows that do not come from a data value must be exact.
fn exact(report: &mut Report, drawn: i32, wanted: i32) {
    report.require(drawn == wanted, "wrong_layout");
}

fn edge(report: &mut Report, drawn: i32, wanted: f64) {
    report.add(abs(f64::from(drawn) - wanted));
}

pub fn bar(c: &mut Canvas, _: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    let plot = Plot::of(c.w, c.h);
    for orientation in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        let vertical = orientation == BarOrientation::Vertical;
        let (along, across) = if vertical {
            (plot.height, plot.width)
        } else {
            (plot.width, plot.height)
        };
        let Ok(chart) = BarChart::builder()
            .orientation(orientation)
            .bar_width(BarWidth::Percentage(0.8))
            .spacing(0)
            .colors(&[color(0)])
            .build()
        else {
            report.require(false, "build_failed");
            return report;
        };
        // The series capacity, or one bar per pixel if the display is small.
        for n in [12, 256.min(across as usize)] {
            for seed in SEEDS {
                let data = series(n, seed);
                c.reset(fills(1));
                let ok = chart.draw(&data, &config(), view(c), c).is_ok();
                report.require(ok, "draw_failed");
                report.require(!c.overflow, "record_too_small");

                let (mut low, mut high) = (0.0f64, 0.0f64);
                for p in data.as_slice() {
                    low = low.min(p.y.into());
                    high = high.max(p.y.into());
                }
                let at = |v: f64| (v - low) / (high - low) * f64::from(along);
                let slot = across / n as i32;
                let width = ((slot.max(1) as f32 * 0.8) as i32).max(1);
                let mut drawn = c.calls_of(key(0));
                for (i, p) in data.as_slice().iter().enumerate() {
                    let call = next(&mut report, &mut drawn);
                    let y = f64::from(p.y);
                    let (from, to) = (at(y.min(0.0)), at(y.max(0.0)));
                    let offset = i as i32 * slot.max(1) + (slot.max(1) - width) / 2;
                    let (start, end) = if vertical {
                        exact(&mut report, call.x0, plot.left + offset);
                        exact(&mut report, call.x1, plot.left + offset + width - 1);
                        let bottom = plot.top + plot.height;
                        (bottom - call.y1 - 1, bottom - call.y0)
                    } else {
                        exact(&mut report, call.y0, plot.top + offset);
                        exact(&mut report, call.y1, plot.top + offset + width - 1);
                        (call.x0 - plot.left, call.x1 + 1 - plot.left)
                    };
                    edge(&mut report, start, from);
                    edge(&mut report, end, to);
                }
                report.require(drawn.next().is_none(), "an_extra_rectangle");
            }
        }
    }
    report
}

const LAYERS: u8 = 8;

pub fn stacked_bar(c: &mut Canvas, _: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    let plot = Plot::of(c.w, c.h);
    let chart: AnimatedStackedBarChart<Rgb565> = match AnimatedStackedBarChart::builder()
        .spacing(0)
        .margins(margins())
        .build()
    {
        Ok(chart) => chart,
        Err(_) => {
            report.require(false, "build_failed");
            return report;
        }
    };
    for n in [12, 256.min(plot.width as usize)] {
        let mut data: StackedData<Point2D, 256> = StackedData::new();
        let mut values = [[0.0f32; 256]; LAYERS as usize];
        let mut rng = Rng::new(7);
        for layer in 0..LAYERS {
            let mut points = StaticDataSeries::<Point2D, 256>::new();
            for (i, value) in values[usize::from(layer)][..n].iter_mut().enumerate() {
                *value = core::hint::black_box((rng.value() + 100.0) * 10.0 / 11.0);
                let _ = points.push(Point2D::new(i as f32, *value));
            }
            report.require(
                data.add_layer(points, "s", color(layer)).is_ok(),
                "add_layer_failed",
            );
        }
        c.reset(fills(LAYERS));
        let ok = chart.draw(&data, &config(), view(c), c).is_ok();
        report.require(ok, "draw_failed");
        report.require(!c.overflow, "record_too_small");

        let mut max = 0.0f64;
        for i in 0..n {
            max = max.max(values.iter().map(|l| f64::from(l[i])).sum());
        }
        let width = plot.width / n as i32;
        let left = plot.left + (plot.width - width * n as i32) / 2;
        let base = plot.top + plot.height;
        // The calls go bar by bar and, within a bar, from the bottom layer
        // up; a layer of no height has none.
        let mut calls = c.calls().iter().peekable();
        for i in 0..n {
            let x = left + i as i32 * width;
            let mut total = 0.0;
            let mut top = base;
            for (layer, value) in (0..LAYERS).zip(values.iter().map(|l| l[i])) {
                total += f64::from(value);
                let wanted = total / max * f64::from(plot.height - 1);
                if let Some(call) = calls.next_if(|d| d.x0 == x && d.color == key(layer)) {
                    exact(&mut report, call.x1, x + width - 1);
                    exact(&mut report, call.y1, top - 1);
                    top = call.y0;
                }
                edge(&mut report, base - top, wanted);
            }
        }
        report.require(calls.next().is_none(), "an_extra_rectangle");
    }
    report
}

const STOPS: u8 = 8;

fn heatmap_of<const COLS: usize, const ROWS: usize>(report: &mut Report, c: &mut Canvas) {
    let mut ramp: ColorRamp<Rgb565, 8> = ColorRamp::new();
    for i in 0..STOPS {
        report.require(
            ramp.add_stop(f32::from(i) / f32::from(STOPS), color(i))
                .is_ok(),
            "build_failed",
        );
    }
    let Ok(chart) = HeatmapChart::<Rgb565, 8>::builder()
        .ramp(ramp)
        .cell_gap(1)
        .margins(margins())
        .build()
    else {
        return report.require(false, "build_failed");
    };
    let plot = Plot::of(c.w, c.h);
    let width = (plot.width - (COLS as i32 - 1)) / COLS as i32;
    let height = (plot.height - (ROWS as i32 - 1)) / ROWS as i32;
    for seed in SEEDS {
        let mut rng = Rng::new(seed);
        let mut cells = [[0.0f32; COLS]; ROWS];
        for (i, cell) in cells.iter_mut().flatten().enumerate() {
            *cell = match i {
                0 => LOW,
                1 => HIGH,
                _ => rng.value(),
            };
            *cell = core::hint::black_box(*cell);
        }
        let data = HeatmapData::from_rows(cells);
        c.reset(fills(STOPS));
        let ok = chart.draw(&data, view(c), c).is_ok();
        report.require(ok, "draw_failed");
        report.require(!c.overflow, "record_too_small");
        let mut calls = c.calls().iter();
        for (row, values) in cells.iter().enumerate() {
            for (col, &v) in values.iter().enumerate() {
                let call = next(report, &mut calls);
                let x = plot.left + col as i32 * (width + 1);
                let y = plot.top + row as i32 * (height + 1);
                exact(report, call.x0, x);
                exact(report, call.x1, x + width - 1);
                exact(report, call.y0, y);
                exact(report, call.y1, y + height - 1);
                let t = f64::from(v - LOW) / f64::from(HIGH - LOW);
                let stop = ((t * f64::from(STOPS)) as u8).min(STOPS - 1);
                report.require(call.color == key(stop), "wrong_cell_colour");
            }
        }
        report.require(calls.next().is_none(), "an_extra_rectangle");
    }
}

pub fn heatmap(c: &mut Canvas, _: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    heatmap_of::<8, 8>(&mut report, c);
    heatmap_of::<32, 16>(&mut report, c);
    report
}

const WHISKER: u8 = 0;
const BOX: u8 = 1;
const MEDIAN: u8 = 2;

fn box_plot_of<const N: usize>(report: &mut Report, c: &mut Canvas) {
    const CAP: i32 = 5;
    let Ok(chart) = BoxPlotChart::builder()
        .whisker_color(color(WHISKER))
        .box_color(color(BOX))
        .median_color(color(MEDIAN))
        .cap_width(CAP as u32)
        .margins(margins())
        .build()
    else {
        return report.require(false, "build_failed");
    };
    let plot = Plot::of(c.w, c.h);
    for seed in SEEDS {
        let mut rng = Rng::new(seed);
        let mut values = [[0.0f32; 5]; N];
        let mut data: BoxPlotData<N> = BoxPlotData::new();
        for (i, v) in values.iter_mut().enumerate() {
            // Five values far enough apart that every part is drawn.
            let mut at = LOW + (rng.value() - LOW) / 5.5;
            for value in v.iter_mut() {
                *value = core::hint::black_box(at);
                at += 150.0 + (rng.value() - LOW) / 18.0;
            }
            if i == 0 {
                v[0] = LOW;
            }
            if i == 1 {
                v[4] = HIGH;
            }
            let stats = BoxPlotStats::new(v[0], v[1], v[2], v[3], v[4]);
            report.require(stats.is_ok_and(|s| data.push(s).is_ok()), "add_data_failed");
        }
        c.reset(fills(3));
        let ok = chart.draw(&data, view(c), c).is_ok();
        report.require(ok, "draw_failed");
        report.require(!c.overflow, "record_too_small");

        let mut range = Bounds::NONE;
        for v in values.iter().flatten() {
            range.add(0.0, f64::from(*v));
        }
        let y = |v: f32| plot.y((f64::from(v) - range.y0) / (range.y1 - range.y0));
        let slot = plot.width / N as i32;
        let box_width = ((0.6 * slot as f32 + 0.5) as i32).clamp(1, (slot - 2).max(1));
        let mut calls = c.calls().iter();
        for (i, v) in values.iter().enumerate() {
            let cx = plot.left + i as i32 * slot + slot / 2;
            let upper = next(report, &mut calls);
            let lower = next(report, &mut calls);
            let caps = [next(report, &mut calls), next(report, &mut calls)];
            let body = next(report, &mut calls);
            let median = next(report, &mut calls);
            report.require(
                [upper, lower, caps[0], caps[1]]
                    .iter()
                    .all(|d| d.color == key(WHISKER))
                    && body.color == key(BOX)
                    && median.color == key(MEDIAN),
                "a_part_is_missing",
            );
            exact(report, upper.x0, cx);
            exact(report, upper.x1, cx);
            exact(report, lower.x0, cx);
            exact(report, lower.x1, cx);
            edge(report, upper.y0, y(v[4]));
            edge(report, upper.y1 + 1, y(v[3]));
            edge(report, lower.y0 - 1, y(v[1]));
            edge(report, lower.y1, y(v[0]));
            for (cap, value) in caps.iter().zip([v[4], v[0]]) {
                exact(report, cap.x0, (cx - CAP / 2).max(plot.left));
                exact(
                    report,
                    cap.x1,
                    (cx - CAP / 2 + CAP - 1).min(plot.left + plot.width - 1),
                );
                edge(report, cap.y0, y(value));
            }
            exact(report, body.x0, cx - box_width / 2);
            exact(report, body.x1, cx - box_width / 2 + box_width - 1);
            edge(report, body.y0, y(v[3]));
            edge(report, body.y1, y(v[1]));
            edge(report, median.y0, y(v[2]));
        }
        report.require(calls.next().is_none(), "an_extra_rectangle");
    }
}

pub fn box_plot(c: &mut Canvas, _: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    box_plot_of::<8>(&mut report, c);
    box_plot_of::<48>(&mut report, c);
    report
}

fn error_bars_of<const N: usize>(report: &mut Report, c: &mut Canvas) {
    let renderer = ErrorBarRenderer::builder()
        .color(color(0))
        .line_width(1)
        .cap_width(6)
        .margins(margins())
        .build();
    let plot = Plot::of(c.w, c.h);
    for seed in SEEDS {
        let mut rng = Rng::new(seed);
        // x, y, y below, y above, x below, x above.
        let mut values = [[0.0f32; 6]; N];
        let mut data: ErrorBarData<N> = ErrorBarData::new();
        for (i, v) in values.iter_mut().enumerate() {
            // Values and error ends stay within LOW..HIGH.
            let inner = |r: f32| LOW + 50.0 + (r - LOW) * 10.0 / 11.0;
            let amount = |r: f32| 10.0 + (r - LOW) / 28.0;
            v[0] = inner(LOW + 1100.0 * i as f32 / (N - 1) as f32);
            v[1] = inner(rng.value());
            for e in &mut v[2..] {
                *e = amount(rng.value());
            }
            *v = core::hint::black_box(*v);
            let error = ErrorValue::asymmetric(v[2], v[3]).with_x_asymmetric(v[4], v[5]);
            let point = ErrorPoint::new(Point2D::new(v[0], v[1]), error);
            report.require(data.push(point).is_ok(), "add_data_failed");
        }
        c.reset(fills(1));
        let ok = renderer.draw(&data, view(c), c).is_ok();
        report.require(ok, "draw_failed");
        report.require(!c.overflow, "record_too_small");

        let mut b = Bounds::NONE;
        for v in values {
            let [x, y, below, above, left, right] = v.map(f64::from);
            b.add(x - left, y - below);
            b.add(x + right, y + above);
        }
        let mut calls = c.calls().iter();
        for v in values {
            let [x, y, below, above, left, right] = v.map(f64::from);
            let (cx, cy) = b.place(plot, x, y);
            let (lx, ty) = b.place(plot, x - left, y + above);
            let (rx, by) = b.place(plot, x + right, y - below);
            let whisker = next(report, &mut calls);
            edge(report, whisker.x0, cx);
            edge(report, whisker.y0, ty);
            edge(report, whisker.y1, by);
            for wanted in [ty, by] {
                let cap = next(report, &mut calls);
                edge(report, cap.x0 + 3, cx);
                edge(report, cap.y0, wanted);
            }
            let whisker = next(report, &mut calls);
            edge(report, whisker.x0, lx);
            edge(report, whisker.x1, rx);
            edge(report, whisker.y0, cy);
            for wanted in [lx, rx] {
                let cap = next(report, &mut calls);
                edge(report, cap.x0, wanted);
                edge(report, cap.y0 + 3, cy);
            }
        }
        report.require(calls.next().is_none(), "an_extra_rectangle");
    }
}

pub fn error_bar(c: &mut Canvas, _: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    error_bars_of::<12>(&mut report, c);
    error_bars_of::<128>(&mut report, c);
    report
}
