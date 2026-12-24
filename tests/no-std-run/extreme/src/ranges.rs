//! Axis ranges, ticks, scales and axes with every pair of extreme ends.

use crate::{
    data::add_bounds,
    frame::Frame,
    inputs::{self, FULL, INTEGERS, NUMBERS, VIEWPORTS},
    sum::Sum,
    Runner,
};
use core::fmt::{self, Write};
use embedded_charts::{
    axes::{
        range::{
            calculate_nice_range, calculate_nice_ranges_from_bounds,
            calculate_nice_ranges_separate_config, presets, RangeCalculationConfig,
        },
        scale::{AxisScale, AxisScaleType, ScaleConfig},
        ticks::{CustomTickGenerator, LinearTickGenerator, LogTickGenerator},
        traits::{Axis, AxisValue, TickGenerator},
        AxisOrientation, AxisPosition, LinearAxis,
    },
    data::bounds::DataBounds,
    error::ChartResult,
};
use embedded_graphics::{pixelcolor::Rgb565, primitives::Rectangle};

type Preset = (&'static str, fn() -> RangeCalculationConfig);
const PRESETS: [Preset; 5] = [
    ("standard", presets::standard),
    ("tight", presets::tight),
    ("loose", presets::loose),
    ("time_series", presets::time_series),
    ("percentage", presets::percentage),
];

const SCALES: [(&str, AxisScaleType); 4] = [
    ("linear", AxisScaleType::Linear),
    ("log10", AxisScaleType::Log10),
    ("ln", AxisScaleType::LogE),
    ("log2", AxisScaleType::LogBase(2.0)),
];

/// Largest tick counts to ask for. The last is the largest that a 32-bit
/// processor can pass.
const MAX_TICKS: [usize; 5] = [0, 1, 7, 32, u32::MAX as usize];

pub fn run<W: Write>(r: &mut Runner<W>) -> fmt::Result {
    for ((min, a), (max, b)) in inputs::ranges() {
        let bounds = DataBounds {
            min_x: a,
            max_x: b,
            min_y: b,
            max_y: a,
        };
        nice_ranges(r, format_args!("{min}..{max}"), (a, b), &bounds)?;
        r.case(format_args!("nice_bounds/{min}..{max}"), |_, sum| {
            add_bounds(sum, &bounds.nice_bounds());
            Ok(())
        })?;
        for (name, generator) in linear_generators() {
            r.case(format_args!("ticks/{name}/{min}..{max}"), |_, sum| {
                add_ticks(sum, &generator, a, b, |sum, v| sum.num(v));
                Ok(())
            })?;
        }
        for (name, generator) in [
            ("log", LogTickGenerator::new()),
            ("log_minor", LogTickGenerator::new().with_minor_ticks()),
            ("log2", LogTickGenerator::with_base(2.0)),
        ] {
            r.case(format_args!("ticks/{name}/{min}..{max}"), |_, sum| {
                add_ticks(sum, &generator, a, b, |sum, v| sum.num(v));
                Ok(())
            })?;
        }
        r.case(format_args!("ticks/custom/{min}..{max}"), |_, sum| {
            let mut generator = CustomTickGenerator::new();
            for (name, v) in NUMBERS {
                generator = generator.add_major_tick(v, name).add_minor_tick(v);
            }
            add_ticks(sum, &generator, a, b, |sum, v| sum.num(v));
            Ok(())
        })?;
        for (name, kind) in SCALES {
            r.case(format_args!("scale/{name}/{min}..{max}"), |_, sum| {
                use_scale(&AxisScale::new(kind, ScaleConfig::new(a, b))?, sum);
                Ok(())
            })?;
        }
        for (name, orientation, position) in SIDES {
            r.case(format_args!("axis/{name}/{min}..{max}"), |frame, sum| {
                let axis = axis(a, b, orientation, position);
                axis.draw(FULL, frame)?;
                for (_, v) in NUMBERS {
                    sum.int(axis.transform_value(v, FULL));
                }
                for c in INTEGERS {
                    sum.num(axis.inverse_transform(c, FULL));
                }
                Ok(())
            })?;
        }
    }
    for (name, v) in NUMBERS {
        r.case(format_args!("axis_value/{name}"), |_, sum| {
            sum.num(f32::nice_step(v));
            sum.int(i32::from_f32(v));
            sum.text(&AxisValue::format(&v));
            Ok(())
        })?;
        r.case(format_args!("scale/log_base={name}"), |_, sum| {
            let kind = AxisScaleType::LogBase(v);
            use_scale(&AxisScale::new(kind, ScaleConfig::new(1.0, 1000.0))?, sum);
            Ok(())
        })?;
        r.case(format_args!("ticks/log_base={name}"), |_, sum| {
            let generator = LogTickGenerator::with_base(v).with_minor_ticks();
            add_ticks(sum, &generator, 1.0, 1000.0, |sum, v| sum.num(v));
            Ok(())
        })?;
    }
    for a in INTEGERS {
        r.case(format_args!("axis_value/i32={a}"), |_, sum| {
            sum.int(i32::nice_step(a));
            sum.num(a.to_f32());
            sum.text(&AxisValue::format(&a));
            Ok(())
        })?;
        for b in INTEGERS {
            for (name, generator) in linear_generators() {
                r.case(format_args!("ticks/{name}/i32={a}..{b}"), |_, sum| {
                    add_ticks(sum, &generator, a, b, |sum, v| sum.int(v));
                    Ok(())
                })?;
            }
            for (name, orientation, position) in SIDES {
                r.case(format_args!("axis/{name}/i32={a}..{b}"), |frame, sum| {
                    let axis = axis(a, b, orientation, position);
                    axis.draw(FULL, frame)?;
                    for v in INTEGERS {
                        sum.int(axis.transform_value(v, FULL));
                        sum.int(axis.inverse_transform(v, FULL));
                    }
                    Ok(())
                })?;
            }
        }
    }
    for (view, viewport) in VIEWPORTS {
        for (name, orientation, position) in SIDES {
            r.case(format_args!("axis/{name}/view={view}"), |frame, sum| {
                view_axis(orientation, position, viewport, frame, sum)
            })?;
        }
    }
    Ok(())
}

/// Without a floating-point backend the upper limit can lie below the data. The
/// fault is known; README.md says why these cases are left out.
const NICE_RANGE_FAULT: bool = !cfg!(any(feature = "floating-point", feature = "libm-math"));

/// The nice-range functions, without the cases that meet the known fault.
fn nice_ranges<W: Write>(
    r: &mut Runner<W>,
    name: fmt::Arguments,
    (a, b): (f32, f32),
    bounds: &DataBounds<f32, f32>,
) -> fmt::Result {
    for (preset, config) in PRESETS {
        if NICE_RANGE_FAULT && a < b {
            break;
        }
        r.case(format_args!("nice_range/{preset}/{name}"), |_, sum| {
            let (lo, hi) = calculate_nice_range(a, b, config());
            sum.num(lo);
            sum.num(hi);
            Ok(())
        })?;
    }
    // One axis has the ends the other way round.
    if NICE_RANGE_FAULT && (a < b || b < a) {
        return Ok(());
    }
    r.case(format_args!("nice_range/bounds/{name}"), |_, sum| {
        let (tight, loose) = (presets::tight(), presets::loose());
        for (x, y) in [
            calculate_nice_ranges_from_bounds(bounds, tight),
            calculate_nice_ranges_separate_config(bounds, tight, loose),
        ] {
            for v in [x.0, x.1, y.0, y.1] {
                sum.num(v);
            }
        }
        Ok(())
    })
}

fn linear_generators() -> [(&'static str, LinearTickGenerator); 2] {
    [
        ("linear", LinearTickGenerator::new(5)),
        (
            "linear_minor",
            LinearTickGenerator::new(20).with_minor_ticks(4),
        ),
    ]
}

fn add_ticks<T: Copy, G: TickGenerator<T>>(
    sum: &mut Sum,
    generator: &G,
    min: T,
    max: T,
    add: fn(&mut Sum, T),
) {
    for count in MAX_TICKS {
        let ticks = generator.generate_ticks(min, max, count);
        sum.len(ticks.len());
        for tick in &ticks {
            add(sum, tick.value);
            sum.int(tick.is_major.into());
            sum.text(tick.label.as_deref().unwrap_or("-"));
        }
    }
}

fn use_scale(scale: &AxisScale, sum: &mut Sum) {
    for (_, v) in NUMBERS {
        sum.result(scale.transform(v));
        sum.result(scale.inverse(v));
        sum.text(&scale.format_value(v));
    }
    for count in MAX_TICKS {
        match scale.get_ticks(count) {
            Ok(ticks) => {
                sum.len(ticks.len());
                for v in ticks {
                    sum.num(v);
                }
            }
            Err(e) => sum.error(&e),
        }
    }
}

const SIDES: [(&str, AxisOrientation, AxisPosition); 2] = [
    ("bottom", AxisOrientation::Horizontal, AxisPosition::Bottom),
    ("left", AxisOrientation::Vertical, AxisPosition::Left),
];

/// Without the builder, which refuses most of these ranges.
fn axis<T: AxisValue>(
    min: T,
    max: T,
    orientation: AxisOrientation,
    position: AxisPosition,
) -> LinearAxis<T, Rgb565> {
    LinearAxis::new(min, max, orientation, position)
        .with_tick_generator(LinearTickGenerator::new(5).with_minor_ticks(2))
        .show_grid(true)
}

fn view_axis(
    orientation: AxisOrientation,
    position: AxisPosition,
    viewport: Rectangle,
    frame: &mut Frame,
    sum: &mut Sum,
) -> ChartResult<()> {
    let axis = axis(0.0, 10.0, orientation, position);
    axis.draw(viewport, frame)?;
    for v in [0.0, 5.0, 10.0] {
        let c = axis.transform_value(v, viewport);
        sum.int(c);
        sum.num(axis.inverse_transform(c, viewport));
    }
    Ok(())
}
