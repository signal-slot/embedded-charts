//! An animated line and stacked areas in 16 KiB of RAM, with public API only.
//!
//! The three rules that make it fit:
//! 1. the series are in statics, each written once, in place, by [`init`];
//! 2. an animation step is `from.interpolate_into(to, t, frame)`, which only
//!    borrows; `ChartAnimator::value_at` returns a whole series by value;
//! 3. `LineChart` draws the result. `AnimatedLineChart` holds one more series,
//!    and a `StackedData<Point2D, 256>` alone is larger than 16 KiB.

use core::mem::MaybeUninit;

use embedded_charts::animation::{EasingFunction, Interpolatable};
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::traits::{Chart, ChartBuilder};
use embedded_charts::chart::LineChart;
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_graphics::pixelcolor::BinaryColor;

use crate::{value, Frame, VIEWPORT};

/// The capacity is not a choice: `LineChart` draws only 256-point series.
pub type Series = StaticDataSeries<Point2D, 256>;

/// Points per layer of the stacked areas.
const POINTS: usize = 64;
/// Layers of the stacked areas.
const LAYERS: usize = 3;

/// Makes an empty series in place.
///
/// `inline(never)` keeps whatever stack this needs out of the caller's frame,
/// which stays allocated while the charts are drawn.
#[inline(never)]
pub fn init(slot: &mut MaybeUninit<Series>) -> &mut Series {
    slot.write(Series::new())
}

/// Fills the two states of the line animation.
#[inline(never)]
pub fn fill_states(from: &mut Series, to: &mut Series) -> bool {
    from.clear();
    to.clear();
    (0..256).all(|i| {
        let x = i as f32;
        from.push(Point2D::new(x, value(0, i))).is_ok()
            && to.push(Point2D::new(x, value(2, i))).is_ok()
    })
}

/// Draws one frame of a line animation; `progress` runs from 0.0 to 1.0.
#[inline(never)]
pub fn animated_line(
    from: &Series,
    to: &Series,
    progress: f32,
    frame: &mut Series,
    display: &mut Frame,
) -> bool {
    let t = EasingFunction::EaseOut.apply(progress);
    from.interpolate_into(to, t, frame) && draw_line(frame, display)
}

#[inline(never)]
fn draw_line(series: &Series, display: &mut Frame) -> bool {
    let Ok(chart) = LineChart::builder().line_color(BinaryColor::On).build() else {
        return false;
    };
    chart
        .draw(series, chart.config(), VIEWPORT, display)
        .is_ok()
}

/// Draws stacked areas with a single series as working memory.
///
/// Each layer is a filled line chart of the running total up to that layer. The
/// highest total is drawn first and the lower ones cover it, so what remains
/// visible of each is its own layer. All share one fixed y axis; without it
/// every chart would scale to its own data and the layers would not line up.
#[inline(never)]
pub fn stacked_areas(total: &mut Series, display: &mut Frame) -> bool {
    let sum = |layers: usize, i: usize| (0..layers).fold(0.0, |s, l| s + value(l, i));
    let max = (0..POINTS).fold(0.0f32, |m, i| m.max(sum(LAYERS, i)));
    for layer in (0..LAYERS).rev() {
        total.clear();
        for i in 0..POINTS {
            if total
                .push(Point2D::new(i as f32, sum(layer + 1, i)))
                .is_err()
            {
                return false;
            }
        }
        let fill = if layer % 2 == 0 {
            BinaryColor::On
        } else {
            BinaryColor::Off
        };
        if !draw_area(total, max, fill, display) {
            return false;
        }
    }
    true
}

#[inline(never)]
fn draw_area(total: &Series, max: f32, fill: BinaryColor, display: &mut Frame) -> bool {
    let axis = LinearAxis::new(0.0, max, AxisOrientation::Vertical, AxisPosition::Left)
        .show_line(false)
        .show_ticks(false)
        .show_labels(false);
    let Ok(chart) = LineChart::builder()
        .line_color(BinaryColor::On)
        .fill_area(fill)
        .with_y_axis(axis)
        .build()
    else {
        return false;
    };
    chart.draw(total, chart.config(), VIEWPORT, display).is_ok()
}
