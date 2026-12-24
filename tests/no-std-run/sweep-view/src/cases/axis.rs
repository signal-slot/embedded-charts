//! Axes, tick generators and nice ranges.

use super::{area, limits, line_style, COLORS};
use crate::{Frame, Rng, Sum};
use embedded_charts::axes::{
    calculate_nice_range, Axis, AxisOrientation, AxisPosition, AxisStyle, AxisValue, LinearAxis,
    LinearAxisBuilder, LogTickGenerator, RangeCalculationConfig, Tick, TickGenerator, TickStyle,
};
use embedded_graphics::{pixelcolor::Rgb565, primitives::Rectangle};

pub fn axis_f32(rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let (min, max) = limits(rng);
    axis(rng, min, max, frame, sum)
}

pub fn axis_i32(rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let bound = rng.pick(&[5, 50, 1_000, 40_000, 1_000_000]);
    let min = rng.int(-bound, bound - 1);
    let max = min + rng.int(1, bound);
    axis(rng, min, max, frame, sum)
}

/// Draws an axis and its grid lines, and adds its ticks, labels and mapping.
fn axis<T: AxisValue>(rng: &mut Rng, min: T, max: T, frame: &mut Frame, sum: &mut Sum) -> bool {
    let (orientation, position) = rng.pick(&[
        (AxisOrientation::Horizontal, AxisPosition::Bottom),
        (AxisOrientation::Horizontal, AxisPosition::Top),
        (AxisOrientation::Vertical, AxisPosition::Left),
        (AxisOrientation::Vertical, AxisPosition::Right),
    ]);
    let Some(axis) = build_axis(rng, min, max, orientation, position) else {
        return false;
    };
    let viewport = area(rng, 24, 16);
    let chart = area(rng, 8, 8);
    let max_ticks = rng.index(41);

    add_ticks(
        sum,
        &axis.tick_generator().generate_ticks(min, max, max_ticks),
        |value| axis.transform_value(value, viewport),
    );
    for _ in 0..4 {
        let at = rng.int(-5, 130);
        sum.f32(axis.inverse_transform(at, viewport).to_f32());
    }
    sum.u32(axis.required_space());

    axis.draw_grid_lines(viewport, chart, frame).is_ok() && axis.draw(viewport, frame).is_ok()
}

/// An axis with a random tick count and style.
pub fn build_axis<T: AxisValue>(
    rng: &mut Rng,
    min: T,
    max: T,
    orientation: AxisOrientation,
    position: AxisPosition,
) -> Option<LinearAxis<T, Rgb565>> {
    let mut builder = LinearAxisBuilder::new(orientation, position)
        .range(min, max)
        .style(axis_style(rng))
        // Limited to 2..=20 by the library.
        .tick_count(rng.index(24))
        .show_line(!rng.one_in(8))
        .show_ticks(!rng.one_in(8))
        .show_labels(!rng.one_in(8))
        .show_grid(rng.flag());
    if rng.flag() {
        builder = builder.with_minor_ticks(rng.index(12));
    }
    builder.build().ok()
}

fn axis_style(rng: &mut Rng) -> AxisStyle<Rgb565> {
    let style = match rng.index(4) {
        0 => AxisStyle::new(),
        1 => AxisStyle::minimal(),
        2 => AxisStyle::professional(),
        _ => AxisStyle::new()
            .with_axis_line(line_style(rng))
            .with_major_ticks(TickStyle::new(rng.pick(&COLORS), rng.uint(0, 9)))
            .with_minor_ticks(TickStyle::new(rng.pick(&COLORS), rng.uint(0, 5)))
            .with_grid_lines(line_style(rng)),
    };
    style.with_label_offset(rng.uint(0, 14))
}

fn add_ticks<T: AxisValue>(sum: &mut Sum, ticks: &[Tick<T>], position: impl Fn(T) -> i32) {
    sum.usize(ticks.len());
    for tick in ticks {
        sum.f32(tick.value.to_f32());
        sum.i32(position(tick.value));
        sum.bool(tick.is_major);
        sum.bool(tick.label.is_some());
        sum.text(tick.label.as_deref().unwrap_or(""));
        sum.text(&tick.value.format());
    }
}

/// Ticks of a logarithmic axis from 0.01 or more up to 30 million.
pub fn ticks_log(rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    let min = rng.ratio(1, 1_000, 100);
    let max = min * rng.int(2, 3_000_000) as f32;
    let generator = match rng.index(3) {
        0 => LogTickGenerator::new(),
        1 => LogTickGenerator::with_base(2.0),
        _ => LogTickGenerator::with_base(rng.ratio(15, 160, 10)),
    };
    let max_ticks = rng.index(41);
    add_ticks(sum, &generator.generate_ticks(min, max, max_ticks), |_| 0);
    true
}

/// `calculate_nice_range`, with the ticks of an axis over the result.
///
/// The inputs are those for which every backend gives a range around the data;
/// README.md explains the limits. `false` if the range does not contain it.
pub fn nice_range(rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    let (min, max, ticks) = nice_range_input(rng);
    let config = RangeCalculationConfig::default().with_target_tick_count(ticks);
    let (low, high) = calculate_nice_range(min, max, config);
    sum.f32(low);
    sum.f32(high);
    let axis = LinearAxis::<f32, Rgb565>::new(
        low,
        high,
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    let viewport = Rectangle::new(
        embedded_graphics::geometry::Point::zero(),
        embedded_graphics::geometry::Size::new(128, 64),
    );
    add_ticks(
        sum,
        &axis.tick_generator().generate_ticks(low, high, 32),
        |value| axis.transform_value(value, viewport),
    );
    low <= min && max <= high
}

/// Data limits and a tick count for [`nice_range`].
///
/// The rough step is kept between 1 and 10, where the backends without floating
/// point use the right decade, and the data ends 0.6 to 0.9 of a step after a
/// tick, where rounding the tick count to the nearest and up are the same.
fn nice_range_input(rng: &mut Rng) -> (f32, f32, usize) {
    // Rough steps in ]1, 2[ give a step of 2, those in ]2, 5[ one of 5 and
    // those in ]5, 10[ one of 10.
    let ticks = rng.int(4, 12);
    let step = rng.pick(&[2, 5, 10]);
    let previous = step / 2;
    // Tenths of a step from the lower limit to the end of the data.
    let least = 10 * ticks * previous / step + 1;
    let steps = loop {
        let whole = rng.int(least / 10, ticks - 1);
        let tenths = 10 * whole + rng.int(6, 9);
        if tenths > least {
            break tenths;
        }
    };
    let width = (steps * step) as f32 / 10.0;
    if rng.flag() {
        // Data near zero: the range starts at 0.
        let min = width * rng.ratio(0, 25, 100);
        (min, width, ticks as usize)
    } else {
        // Negative data: the range starts at 1.1 times the minimum.
        let min = rng.ratio(-200, -1, 10);
        (min, min * 1.1 + width, ticks as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The known fault of `calculate_nice_range` without floating point cuts the
    /// upper end of the data. No generated input may meet it.
    #[test]
    fn nice_ranges_contain_the_data_on_every_backend() {
        for number in 0..5_000 {
            let input = nice_range_input(&mut Rng::new("nice_range", number));
            let (min, max, ticks) = input;
            assert!(min < max && ticks >= 4, "{input:?}");
            let mut sum = Sum::new();
            assert!(
                nice_range(
                    &mut Rng::new("nice_range", number),
                    &mut Frame::new(),
                    &mut sum
                ),
                "case {number}: {input:?}"
            );
        }
    }
}
