//! Tick positions at the edges of the number types: axes wider than
//! `f32::MAX`, steps far below 1, minor ticks on integer axes and `i32`
//! limits from 2^24 up, where `f32` no longer has every whole number.
//!
//! All of this is plain `f32` and integer arithmetic, so the results are the
//! same on every maths backend.

use embedded_charts::axes::{
    traits::{AxisValue, Tick, TickGenerator},
    LinearTickGenerator,
};

fn generator(count: usize, minor: usize) -> LinearTickGenerator {
    let generator = LinearTickGenerator::new(count);
    if minor > 0 {
        generator.with_minor_ticks(minor)
    } else {
        generator
    }
}

/// The ticks are finite, inside the limits and strictly increasing, and at
/// least two of them are major ticks.
#[track_caller]
fn assert_sound<T: AxisValue + core::fmt::Debug>(ticks: &[Tick<T>], min: T, max: T) {
    assert_inside(ticks, min, max);
    let majors = ticks.iter().filter(|tick| tick.is_major).count();
    assert!(majors >= 2, "{min:?}..{max:?}: {majors} major ticks");
}

/// The ticks are finite, inside the limits and strictly increasing.
#[track_caller]
fn assert_inside<T: AxisValue + core::fmt::Debug>(ticks: &[Tick<T>], min: T, max: T) {
    assert!(!ticks.is_empty(), "{min:?}..{max:?}: no tick");
    let values: Vec<T> = ticks.iter().map(|tick| tick.value).collect();
    for tick in ticks {
        assert!(tick.value.to_f32().is_finite(), "{values:?}");
        assert!(tick.value >= min && tick.value <= max, "{values:?}");
    }
    for pair in values.windows(2) {
        assert!(pair[0] < pair[1], "{min:?}..{max:?}: {values:?}");
    }
}

#[test]
fn an_axis_wider_than_f32_max_has_ticks() {
    for (min, max, count) in [
        (-2.0e38f32, 2.0e38f32, 5),
        (-3.0e38, 5.0e37, 2),
        (-3.0e38, 3.0e38, 2),
        (f32::MIN, f32::MAX, 2),
        (f32::MIN, f32::MAX, 20),
        (-1.0e38, f32::MAX, 3),
    ] {
        let ticks = generator(count, 0).generate_ticks(min, max, 32);
        assert_sound(&ticks, min, max);
    }
    // Round numbers, as on a narrower axis
    let ticks = generator(5, 0).generate_ticks(-3.0e38f32, 3.0e38, 32);
    let values: Vec<f32> = ticks.iter().map(|tick| tick.value).collect();
    assert_eq!(values.len(), 3);
    assert_eq!(values[1], 0.0);
    assert!((values[2] - 2.0e38).abs() <= 1.0e32 && values[0] == -values[2]);
}

#[test]
fn an_axis_with_a_step_below_1e_10_has_ticks() {
    for (min, max, count) in [
        (0.0f32, 3.0e-11f32, 2),
        (0.0, 1.0e-12, 5),
        (1.0e-20, 3.0e-20, 5),
        (-4.0e-30, 4.0e-30, 9),
        (0.0, 1.0e-37, 5),
        // Below 1e-38 every f32 is a multiple of about 1.4e-45
        (0.0, 1.0e-40, 5),
        (-3.0e-42, 6.0e-42, 4),
        (0.0, f32::from_bits(8), 20),
    ] {
        let ticks = generator(count, 0).generate_ticks(min, max, 32);
        assert_sound(&ticks, min, max);
    }
    let ticks = generator(5, 0).generate_ticks(0.0f32, 1.0e-12, 32);
    let values: Vec<f32> = ticks.iter().map(|tick| tick.value).collect();
    assert_eq!(values, [0.0, 5.0e-13, 1.0e-12]);
}

#[test]
fn minor_ticks_of_an_integer_axis_do_not_repeat() {
    // 0.4, 0.8, 1.2 and 1.6 were rounded to 0, 1, 1 and 2
    let ticks = generator(5, 4).generate_ticks(0, 8, 32);
    let shown: Vec<(i32, bool)> = ticks.iter().map(|t| (t.value, t.is_major)).collect();
    assert_eq!(
        shown,
        [
            (0, true),
            (1, false),
            (2, true),
            (3, false),
            (4, true),
            (5, false),
            (6, true),
            (7, false),
            (8, true)
        ]
    );

    // No whole number lies between 0 and 1
    let ticks = generator(2, 1).generate_ticks(0, 1, 32);
    let shown: Vec<(i32, bool)> = ticks.iter().map(|t| (t.value, t.is_major)).collect();
    assert_eq!(shown, [(0, true), (1, true)]);

    for (min, max) in [(0, 2), (0, 3), (-7, 7), (0, 10), (-3, 25), (0, 50), (1, 99)] {
        for count in 2..=12 {
            for minor in 1..=10 {
                let ticks = generator(count, minor).generate_ticks(min, max, 32);
                assert_sound(&ticks, min, max);
            }
        }
    }
}

#[test]
fn minor_ticks_stay_apart_where_f32_ends() {
    // Neighbouring f32 values are 4.8e-7 apart here, the minor step is less
    for (min, max, count, minor) in [
        (4.977f32, 4.977_002f32, 5, 1),
        (9.842_29, 9.842_292, 2, 2),
        (1000.0, 1000.001, 5, 4),
    ] {
        let ticks = generator(count, minor).generate_ticks(min, max, 32);
        assert_sound(&ticks, min, max);
    }
}

#[test]
fn integer_ticks_from_2_pow_24_stay_inside_the_limits() {
    for (min, max, count) in [
        (16_777_217, 16_777_227, 5),
        (-16_777_227, -16_777_217, 5),
        (100_000_001, 100_000_099, 5),
        (2_000_000_001, 2_000_000_999, 5),
    ] {
        for minor in [0, 3] {
            let ticks = generator(count, minor).generate_ticks(min, max, 32);
            assert_sound(&ticks, min, max);
        }
    }
    // f32 has only one multiple of 10 between these limits. The ticks were
    // 63682808, 63682820 and 63682832.
    let ticks = generator(2, 0).generate_ticks(63_682_810, 63_682_830, 32);
    assert_inside(&ticks, 63_682_810, 63_682_830);
}

#[test]
fn nice_step_at_the_ends_of_f32() {
    // 5e38 does not exist: the largest step is 2e38
    for range in [2.5e38f32, 3.0e38, f32::MAX] {
        let step = f32::nice_step(range);
        assert!(step.is_finite());
        assert!(
            (step - 2.0e38).abs() <= 1.0e32,
            "nice_step({range:e}) = {step:e}"
        );
    }
    // Below 1e-38 the step was always 1e-38
    for range in [
        6.0e-42f32,
        1.0e-39,
        3.0e-40,
        7.0e-44,
        f32::from_bits(3),
        f32::from_bits(1),
    ] {
        let step = f32::nice_step(range);
        assert!(
            step >= range && step <= range * 10.0,
            "nice_step({range:e}) = {step:e}"
        );
    }
    assert_eq!(f32::nice_step(f32::from_bits(1)), f32::from_bits(1));
}

#[test]
fn ordinary_axes_keep_their_ticks() {
    let values = |min: f32, max: f32, count: usize, minor: usize| -> Vec<(f32, bool)> {
        generator(count, minor)
            .generate_ticks(min, max, 32)
            .iter()
            .map(|tick| (tick.value, tick.is_major))
            .collect()
    };
    assert_eq!(
        values(0.0, 1.0, 6, 0),
        [0.0, 0.2, 0.4, 0.6, 0.8, 1.0].map(|value| (value, true))
    );
    assert_eq!(
        values(0.0, 100.0, 6, 1),
        [
            (0.0, true),
            (10.0, false),
            (20.0, true),
            (30.0, false),
            (40.0, true),
            (50.0, false),
            (60.0, true),
            (70.0, false),
            (80.0, true),
            (90.0, false),
            (100.0, true)
        ]
    );
    assert_eq!(
        values(-1.0, 1.0, 3, 3),
        [
            (-1.0, true),
            (-0.75, false),
            (-0.5, false),
            (-0.25, false),
            (0.0, true),
            (0.25, false),
            (0.5, false),
            (0.75, false),
            (1.0, true)
        ]
    );
    let ticks = generator(6, 0).generate_ticks(0, 100, 32);
    let whole: Vec<i32> = ticks.iter().map(|tick| tick.value).collect();
    assert_eq!(whole, [0, 20, 40, 60, 80, 100]);
    let ticks = generator(6, 1).generate_ticks(-50, 50, 32);
    let whole: Vec<(i32, bool)> = ticks.iter().map(|t| (t.value, t.is_major)).collect();
    assert_eq!(
        whole,
        [
            (-50, false),
            (-40, true),
            (-30, false),
            (-20, true),
            (-10, false),
            (0, true),
            (10, false),
            (20, true),
            (30, false),
            (40, true),
            (50, false)
        ]
    );
}
