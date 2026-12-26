//! Axes with grid, and the legend.

use embedded_charts::axes::{
    AxisOrientation, AxisPosition, AxisStyle, LinearAxis, LinearTickGenerator,
};
use embedded_charts::grid::{GridStyle, GridSystem};
use embedded_charts::legend::{
    DefaultLegend, DefaultLegendRenderer, LegendEntryType, LegendMargins, LegendPosition,
    LegendRenderer, PositionCalculator,
};
use embedded_charts::prelude::*;
use embedded_graphics::primitives::Rectangle;

use super::{color, config, key, margins};
use crate::canvas::{Record, EMPTY};
use crate::oracle::{abs, Plot, HIGH, LOW};
use crate::{Canvas, Report, Scratch, POINT_TOLERANCE};

const X_GRID: u8 = 0;
const Y_GRID: u8 = 1;
const X_TICK: u8 = 2;
const Y_TICK: u8 = 3;
const DASH: u8 = 4;

fn view(c: &Canvas) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(c.w as u32, c.h as u32))
}

fn axis(orientation: AxisOrientation, ticks: usize, colors: (u8, u8)) -> LinearAxis<f32, Rgb565> {
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    let mut style: AxisStyle<Rgb565> = AxisStyle::new();
    style.axis_line = LineStyle::solid(color(5));
    style.grid_lines = Some(LineStyle::solid(color(colors.0)));
    style.major_ticks.line = LineStyle::solid(color(colors.1));
    style.major_ticks.length = 5;
    style.major_ticks.visible = true;
    style.minor_ticks.visible = false;
    LinearAxis::new(
        core::hint::black_box(LOW),
        core::hint::black_box(HIGH),
        orientation,
        position,
    )
    .with_tick_generator(LinearTickGenerator::new(ticks))
    .with_style(style)
    .show_grid(true)
    .show_labels(false)
}

/// Grid lines and tick marks of a line chart's axes, and dashed grid lines at
/// the ticks of the same axes. -100..1000 with 12 preferred ticks has a step
/// of 100.
pub fn axes_grid(c: &mut Canvas, _: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    let plot = Plot::of(c.w, c.h);
    let Ok(chart) = LineChart::builder()
        .line_color(color(6))
        .margins(margins())
        .with_x_axis(axis(AxisOrientation::Horizontal, 12, (X_GRID, X_TICK)))
        .with_y_axis(axis(AxisOrientation::Vertical, 12, (Y_GRID, Y_TICK)))
        .build()
    else {
        report.require(false, "build_failed");
        return report;
    };
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    let _ = data.push(Point2D::new(LOW, 300.0));
    let _ = data.push(Point2D::new(HIGH, 700.0));
    let mut colors = [EMPTY; 8];
    for (i, slot) in colors.iter_mut().enumerate().take(4) {
        *slot = key(i as u8);
    }
    c.reset(Record::Fills(colors));
    let ok = chart.draw(&data, &config(), view(c), c).is_ok();
    report.require(ok, "draw_failed");
    report.require(!c.overflow, "record_too_small");

    let value = |i: i32| f64::from(LOW) + 100.0 * f64::from(i);
    let share = |v: f64| (v - f64::from(LOW)) / f64::from(HIGH - LOW);
    let (right, bottom) = (plot.left + plot.width - 1, plot.top + plot.height - 1);
    for (index, horizontal, tick) in [
        (X_GRID, true, false),
        (Y_GRID, false, false),
        (X_TICK, true, true),
        (Y_TICK, false, true),
    ] {
        let mut drawn = c.calls_of(key(index));
        for i in 0..12 {
            let Some(call) = drawn.next() else {
                report.require(false, "a_line_is_missing");
                break;
            };
            let at = share(value(i));
            if horizontal {
                report.add(abs(f64::from(call.x0) - plot.x(at)));
                let span = if tick {
                    (bottom, bottom + 5)
                } else {
                    (plot.top, bottom)
                };
                report.require(
                    call.x0 == call.x1 && (call.y0, call.y1) == span,
                    "wrong_layout",
                );
            } else {
                report.add(abs(f64::from(call.y0) - plot.y(at)));
                let span = if tick {
                    (plot.left - 5, plot.left)
                } else {
                    (plot.left, right)
                };
                report.require(
                    call.y0 == call.y1 && (call.x0, call.x1) == span,
                    "wrong_layout",
                );
            }
        }
        report.require(drawn.next().is_none(), "an_extra_line");
    }
    dashed_grid(&mut report, c);
    report
}

/// Dashed grid lines at 0, 200, ... 1000.
fn dashed_grid(report: &mut Report, c: &mut Canvas) {
    let plot = Plot::of(c.w, c.h);
    let area = Rectangle::new(
        Point::new(plot.left, plot.top),
        Size::new(plot.width as u32, plot.height as u32),
    );
    let mut style: GridStyle<Rgb565> = GridStyle::default();
    style.major.line.line_style = LineStyle::solid(color(DASH)).pattern(LinePattern::Dashed);
    let grid = GridSystem::builder().style(style).build();
    let x = axis(AxisOrientation::Horizontal, 7, (X_GRID, X_TICK));
    let y = axis(AxisOrientation::Vertical, 7, (Y_GRID, Y_TICK));
    let mut colors = [EMPTY; 8];
    colors[0] = key(DASH);
    c.reset(Record::Fills(colors));
    let ok = grid.draw_with_axes(area, Some(&x), Some(&y), c).is_ok();
    report.require(ok, "draw_failed");
    report.require(!c.overflow, "record_too_small");

    // Where the dash pattern starts and ends along a line is style, not data:
    // the line must lie at its value and have no gap longer than the
    // pattern's 4 pixels from end to end.
    let share = |i: i32| (200.0 * f64::from(i) - f64::from(LOW)) / f64::from(HIGH - LOW);
    let mut drawn = c.calls_of(key(DASH)).peekable();
    for horizontal in [true, false] {
        // These grid lines end one pixel past the area, as long as it is.
        let length = if horizontal { plot.height } else { plot.width };
        for line in 0..6 {
            let wanted = if horizontal {
                f64::from(plot.left) + share(line) * f64::from(plot.width - 1)
            } else {
                plot.y(share(line))
            };
            let mut covered = 0;
            while let Some(call) = drawn.next_if(|d| {
                if horizontal {
                    d.x0 == d.x1 && abs(f64::from(d.x0) - wanted) < 2.0
                } else {
                    d.y0 == d.y1 && abs(f64::from(d.y0) - wanted) < 2.0
                }
            }) {
                let (across, from, to) = if horizontal {
                    (call.x0, call.y0 - plot.top, call.y1 - plot.top)
                } else {
                    (call.y0, call.x0 - plot.left, call.x1 - plot.left)
                };
                report.add(abs(f64::from(across) - wanted));
                report.require(from <= covered + 5, "a_gap_in_a_dashed_line");
                report.require(from >= 0 && to <= length, "wrong_layout");
                covered = covered.max(to);
            }
            report.require(covered >= length - 5, "a_dashed_line_is_short_or_missing");
        }
    }
    report.require(drawn.next().is_none(), "an_extra_dash");
}

/// The lit pixels as offsets from `origin`, in one number.
fn shape(c: &Canvas, origin: Point, size: Size) -> (u32, u32) {
    let (mut hash, mut lit) = (0x811c_9dc5u32, 0);
    for y in -c.pad..c.h + c.pad {
        for x in -c.pad..c.w + c.pad {
            let color = c.get(x, y);
            if color == EMPTY {
                continue;
            }
            lit += 1;
            let (dx, dy) = (x - origin.x, y - origin.y);
            let inside = dx >= 0 && dy >= 0 && dx < size.width as i32 && dy < size.height as i32;
            for part in [dx as u32, dy as u32, u32::from(color), u32::from(inside)] {
                hash = (hash ^ part).wrapping_mul(0x0100_0193);
            }
        }
    }
    (hash, lit)
}

/// A legend of four entries at each of the eight fixed positions: its
/// rectangle where `f64` puts it, and the same picture there as at the origin.
pub fn legend(c: &mut Canvas, _: &mut Scratch) -> Report {
    let mut report = Report::new(POINT_TOLERANCE);
    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopRight);
    for (i, label) in ["north", "south", "east", "west"].into_iter().enumerate() {
        let entry = LegendEntryType::Bar {
            color: color(i as u8),
            border_color: None,
            border_width: 0,
        };
        report.require(legend.add_entry(label, entry).is_ok(), "add_entry_failed");
    }
    let size = legend.calculate_size();
    let renderer = DefaultLegendRenderer::<Rgb565>::new();
    c.reset(Record::Nothing);
    let ok = renderer
        .render(&legend, Rectangle::new(Point::zero(), size), c)
        .is_ok();
    report.require(ok, "draw_failed");
    let at_origin = shape(c, Point::zero(), size);
    report.require(at_origin.1 > 0, "nothing_drawn");

    let calculator =
        PositionCalculator::new(view(c), view(c)).with_margins(LegendMargins::all(MARGIN_U));
    let near = f64::from(MARGIN_U);
    let far_x = f64::from(c.w) - f64::from(size.width) - near;
    let far_y = f64::from(c.h) - f64::from(size.height) - near;
    // Start alignment: a legend at the top or bottom starts at the left.
    let positions = [
        (LegendPosition::Top, near, near),
        (LegendPosition::Bottom, near, far_y),
        (LegendPosition::Left, near, near),
        (LegendPosition::Right, far_x, near),
        (LegendPosition::TopLeft, near, near),
        (LegendPosition::TopRight, far_x, near),
        (LegendPosition::BottomLeft, near, far_y),
        (LegendPosition::BottomRight, far_x, far_y),
    ];
    for (position, x, y) in positions {
        let Ok(rect) = calculator.calculate_legend_rect(position, size) else {
            report.require(false, "no_rectangle");
            continue;
        };
        report.add(abs(f64::from(rect.top_left.x) - x).max(abs(f64::from(rect.top_left.y) - y)));
        report.require(rect.size == size, "wrong_layout");
        c.reset(Record::Nothing);
        let ok = renderer.render(&legend, rect, c).is_ok();
        report.require(ok, "draw_failed");
        report.require(
            shape(c, rect.top_left, size) == at_origin,
            "picture_changed_with_the_position",
        );
    }
    report
}

const MARGIN_U: u32 = crate::oracle::MARGIN as u32;
