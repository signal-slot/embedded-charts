//! `axes::scale`.

use crate::input::Input;
use crate::sum::Sum;
use embedded_charts::axes::scale::{AxisScale, AxisScaleType, ScaleConfig};
use embedded_charts::error::ChartResult;

pub fn logarithmic(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    let near_one = f32::from_bits(1.0f32.to_bits() + 1 + input.below(1000));
    let any = input.positive();
    let kind = input.pick(&[
        AxisScaleType::Log10,
        AxisScaleType::Log10,
        AxisScaleType::LogE,
        AxisScaleType::LogBase(2.0),
        AxisScaleType::LogBase(0.5),
        AxisScaleType::LogBase(near_one),
        AxisScaleType::LogBase(any),
    ]);
    let ends = (input.positive(), input.positive());
    scale(input, sum, kind, ends, Input::positive)
}

pub fn linear(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    let ends = (input.value(), input.value());
    scale(input, sum, AxisScaleType::Linear, ends, Input::value)
}

fn scale(
    input: &mut Input,
    sum: &mut Sum,
    kind: AxisScaleType,
    (a, b): (f32, f32),
    value: fn(&mut Input) -> f32,
) -> ChartResult<()> {
    // One case in ten keeps the ends as they come, which may be an error.
    let (min, max) = if a <= b || input.chance(10) {
        (a, b)
    } else {
        (b, a)
    };
    let scale = AxisScale::new(kind, ScaleConfig::new(min, max))?;
    for x in [min, max, value(input), value(input), value(input), 1.0] {
        sum.result("transform", scale.transform(x), |sum, t| {
            sum.f32("transform", t)
        });
        sum.text("format", &scale.format_value(x));
    }
    let part = input.below(1025) as f32 / 1024.0;
    for part in [0.0, part, 0.5, 1.0] {
        sum.result("inverse", scale.inverse(part), |sum, x| {
            sum.f32("inverse", x)
        });
    }
    let count = input.index(20);
    for tick in scale.get_ticks(count)? {
        sum.f32("tick", tick);
        sum.text("format", &scale.format_value(tick));
    }
    Ok(())
}
