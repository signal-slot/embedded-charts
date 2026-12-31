//! Gaps a mutation check found around the fixes of the legend border overflow
//! and of the sign of `f32::nice_step`.
//!
//! `nice_step` works in plain `f32` on every math backend, so the expected
//! steps are exact.

use embedded_charts::{
    axes::{
        ticks::LinearTickGenerator,
        traits::{AxisValue, TickGenerator},
    },
    legend::{
        traits::{Legend, LegendEntry, LegendRenderer, StandardLegendRenderer},
        types::StandardLegendEntry,
        LegendEntryType, LegendPosition, LegendStyle, StandardLegend,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// The `f32` that is `steps` steps closer to zero than `value`.
fn below(value: f32, steps: u32) -> f32 {
    f32::from_bits(value.to_bits() - steps)
}

#[track_caller]
fn assert_step(value: f32, step: f32) {
    let actual = f32::nice_step(value);
    assert_eq!(
        actual.to_bits(),
        step.to_bits(),
        "nice_step({value:e}) is {actual:e}, not {step:e}"
    );
}

/// Positive input rounds up to 1, 2, 5 or 10 times its power of ten; negative
/// input takes the power itself.
#[test]
fn negative_input_takes_the_power_of_ten_of_its_decade() {
    assert_step(73.0, 100.0);
    assert_step(-73.0, 10.0);
    assert_step(7.3, 10.0);
    assert_step(-7.3, 1.0);
    assert_step(0.03, 0.05);
    assert_step(-0.03, 0.01);
}

/// Up to 1e10 the powers of ten are exact in `f32`: one step below a power is
/// still in the decade under it.
#[test]
fn one_step_below_an_exact_power_is_in_the_lower_decade() {
    assert_step(-below(1e2, 1), 10.0);
    assert_step(-below(1e-10, 1), 1e-11);
    assert_step(-below(1e10, 1), 1e9);
}

/// Outside that range, a value just below a power counts as the power: it gets
/// the step positive input gets. `f32` rounds 10^-37 one step low, so there
/// the value is two steps below the literal.
#[test]
fn just_below_an_inexact_power_counts_as_the_power() {
    for value in [below(1e-37, 2), below(1e-11, 1), below(1e11, 1)] {
        assert_step(-value, f32::nice_step(value));
    }
    // Two steps below is in the lower decade
    assert_step(-below(1e11, 2), 1e10);
}

/// The first and last decades that need no, or cannot take, the next power.
#[test]
fn negative_steps_at_the_ends_of_f32() {
    assert_step(-below(1e-38, 1), 1e-39);
    assert_step(-3e38, f32::nice_step(1e38));
}

/// A value up to 0.01 % above 1, 2 or 5 times a power of ten keeps that step.
#[test]
fn the_step_rounds_up_past_the_tolerance() {
    assert_step(1.00005, 1.0);
    assert_step(1.0005, 2.0);
    assert_step(2.0001, 2.0);
    assert_step(2.001, 5.0);
    assert_step(5.0001, 5.0);
    assert_step(5.001, 10.0);
}

/// A step below 1 is the `f32` nearest to the decimal, which a product with
/// the inverse power of ten is not.
#[test]
fn a_step_below_one_is_the_nearest_f32() {
    assert_step(0.04, 0.05);
    assert_step(0.008, 0.01);
}

/// An axis value whose step of 1e17 becomes 9.99001e16, a number that is
/// 1e17 in `f32` when multiplied by 1.001.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Shortened(f32);

const SHORT_STEP: f32 = 9.99001e16;

impl core::fmt::Display for Shortened {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl AxisValue for Shortened {
    fn to_f32(self) -> f32 {
        self.0
    }

    fn from_f32(value: f32) -> Self {
        Shortened(if value == 1e17 { SHORT_STEP } else { value })
    }

    fn nice_step(range: Self) -> Self {
        Shortened(f32::nice_step(range.0))
    }

    fn format(&self) -> heapless::String<16> {
        self.0.format()
    }
}

/// The digits of the step come from the decade of 1e17, although `f32` rounds
/// that power one decade low. The labels are the multiples of the step, also
/// for a type that holds the step only roughly: its axis ends below 5.3e18, so
/// the step is 5e16.
#[test]
fn labels_take_the_decimals_from_the_decade_of_1e17() {
    fn labels<T: AxisValue>(min: T, max: T) -> Vec<String> {
        LinearTickGenerator::new(2)
            .generate_ticks(min, max, 32)
            .iter()
            .filter(|tick| tick.is_major)
            .filter_map(|tick| tick.label.as_ref().map(|label| label.to_string()))
            .collect()
    }
    assert_eq!(labels(5.2e18f32, 5.3e18), ["5.2e18", "5.3e18"]);
    assert_eq!(
        labels(Shortened(52.0 * SHORT_STEP), Shortened(53.0 * SHORT_STEP)),
        ["5.2e18", "5.25e18"]
    );
}

/// Records the areas of the solid fills.
struct Fills(Vec<Rectangle>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(64, 48)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, _: I) -> Result<(), ()> {
        panic!("the background and the border are solid fills");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), ()> {
        self.0.push(*area);
        Ok(())
    }
}

/// Two borders as wide as the viewport fill it with one fill, as two borders
/// as high as the viewport do.
#[test]
fn a_border_covering_the_width_is_one_fill() {
    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::TopLeft);
    let mut entry = StandardLegendEntry::new(
        "a",
        LegendEntryType::Bar {
            color: Rgb565::RED,
            border_color: None,
            border_width: 0,
        },
    )
    .unwrap();
    entry.set_visible(false);
    legend.add_entry(entry).unwrap();

    let mut style = LegendStyle::<Rgb565>::new();
    style.background.color = Some(Rgb565::WHITE);
    style.background.border_color = Some(Rgb565::BLACK);
    style.background.border_width = 10;
    legend.set_style(style);

    let viewport = Rectangle::new(Point::new(5, 3), Size::new(20, 40));
    let mut target = Fills(Vec::new());
    StandardLegendRenderer::new()
        .render(&legend, viewport, &mut target)
        .unwrap();
    assert_eq!(target.0, [viewport]);
}
