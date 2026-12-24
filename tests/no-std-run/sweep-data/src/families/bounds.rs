//! `data::bounds` and the bounds of a series.

use crate::input::Input;
use crate::sum::Sum;
use embedded_charts::data::bounds::{calculate_multi_series_bounds, DataBounds};
use embedded_charts::data::Point2D;
use embedded_charts::error::ChartResult;

pub fn bounds(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    let first = input.series();
    let second = input.series();
    let both =
        calculate_multi_series_bounds::<Point2D, _, _>([first.iter(), second.iter()].into_iter());
    sum.result("both", both, |sum, b| sum.bounds("both", &b));
    let (a, b) = (input.value(), input.value());
    let given = DataBounds::new(a, b, 0.0, 1.0);
    sum.result("given", given, |sum, b| sum.bounds("given", &b));

    let mut bounds = first.bounds()?;
    sum.bounds("bounds", &bounds);
    sum.f32("width", bounds.width());
    sum.f32("height", bounds.height());
    sum.bounds("nice", &bounds.nice_bounds());
    // Not 0 %: that times an infinite width is NaN.
    let percent = input.pick(&[0.5, 5.0, 10.0, 150.0]);
    sum.bounds("padded", &bounds.with_padding(percent));
    for p in second.iter() {
        sum.int("contains", u64::from(bounds.contains(&p)));
        if input.chance(4) {
            bounds.expand_to_include(&p);
        }
    }
    sum.bounds("expanded", &bounds);
    sum.bounds("nice", &bounds.nice_bounds());
    Ok(())
}
