//! Seeded cases of the four operations. A family's checksum covers every value,
//! every call to the display and every frame of its cases.

use crate::{Calls, Frame, Rng, Sum};
use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, AxisValue, LinearAxis, LinearAxisBuilder,
    LinearTickGenerator, TickGenerator,
};
use embedded_charts::chart::{ConnectionStyle, ScatterChart};
use embedded_charts::data::aggregation::{AggregationConfig, AggregationStrategy, DataAggregation};
use embedded_charts::grid::{
    CustomGrid, GridContainer, GridOrientation, GridSpacing, GridStyle, GridSystem, LinearGrid,
    MajorGridStyle, TickAlignedGrid, TickBasedGrid,
};
use embedded_charts::prelude::*;
use embedded_graphics::primitives::Rectangle;

/// Runs case `seed` of a family and adds its results to the sum.
pub type Case = fn(seed: u32, frame: &mut Frame, sum: &mut Sum);

/// Name, case and number of cases. The first seeds of a family are its named
/// edge cases.
pub const FAMILIES: [(&str, Case, u32); 6] = [
    ("median", median, 1500),
    ("ticks-f32", ticks_f32, 3000),
    ("ticks-i32", ticks_i32, 1500),
    ("axis", axis, 300),
    ("grid", grid, 1500),
    ("joints", joints, 1500),
];

const SPECIAL: [u32; 18] = [
    0x7fc0_0000, // NaN
    0xffc0_0000, // NaN with the sign that x86 computes
    0x7f80_0001, // signalling NaNs: the smallest and the largest
    0xff80_0001,
    0x7fff_ffff,
    0xffff_ffff,
    0x7f80_0000, // infinities
    0xff80_0000,
    0x0000_0000, // zeros
    0x8000_0000,
    0x0000_0001, // the smallest numbers
    0x8000_0001,
    0x7f7f_ffff, // the largest numbers
    0xff7f_ffff,
    0x3f80_0000, // 1, -1, and the number after 1
    0xbf80_0000,
    0x3f80_0001,
    0x4b80_0000, // 2^24
];

/// Median downsampling: groups of 1 to 256 points, odd and even.
pub fn median(seed: u32, _: &mut Frame, sum: &mut Sum) {
    let rng = &mut Rng::new(seed);
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    let points = if rng.one_in(2) {
        rng.int(1, 24)
    } else {
        rng.int(1, 256)
    };
    // 0: any bits, 1: small whole numbers, 2: fractions, 3: only special
    // values, 4: only NaNs, 5: numbers with a few special values, 6: zeros
    let kind = seed % 7;
    let mut value = || {
        let bits = match kind {
            0 => rng.bits(),
            1 => (rng.int(-9, 9) as f32).to_bits(),
            2 => (rng.int(-32000, 32000) as f32 / 37.0).to_bits(),
            3 => rng.pick(&SPECIAL),
            4 => rng.pick(&SPECIAL[..6]) ^ rng.int(0, 1) as u32,
            5 if rng.one_in(5) => rng.pick(&SPECIAL),
            5 => (rng.int(-50, 50) as f32 / 8.0).to_bits(),
            _ => rng.pick(&[0x0000_0000, 0x8000_0000]),
        };
        f32::from_bits(bits)
    };
    for _ in 0..points {
        let _ = data.push(Point2D::new(value(), value()));
    }
    let config = AggregationConfig::new()
        .with_strategy(AggregationStrategy::Median)
        .with_target_points(rng.pick(&[1, 1, 2, 3, 7, 16, 60]))
        .with_preserve_endpoints(rng.one_in(2));
    match data.aggregate::<64>(&config) {
        Ok(out) => {
            sum.add(out.len() as u32);
            for p in out.iter() {
                sum.nan_f32(p.x);
                sum.nan_f32(p.y);
            }
        }
        Err(_) => sum.add(0xE44),
    }
}

/// Ends of axes: one tick, exact and inexact steps, a step that the axis loses,
/// the limits of `f32`, and ranges without ticks.
const RANGES: [(f32, f32); 34] = [
    (-45.0, 45.0),
    (-4.5, 4.5),
    (-0.45, 0.45),
    (0.0, 1.0),
    (0.1, 1.1),
    (-1.0, 0.0),
    (0.0, 20.0),
    (3.0, 97.0),
    (-1.0e11, 0.0),
    (-1.0e11, 1.0e11),
    (1.0e10, 1.0e10 + 4096.0),
    (16_777_216.0, 16_777_226.0),
    // Tick numbers around 2^21 and 2^22, where the counting ends
    (2_097_140.0, 2_097_160.0),
    (2_097_052.0, 2_097_056.0),
    (4_194_296.0, 4_194_312.0),
    (-4_194_312.0, -4_194_296.0),
    (-2_097_160.0, -2_097_140.0),
    (4_194_300.0, 4_194_304.0),
    (419_430.0, 419_430.6),
    (-419_430.6, -419_430.0),
    (209_715.0, 209_715.4),
    (f32::MIN, f32::MAX),
    (f32::MIN, -3.0e38),
    (3.0e38, f32::MAX),
    (0.0, f32::MAX),
    (f32::MIN, 0.0),
    (0.0, 1.0e-9),
    (1.0e-30, 2.0e-30),
    (-0.0, 0.0),
    (5.0, 5.0),
    (7.0, -7.0),
    (f32::NEG_INFINITY, 1.0),
    (0.0, f32::INFINITY),
    (f32::NAN, 1.0),
];

fn range_f32(seed: u32, rng: &mut Rng) -> (f32, f32) {
    if let Some(&range) = RANGES.get(seed as usize / 8) {
        return range;
    }
    let power = |rng: &mut Rng, lo, hi| {
        let mut v = rng.int(1, 9999) as f32 / 1000.0;
        for _ in 0..rng.int(0, hi) {
            v *= 10.0;
        }
        for _ in 0..rng.int(0, lo) {
            v /= 10.0;
        }
        v
    };
    match seed % 4 {
        0 => {
            let min = rng.int(-1000, 1000) as f32 / 10.0;
            (min, min + rng.int(1, 2000) as f32 / 10.0)
        }
        1 => {
            // Any size
            let size = power(rng, 12, 37);
            let min = -size * rng.int(-40, 40) as f32 / 16.0;
            (min, min + size)
        }
        2 => {
            // Far from zero for its size: large tick numbers
            let size = power(rng, 5, 8);
            let min = size * rng.int(-5_000_000, 5_000_000) as f32;
            (min, min + size)
        }
        _ => {
            // Any bits
            let (a, b) = (f32::from_bits(rng.bits()), f32::from_bits(rng.bits()));
            (a, b)
        }
    }
}

fn add_ticks<T: AxisValue>(rng: &mut Rng, min: T, max: T, sum: &mut Sum) {
    let mut generator = LinearTickGenerator::new(rng.int(0, 22) as usize);
    if rng.one_in(2) {
        generator = generator.with_minor_ticks(rng.int(0, 11) as usize);
    }
    let ticks = generator.generate_ticks(min, max, rng.pick(&[0, 1, 5, 20, 32, 40]));
    sum.add(ticks.len() as u32);
    for tick in &ticks {
        sum.f32(tick.value.to_f32());
        sum.add(tick.is_major.into());
        for b in tick.label.as_deref().unwrap_or("-").bytes() {
            sum.add(b.into());
        }
    }
}

pub fn ticks_f32(seed: u32, _: &mut Frame, sum: &mut Sum) {
    let rng = &mut Rng::new(seed);
    let (min, max) = range_f32(seed, rng);
    add_ticks(rng, min, max, sum);
}

pub fn ticks_i32(seed: u32, _: &mut Frame, sum: &mut Sum) {
    let rng = &mut Rng::new(seed);
    let (min, max) = match seed {
        0 => (i32::MIN, i32::MAX),
        1 => (i32::MIN, i32::MIN + 9),
        2 => (i32::MAX - 9, i32::MAX),
        3 => (0, 1),
        4 => (-45, 45),
        5 => (4, 4),
        _ => {
            let bound = rng.pick(&[5, 50, 1000, 40_000, 3_000_000, i32::MAX / 2]);
            let min = rng.int(-bound, bound);
            (min, min + rng.int(0, bound))
        }
    };
    add_ticks(rng, min, max, sum);
}

fn line_style(rng: &mut Rng) -> LineStyle<Rgb565> {
    LineStyle::solid(rng.pick(&[Rgb565::RED, Rgb565::GREEN, Rgb565::WHITE]))
        .width(rng.pick(&[0, 1, 1, 1, 2, 3, 4, 9, 300]))
        .pattern(rng.pick(&[
            LinePattern::Solid,
            LinePattern::Solid,
            LinePattern::Solid,
            LinePattern::Custom,
            LinePattern::Dashed,
            LinePattern::Dotted,
            LinePattern::DashDot,
        ]))
}

fn linear_axis(rng: &mut Rng, seed: u32, vertical: bool) -> Option<LinearAxis<f32, Rgb565>> {
    let (min, max) = range_f32(seed * 4, rng);
    let (orientation, position) = if vertical {
        (
            AxisOrientation::Vertical,
            rng.pick(&[AxisPosition::Left, AxisPosition::Right]),
        )
    } else {
        (
            AxisOrientation::Horizontal,
            rng.pick(&[AxisPosition::Top, AxisPosition::Bottom]),
        )
    };
    let mut axis = LinearAxisBuilder::new(orientation, position)
        .range(min, max)
        .tick_count(rng.int(2, 12) as usize)
        .show_grid(rng.one_in(2));
    if rng.one_in(3) {
        axis = axis.with_minor_ticks(rng.int(1, 5) as usize);
    }
    axis.build().ok()
}

/// Axes with labels in an area inside the frame.
pub fn axis(seed: u32, frame: &mut Frame, sum: &mut Sum) {
    let rng = &mut Rng::new(seed);
    frame.reset(Point::zero());
    let area = Rectangle::new(
        Point::new(rng.int(0, 40), rng.int(0, 20)),
        Size::new(rng.int(1, 90) as u32, rng.int(1, 44) as u32),
    );
    for vertical in [false, true] {
        let Some(axis) = linear_axis(rng, seed, vertical) else {
            sum.add(0xE44);
            continue;
        };
        let ok = axis.draw(area, &mut Calls { frame, sum }).is_ok();
        sum.add(ok.into());
    }
    sum.add(frame.sum());
}

/// Areas inside, partly outside and wholly outside the target, empty ones, and
/// ones at the ends of `i32`; with every kind of grid.
pub fn grid(seed: u32, frame: &mut Frame, sum: &mut Sum) {
    let rng = &mut Rng::new(seed);
    let corner = match seed % 6 {
        0 => Point::new(rng.int(-300, 300), rng.int(-300, 300)),
        // Not at the very ends: a line that reaches past them overflows in
        // embedded-graphics without the patches, so there is nothing to compare.
        1 => Point::new(i32::MIN + 2000, i32::MAX - 2000),
        2 => Point::new(i32::MAX - 2000, i32::MIN + 2000),
        _ => Point::zero(),
    };
    frame.reset(corner);
    // Relative to the target, saturating at the ends of `i32`
    let place = |rng: &mut Rng, base: i32, length: i32| {
        base.saturating_add(match rng.int(0, 5) {
            0 | 1 => rng.int(0, length / 2),
            2 => rng.int(-length, length),
            3 => rng.int(-3 * length, 3 * length),
            4 => 0,
            _ => rng.pick(&[i32::MIN, -70_000, -length, length - 1, length, i32::MAX]),
        })
    };
    let side = |rng: &mut Rng, length: i32| match rng.int(0, 5) {
        0 => length as u32,
        1 => rng.int(0, 3) as u32,
        2 => rng.pick(&[0, 1, 1000, 70_000, i32::MAX as u32, u32::MAX]),
        _ => rng.int(1, length) as u32,
    };
    let area = Rectangle::new(
        Point::new(place(rng, corner.x, 128), place(rng, corner.y, 64)),
        Size::new(side(rng, 128), side(rng, 64)),
    );
    let style = GridStyle::new().with_major(MajorGridStyle::new(line_style(rng)));
    let mut calls = Calls { frame, sum };

    let ok = if rng.one_in(6) {
        let (x, y) = (linear_axis(rng, seed, false), linear_axis(rng, seed, true));
        if rng.one_in(2) {
            GridSystem::builder()
                .style(style)
                .build()
                .draw_with_axes(area, x.as_ref(), y.as_ref(), &mut calls)
                .is_ok()
        } else {
            let mut ok = true;
            for (axis, orientation) in [
                (x, GridOrientation::Vertical),
                (y, GridOrientation::Horizontal),
            ] {
                let grid = TickBasedGrid::new(orientation).with_style(style.clone());
                ok &= axis.is_some_and(|a| grid.draw_with_axis(area, &a, &mut calls).is_ok());
            }
            ok
        }
    } else {
        let mut grid = GridSystem::<Rgb565>::new();
        for orientation in [GridOrientation::Horizontal, GridOrientation::Vertical] {
            let (base, length) = match orientation {
                GridOrientation::Horizontal => (area.top_left.y, 64),
                GridOrientation::Vertical => (area.top_left.x, 128),
            };
            let mut lines = match rng.int(0, 5) {
                0 => GridContainer::TickBasedF32(TickBasedGrid::new(orientation)),
                1 => {
                    let at: [i32; 8] = core::array::from_fn(|_| place(rng, base, length));
                    GridContainer::Custom(CustomGrid::new(orientation).with_lines(&at))
                }
                2 => GridContainer::Linear(LinearGrid::new(orientation, GridSpacing::Auto)),
                _ => {
                    // Never 0: one line would be drawn 64 times.
                    let spacing = rng.pick(&[1, 2, 5, 10, 16, 31, 100_000]);
                    GridContainer::Linear(LinearGrid::new(
                        orientation,
                        GridSpacing::Pixels(spacing),
                    ))
                }
            };
            lines.set_style(style.clone());
            match orientation {
                GridOrientation::Horizontal => grid.set_horizontal_grid(lines),
                GridOrientation::Vertical => grid.set_vertical_grid(lines),
            }
        }
        grid.draw(area, &mut calls).is_ok()
    };
    sum.add(ok.into());
    sum.add(frame.sum());
}

/// Wide lines through points in any order, so that they turn by any angle:
/// sharp, back on themselves, flat, along the axes and with repeated points.
pub fn joints(seed: u32, frame: &mut Frame, sum: &mut Sum) {
    let rng = &mut Rng::new(seed);
    frame.reset(match seed % 5 {
        0 => Point::new(rng.int(-300, 300), rng.int(-300, 300)),
        _ => Point::zero(),
    });
    let width = if rng.one_in(8) {
        rng.pick(&[64, 200, 255, 256, 1000])
    } else {
        rng.int(1, 20) as u32
    };
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    let mut last = (rng.int(0, 127), rng.int(0, 63));
    let mut step = (0, 0);
    for _ in 0..rng.int(2, 14) {
        let _ = data.push(Point2D::new(last.0 as f32, last.1 as f32));
        step = match (seed / 5) % 6 {
            // Anywhere
            0 => (rng.int(-127, 127), rng.int(-63, 63)),
            // Short steps: corners a pixel or two apart, repeated points
            1 => (rng.int(-2, 2), rng.int(-2, 2)),
            // Sharp: back beside the last step, or exactly on it
            2 => (-step.0 + rng.int(-9, 9), -step.1 + rng.int(-1, 1)),
            // Flat: nearly or exactly straight on
            3 => (step.0 + rng.int(-1, 1), step.1 + rng.int(-1, 1)),
            // Right angles
            4 => rng.pick(&[(9, 0), (-9, 0), (0, 9), (0, -9), (0, 0)]),
            // To the right, as most data
            _ => (rng.int(1, 14), rng.int(-40, 40)),
        };
        last = (
            (last.0 + step.0).clamp(0, 127),
            (last.1 + step.1).clamp(0, 63),
        );
    }
    // Larger than the target in some cases, so that joints are cut
    let grow = rng.pick(&[0, 0, 0, 40, 3000]);
    let area = Rectangle::new(
        frame.corner - Point::new_equal(grow),
        Size::new(128 + 2 * grow as u32, 64 + 2 * grow as u32),
    );
    let ok = if rng.one_in(4) {
        let style = ConnectionStyle {
            color: Rgb565::GREEN,
            width,
            pattern: embedded_charts::chart::LinePattern::Solid,
        };
        ScatterChart::builder()
            .with_connections(style)
            .build()
            .is_ok_and(|chart| {
                chart
                    .draw(&data, chart.config(), area, &mut Calls { frame, sum })
                    .is_ok()
            })
    } else {
        LineChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(width)
            .smooth(rng.one_in(6))
            .build()
            .is_ok_and(|chart| {
                chart
                    .draw(&data, chart.config(), area, &mut Calls { frame, sum })
                    .is_ok()
            })
    };
    sum.add(ok.into());
    sum.add(frame.sum());
}
