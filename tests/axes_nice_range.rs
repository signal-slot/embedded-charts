//! `calculate_nice_range` gives the same limits with every math backend and
//! without one.

use embedded_charts::axes::range::{calculate_nice_range, presets, RangeCalculationConfig};

#[track_caller]
fn assert_range(data: (f32, f32), expected: (f32, f32)) {
    let got = calculate_nice_range(data.0, data.1, RangeCalculationConfig::default());
    let tolerance = (expected.1 - expected.0) * 1.0e-5;
    assert!(
        (got.0 - expected.0).abs() <= tolerance && (got.1 - expected.1).abs() <= tolerance,
        "{data:?} gives {got:?} instead of {expected:?}"
    );
}

#[test]
fn ordinary_ranges() {
    assert_range((8.0, 41.0), (0.0, 50.0));
    assert_range((520.0, 980.0), (400.0, 1000.0));
    assert_range((0.0, 1004.0), (0.0, 1500.0));
    assert_range((20.5, 25.5), (10.0, 30.0));
    assert_range((16_000.0, 82_000.0), (0.0, 100_000.0));
    assert_range((100_008.0, 100_041.0), (90_000.0, 105_000.0));
}

#[test]
fn ranges_below_one() {
    assert_range((0.0, 0.09), (0.0, 0.1));
    assert_range((0.0, 0.00095), (0.0, 0.001));
    assert_range((0.0008, 0.0041), (0.0, 0.005));
    assert_range((0.0, 1.0e-20), (0.0, 1.0e-20));
}

#[test]
fn huge_ranges() {
    assert_range((2.0e9, 9.0e9), (0.0, 1.0e10));
    assert_range((0.0, 1.0e20), (0.0, 1.0e20));
}

#[test]
fn negative_ranges_and_ranges_across_zero() {
    assert_range((-0.09, -0.01), (-0.099, 0.001));
    assert_range((-82_000.0, -16_000.0), (-90_200.0, -10_200.0));
    assert_range((-0.004, 0.009), (-0.0044, 0.0106));
    assert_range((-50_000.0, 50_000.0), (-55_000.0, 95_000.0));
    assert_range((-100.0, 0.0), (-110.0, 40.0));
}

#[test]
fn every_range_holds_its_data() {
    let configs = [
        RangeCalculationConfig::default(),
        presets::tight(),
        presets::loose(),
        presets::time_series(),
    ];
    let mut scale = 1.0e-6f32;
    while scale < 1.0e12 {
        for low in -20..20 {
            for width in 1..40 {
                let (min, max) = (low as f32 * scale, (low + width) as f32 * scale);
                for config in configs {
                    let (lo, hi) = calculate_nice_range(min, max, config);
                    // Room for the rounding of `lo + ticks * step`
                    let slack = (max - min) * 1.0e-5;
                    assert!(
                        lo <= min + slack && hi >= max - slack && lo < hi,
                        "{min}..{max} gives {lo}..{hi}"
                    );
                }
            }
        }
        scale *= 10.0;
    }
}

#[test]
fn non_finite_data_does_not_give_a_finite_range() {
    for (min, max) in [
        (0.0, f32::NAN),
        (f32::NAN, 10.0),
        (0.0, f32::INFINITY),
        (f32::NEG_INFINITY, 10.0),
    ] {
        let (lo, hi) = calculate_nice_range(min, max, RangeCalculationConfig::default());
        assert!(
            !(lo.is_finite() && hi.is_finite()),
            "{min}..{max} gives {lo}..{hi}"
        );
    }
}

#[test]
fn the_range_contains_a_maximum_just_above_a_tick() {
    let (lo, hi) = calculate_nice_range(8.0, 41.0, RangeCalculationConfig::default());
    assert!(lo <= 8.0 && hi >= 41.0, "8..41 gives {lo}..{hi}");
}
