//! Ticks and labels of axes whose step is not a whole number, on every maths
//! backend.

use embedded_charts::axes::{
    traits::{AxisValue, TickGenerator},
    AxisOrientation, AxisPosition, LinearAxis, LinearTickGenerator,
};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

fn labels(min: f32, max: f32, count: usize) -> Vec<String> {
    LinearTickGenerator::new(count)
        .generate_ticks(min, max, 32)
        .iter()
        .map(|t| t.label.as_ref().unwrap().to_string())
        .collect()
}

#[test]
fn nice_step_keeps_the_decade() {
    for (range, step) in [
        (0.3f32, 0.5f32),
        (0.03, 0.05),
        (0.2, 0.2),
        (0.1, 0.1),
        (0.75, 1.0),
        (0.0012, 0.002),
        (7.3, 10.0),
        (42.0, 50.0),
        (150.0, 200.0),
        (1.0e6, 1.0e6),
        (3.0e11, 5.0e11),
    ] {
        let got = f32::nice_step(range);
        assert!(
            (got - step).abs() <= step * 1.0e-6,
            "nice_step({range}) = {got}, expected {step}"
        );
    }
}

#[test]
fn format_shows_the_fraction_without_noise() {
    for (value, text) in [
        (0.5f32, "0.5"),
        (2.75, "2.75"),
        (-0.5, "-0.5"),
        (0.1 + 0.2, "0.3"),
        (0.700_000_05, "0.7"),
        (0.001, "0.001"),
        (99.995, "99.995"),
        (0.999_999_9, "1"),
        (-0.0, "0"),
        (0.0, "0"),
        (100.0, "100"),
        (1_000_060.0, "1000060"),
        (3.0e9, "3e9"),
        (2.5e-7, "2.5e-7"),
        (-1.0e-38, "-1e-38"),
    ] {
        assert_eq!(value.format().as_str(), text, "{value:?}");
    }
}

#[test]
fn labels_use_the_decimals_of_the_step() {
    assert_eq!(labels(0.0, 1.0, 5), ["0.0", "0.5", "1.0"]);
    assert_eq!(labels(0.1, 0.9, 5), ["0.2", "0.4", "0.6", "0.8"]);
    assert_eq!(labels(0.0, 3.0, 5), ["0", "1", "2", "3"]);
    assert_eq!(labels(0.0, 100.0, 5), ["0", "50", "100"]);
    assert_eq!(labels(-0.5, 0.5, 5), ["-0.5", "0.0", "0.5"]);
    assert_eq!(
        labels(1_000_000.0, 1_000_060.0, 5),
        ["1000000", "1000020", "1000040", "1000060"]
    );
    assert_eq!(
        labels(0.0, 0.2, 5),
        ["0.00", "0.05", "0.10", "0.15", "0.20"]
    );
    // Eleven ticks: adding up 0.1 gives 0.70000005 and loses the last tick
    assert_eq!(
        labels(0.0, 1.0, 11),
        ["0.0", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1.0"]
    );
}

/// Every range gets at least two ticks, inside the range, ascending, with
/// labels that differ and say the tick's value.
#[test]
fn labels_are_distinct_and_true() {
    for exponent in -6..=8 {
        for (a, b) in [
            (0.0f32, 1.0f32),
            (0.1, 0.9),
            (-0.5, 0.5),
            (0.0, 3.0),
            (2.0, 9.5),
            (-7.0, -1.0),
        ] {
            for count in [3, 5, 6, 10, 20] {
                let scale: f32 = format!("1e{exponent}").parse().unwrap();
                let (min, max) = (a * scale, b * scale);
                let ticks = LinearTickGenerator::new(count).generate_ticks(min, max, 32);
                let context = format!("{min}..{max} count {count}: {ticks:?}");
                assert!(ticks.len() >= 2 || count == 3, "{context}");
                for pair in ticks.windows(2) {
                    assert!(pair[0].value < pair[1].value, "{context}");
                    assert_ne!(pair[0].label, pair[1].label, "{context}");
                }
                for tick in &ticks {
                    assert!(tick.value >= min && tick.value <= max, "{context}");
                    let shown: f32 = tick.label.as_ref().unwrap().parse().unwrap();
                    assert!(
                        (shown - tick.value).abs() <= (max - min) * 1.0e-5,
                        "{context}"
                    );
                }
            }
        }
    }
}

/// Narrow ranges far from zero: the step is near or below the distance of
/// neighbouring `f32` values, and the number of a tick can exceed 2^24.
#[test]
fn narrow_ranges_far_from_zero_keep_their_ticks() {
    for (min, max, count, at_least) in [
        (1.0e8f32, 100_000_016.0f32, 5, 3),
        (1.0e8, 100_000_064.0, 20, 9),
        (-100_000_016.0, -1.0e8, 5, 3),
        (9.0e6, 9_000_002.0, 11, 2),
        (1.0e7, 10_000_003.0, 11, 2),
        (2.0e7, 20_000_004.0, 11, 2),
        (1.0e9, 1_000_000_100.0, 5, 2),
        (-1.0, -0.999_999, 20, 9),
    ] {
        let ticks = LinearTickGenerator::new(count).generate_ticks(min, max, 32);
        let context = format!("{min}..{max} count {count}: {ticks:?}");
        assert!(ticks.len() >= at_least, "{context}");
        for pair in ticks.windows(2) {
            assert!(pair[0].value < pair[1].value, "{context}");
            assert_ne!(pair[0].label, pair[1].label, "{context}");
        }
        for tick in &ticks {
            assert!(tick.value >= min && tick.value <= max, "{context}");
        }

        // Major and minor ticks together stay in ascending order
        let ticks = LinearTickGenerator::new(count)
            .with_minor_ticks(4)
            .generate_ticks(min, max, 32);
        for pair in ticks.windows(2) {
            assert!(pair[0].value <= pair[1].value, "{min}..{max}: {ticks:?}");
        }
    }
}

/// Integer axes never step by less than one.
#[test]
fn integer_axes_step_by_whole_numbers() {
    let values = |min: i32, max: i32, count| -> Vec<i32> {
        LinearTickGenerator::new(count)
            .generate_ticks(min, max, 32)
            .iter()
            .map(|t| t.value)
            .collect()
    };
    assert_eq!(values(0, 3, 5), [0, 1, 2, 3]);
    assert_eq!(values(0, 3, 20), [0, 1, 2, 3]);
    assert_eq!(values(0, 1, 5), [0, 1]);
    assert_eq!(values(0, 100, 5), [0, 50, 100]);
}

/// Minor ticks survive steps far below 1.
#[test]
fn minor_ticks_between_small_steps() {
    let ticks = LinearTickGenerator::new(5)
        .with_minor_ticks(4)
        .generate_ticks(0.0f32, 0.004, 32);
    assert_eq!(ticks.iter().filter(|t| t.is_major).count(), 5);
    assert_eq!(ticks.iter().filter(|t| !t.is_major).count(), 16);
}

/// The axis draws a mark for each tick, not only the axis line.
#[test]
fn fractional_axis_draws_its_ticks() {
    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    LinearAxis::new(
        0.1f32,
        0.9,
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    )
    .show_labels(false)
    .draw_axis_only(
        Rectangle::new(Point::zero(), Size::new(64, 40)),
        &mut display,
    )
    .unwrap();
    // Row 41 is below the axis line (row 39), inside the marks.
    let marks: Vec<i32> = (0..64)
        .filter(|&x| display.get_pixel(Point::new(x, 41)).is_some())
        .collect();
    assert_eq!(marks.len(), 4, "marks at {marks:?}");
}
