//! Cases that do not fit 16 KiB, to measure what they need and what the patches
//! save. How they are written is the point: do not take them as examples.

use core::hint::black_box;
use core::mem::MaybeUninit;

use embedded_charts::animation::{ChartAnimator, EasingFunction};
use embedded_charts::chart::traits::{Chart, ChartBuilder};
use embedded_charts::chart::LineChart;
use embedded_charts::chart::{AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData};
use embedded_charts::data::Point2D;
use embedded_graphics::pixelcolor::{BinaryColor, Rgb565, RgbColor};

use crate::example::{fill_states, Series};
use crate::{value, Frame, VIEWPORT};

/// 17,052 bytes on a 32-bit processor, however few layers and points are used.
pub type Stack = StackedData<Point2D, 256>;

/// Initialises a static without a copy on the stack.
#[inline(never)]
pub fn init_write(slot: &mut MaybeUninit<Stack>) -> &mut Stack {
    slot.write(Stack::new())
}

/// The same with `Option::insert`. Nothing obliges the compiler to build the
/// value in the static; see "The initialisation trap" in README.md.
#[inline(never)]
pub fn init_insert(slot: &mut Option<Stack>) -> &mut Stack {
    slot.insert(Stack::new())
}

/// The trap: a value that is filled before it goes into the static is a full
/// copy on the stack.
#[inline(never)]
pub fn insert_filled(slot: &mut Option<Stack>) -> bool {
    let mut stack = Stack::new();
    fill_stack(&mut stack, 16) && slot.insert(stack).layer_count() == 3
}

/// Adds three layers; `layer` is working memory for one of them.
#[inline(never)]
pub fn fill_stack(stack: &mut Stack, points: usize) -> bool {
    [Rgb565::WHITE, Rgb565::BLACK, Rgb565::WHITE]
        .into_iter()
        .enumerate()
        .all(|(l, color)| {
            let mut layer = Series::new();
            (0..points).all(|i| layer.push(Point2D::new(i as f32, value(l, i))).is_ok())
                && stack.add_layer(layer, "layer", color).is_ok()
        })
}

/// The library's stacked bars; the caller holds the data.
#[inline(never)]
pub fn stacked_bars(stack: &Stack, display: &mut Frame) -> bool {
    let Ok(chart) = AnimatedStackedBarChart::<BinaryColor>::builder().build() else {
        return false;
    };
    chart.draw(stack, chart.config(), VIEWPORT, display).is_ok()
}

/// The library's stacked lines; the caller holds the data.
#[inline(never)]
pub fn stacked_lines(stack: &Stack, display: &mut Frame) -> bool {
    let Ok(chart) = AnimatedStackedLineChart::<BinaryColor>::builder().build() else {
        return false;
    };
    chart.draw(stack, chart.config(), VIEWPORT, display).is_ok()
}

/// Stacked bars with all data on the stack.
#[inline(never)]
pub fn stacked_bars_on_stack(display: &mut Frame) -> bool {
    let mut stack = Stack::new();
    fill_stack(&mut stack, 16) && stacked_bars(&stack, display)
}

/// A series animation with the animator and the result on the stack.
#[inline(never)]
pub fn series_value_at(display: &mut Frame) -> bool {
    let (mut from, mut to) = (Series::new(), Series::new());
    if !fill_states(&mut from, &mut to) {
        return false;
    }
    let animator = ChartAnimator::new(from, to, EasingFunction::EaseOut);
    let Some(series) = animator.value_at(black_box(40)) else {
        return false;
    };
    display.note(series.as_slice().iter().map(|p| p.y));
    true
}

/// The same, and the result drawn as a line chart.
#[inline(never)]
pub fn line_value_at(display: &mut Frame) -> bool {
    let (mut from, mut to) = (Series::new(), Series::new());
    if !fill_states(&mut from, &mut to) {
        return false;
    }
    let animator = ChartAnimator::new(from, to, EasingFunction::EaseOut);
    let Some(series) = animator.value_at(black_box(40)) else {
        return false;
    };
    let Ok(chart) = LineChart::builder().line_color(BinaryColor::On).build() else {
        return false;
    };
    chart
        .draw(&series, chart.config(), VIEWPORT, display)
        .is_ok()
}

/// `value_at` of a stacked data animation; the caller holds the animator.
#[inline(never)]
pub fn stacked_value_at(animator: &ChartAnimator<Stack>, display: &mut Frame) -> bool {
    let Some(stack) = animator.value_at(black_box(40)) else {
        return false;
    };
    note_stack(&stack, display)
}

/// A plain clone of stacked data; the caller holds the original.
#[inline(never)]
pub fn stacked_clone(stack: &Stack, display: &mut Frame) -> bool {
    note_stack(&black_box(stack).clone(), display)
}

#[inline(never)]
fn note_stack(stack: &Stack, display: &mut Frame) -> bool {
    (0..stack.layer_count()).all(|l| match stack.layer(l) {
        Some(layer) => {
            display.note(layer.as_slice().iter().map(|p| p.y));
            true
        }
        None => false,
    })
}

/// The running totals of stacked data; the caller holds the data.
#[inline(never)]
pub fn cumulative(stack: &Stack, display: &mut Frame) -> bool {
    let Ok(layers) = stack.calculate_cumulative() else {
        return false;
    };
    for layer in &layers {
        display.note(layer.iter().copied());
    }
    true
}
