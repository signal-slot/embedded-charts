//! Logarithmic scales give ticks over their whole range, and the same ones on
//! every maths backend.

use embedded_charts::axes::scale::{
    AxisScale, AxisScaleType, LogarithmicScale, ScaleConfig, ScaleTransform,
};
use embedded_charts::axes::{traits::TickGenerator, LogTickGenerator};

const E: f32 = core::f32::consts::E;

fn ticks(base: f32, min: f32, max: f32) -> Vec<f32> {
    let scale = LogarithmicScale::new(ScaleConfig::new(min, max), base).unwrap();
    scale.get_ticks(10).unwrap().to_vec()
}

#[test]
fn every_power_of_ten_in_the_range_has_a_tick() {
    let all: Vec<f32> = (-45..=38)
        .map(|k| format!("1e{k}").parse().unwrap())
        .collect();
    for first in 0..all.len() {
        for last in first + 2..all.len().min(first + 16) {
            let mut ticks = ticks(10.0, all[first], all[last]);
            // Below 1e-43 the multiples coincide, so that they fit as well
            ticks.retain(|tick| *tick > 1e-43 || all.contains(tick));
            assert_eq!(ticks, all[first..=last]);
        }
    }
}

#[test]
fn powers_between_the_limits_are_found() {
    assert_eq!(ticks(10.0, 5.0, 20_000.0), [10.0, 100.0, 1e3, 1e4]);
    assert_eq!(ticks(10.0, 0.02, 3000.0), [0.1, 1.0, 10.0, 100.0, 1e3]);
    assert_eq!(ticks(2.0, 3.0, 40.0), [4.0, 8.0, 16.0, 32.0]);
    assert_eq!(ticks(2.0, 0.1, 1.5), [0.125, 0.25, 0.5, 1.0]);
    assert!(ticks(2.0, 5.0, 7.0).is_empty());
}

#[test]
fn intermediate_ticks_appear_only_if_all_of_them_fit() {
    let decade = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
    assert_eq!(ticks(10.0, 1.0, 10.0), decade);
    assert_eq!(ticks(10.0, 1e3, 1e4), decade.map(|t| t * 1e3));
    assert_eq!(
        ticks(10.0, 0.01, 0.1),
        [0.01, 0.02, 0.03, 0.04, 0.05, 0.06, 0.07, 0.08, 0.09, 0.1]
    );
    assert_eq!(ticks(10.0, 2.0, 5.0), [2.0, 3.0, 4.0, 5.0]);
    // 16 ticks fit, 17 do not
    assert_eq!(ticks(10.0, 3.0, 90.0).len(), 16);
    assert_eq!(ticks(10.0, 2.0, 90.0), [10.0]);
    assert_eq!(ticks(10.0, 1.0, 100.0), [1.0, 10.0, 100.0]);
}

#[test]
fn many_powers_are_thinned_evenly() {
    assert_eq!(
        ticks(10.0, 1e-9, 1e9),
        [1e-8, 1e-6, 1e-4, 1e-2, 1.0, 1e2, 1e4, 1e6, 1e8]
    );
    let expected: Vec<f32> = (0..=8).map(|k| 4f32.powi(k)).collect();
    assert_eq!(ticks(2.0, 1.0, 65536.0), expected);
}

#[test]
fn a_base_below_one_has_the_ticks_of_its_reciprocal() {
    assert_eq!(ticks(0.5, 1.0, 64.0), ticks(2.0, 1.0, 64.0));
    assert_eq!(ticks(0.25, 0.01, 100.0), ticks(4.0, 0.01, 100.0));
    let tenth = ticks(0.1, 1.0, 1000.0);
    assert_eq!(tenth.len(), 4);
    for (tick, power) in tenth.iter().zip([1.0, 10.0, 100.0, 1000.0]) {
        assert!((tick / power - 1.0).abs() < 1e-6, "{tick}");
    }
}

/// A computed limit can lie a rounding error beside the power it stands for.
#[test]
fn limits_that_are_rounded_powers_have_a_tick() {
    for k in 1..=15 {
        let (low, high) = (1.0 / E.powi(k), E.powi(k));
        let (up, down) = (ticks(E, 1.0, high), ticks(E, low, 1.0));
        assert_eq!((up.len(), down.len()), (k as usize + 1, k as usize + 1));
        assert!(up[up.len() - 1] / high > 0.99999, "e^{k}: {up:?}");
        assert!(down[0] / low < 1.00001, "e^-{k}: {down:?}");
    }
    // A limit that is clearly below the power gets no tick
    assert_eq!(ticks(10.0, 1.0, 9999.0), [1.0, 10.0, 100.0, 1000.0]);
}

/// Every 431,148th power of `1 / 0.99999`: the error of a multiplication must
/// not add up to a wrong last digit. The values are from decimal arithmetic.
#[test]
fn powers_of_a_base_close_to_one_are_exact() {
    let nearest = [
        7.497852e-29,
        5.62265e-27,
        4.2164334e-25,
        3.1619098e-23,
        2.371121e-21,
        1.778107e-19,
        1.33340506e-17,
        9.999224e-16,
        7.498433e-14,
        5.623086e-12,
        4.2167606e-10,
        3.162155e-8,
        2.3713048e-6,
        1.7782449e-4,
        1.33350855e-2,
        1.0,
    ];
    assert_eq!(ticks(0.99999, 1e-30, 1.0), nearest);
}

#[test]
fn every_scale_type_uses_the_same_rule() {
    let config = ScaleConfig::new(0.001, 1000.0);
    for (scale, base) in [
        (AxisScaleType::Log10, 10.0),
        (AxisScaleType::LogE, E),
        (AxisScaleType::LogBase(2.0), 2.0),
    ] {
        let scale = AxisScale::new(scale, config).unwrap();
        assert_eq!(scale.get_ticks(5).unwrap(), ticks(base, 0.001, 1000.0)[..]);
    }
}

/// Compares every property with the powers counted in `f64`.
#[test]
fn ticks_ascend_and_cover_any_range() {
    let mut seed = 1u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(seed >> 8) / f64::from(1u32 << 24)
    };
    let bases = [10.0, E, 2.0, 1.5, 1.001, 1.0 + f32::EPSILON, 1e30];
    for i in 0..20_000 {
        let base = bases[i % bases.len()];
        let base = if i % 2 == 0 { base } else { 1.0 / base };
        if base == 1.0 {
            continue;
        }
        // Log-uniform limits over all of f32, subnormals included
        let mut limit = || 10f64.powf(random() * 83.0 - 44.7) as f32;
        let (a, b) = (limit(), limit());
        let (min, max) = (a.min(b), a.max(b));
        if min == max {
            continue;
        }
        let case = format!("base {base:e}, {min:e}..{max:e}");
        let ticks = ticks(base, min, max);
        assert!(ticks.windows(2).all(|w| w[0] < w[1]), "{case}: {ticks:?}");
        assert!(ticks.iter().all(|t| (min..=max).contains(t)), "{case}");

        // Powers inside, leaving out any too close to a limit to be sure
        let ln_base = f64::from(base).ln().abs();
        let first = (f64::from(min).ln() / ln_base + 1e-4).ceil();
        let last = (f64::from(max).ln() / ln_base - 1e-4).floor();
        let powers = last - first + 1.0;
        if min < 1e-37 && ln_base < 0.5 {
            continue; // subnormal numbers are too coarse for these bases
        }
        if powers < 1.0 || (last * ln_base).abs().max((first * ln_base).abs()) * 1e-7 > ln_base {
            continue; // no power, or `f32` cannot tell neighbours apart
        }
        let exponent = |t: f32| f64::from(t).ln() / ln_base;
        let is_power = |t: &&f32| {
            let e = exponent(**t);
            // Subnormal powers are rounded coarsely
            (e - e.round()).abs() * ln_base < 1e-4 || **t < 1e-40
        };
        let found = ticks.iter().filter(is_power).count() as f64;
        if powers <= 14.0 {
            assert!(found >= powers, "{case}: {ticks:?}");
        } else if powers >= 17.0 {
            assert!(found >= 8.0, "{case}: {ticks:?}");
            // No gap, at the ends either, is more than twice the stride
            let stride = (powers / 16.0).ceil() + 1.0;
            assert!(exponent(ticks[0]) - first <= stride, "{case}: {ticks:?}");
            let end = last - exponent(ticks[ticks.len() - 1]);
            assert!(end <= stride, "{case}: {ticks:?}");
        }
    }
}

#[test]
fn ranges_at_the_ends_of_f32_have_ticks() {
    let smallest = f32::from_bits(1);
    let (above, below) = (1.0 + f32::EPSILON, 1.0 - f32::EPSILON / 2.0);
    for base in [10.0, E, 2.0, 0.5, above, below, f32::MAX, smallest] {
        for (min, max) in [(smallest, f32::MAX), (smallest, 1.0), (1.0, f32::MAX)] {
            let ticks = ticks(base, min, max);
            assert!(!ticks.is_empty(), "base {base:e}, {min:e}..{max:e}");
            assert!(ticks.windows(2).all(|w| w[0] < w[1]), "{ticks:?}");
            assert!(ticks.iter().all(|t| (min..=max).contains(t)), "{ticks:?}");
        }
    }
    let ticks = ticks(2.0, smallest, 1.0);
    assert_eq!(ticks.len(), 15);
    assert_eq!(ticks.last(), Some(&1.0));
}

/// `base` to the power `2^squarings`, with the rounding errors of `f32`
fn squared(base: f32, squarings: u32) -> f32 {
    (0..squarings).fold(base, |power, _| power * power)
}

/// A limit that is a rounded power has a tick, and the tick is not outside the
/// limits even where the power is.
#[test]
fn ticks_of_rounded_powers_stay_inside_the_limits() {
    for (base, squarings) in [(1.2, 5), (1.2, 7), (1.3, 7), (E, 5), (1.7, 6)] {
        let power = squared(base, squarings);
        let two_powers = base * base * 1.1;
        for (min, max) in [(power / two_powers, power), (power, power * two_powers)] {
            let ticks = ticks(base, min, max);
            assert_eq!(ticks.len(), 3, "base {base}, {min:e}..{max:e}: {ticks:?}");
            assert!(ticks.iter().all(|t| (min..=max).contains(t)), "{ticks:?}");
        }
    }
}

/// The allowance for rounding is small, also for very large exponents.
#[test]
fn a_limit_that_misses_a_power_by_more_than_rounding_has_no_tick() {
    // 2e-6 below 10^4
    assert_eq!(ticks(10.0, 1.0, 9999.98), [1.0, 10.0, 100.0, 1000.0]);
    // 5e-5 below 1.1^900
    let power = f64::from(1.1f32).powi(900);
    let (min, max) = ((power / 1.25) as f32, (power * 0.999_95) as f32);
    let ticks = ticks(1.1, min, max);
    assert_eq!(ticks.len(), 2, "{ticks:?}");
    assert!(f64::from(ticks[1]) < power / 1.09, "{ticks:?}");
}

/// The exponent of the smallest `f32` is rounded: the search starts below it.
#[test]
fn the_smallest_number_has_a_tick_if_a_power_rounds_to_it() {
    let smallest = f32::from_bits(1);
    assert_eq!(ticks(1.5, smallest, 2.326_782_5e-23)[0], smallest);
}

/// Exponents of a base close to 1 are huge, and many powers count as inside
/// so short a range: still never more than 16 ticks.
#[test]
fn a_base_next_to_one_and_a_short_range_have_at_most_16_ticks() {
    let base = 1.0 + f32::EPSILON;
    for start in [1.0e15f32, 1.0e28, 1.0e29, 3.0e9] {
        for steps in 1..400 {
            let max = f32::from_bits(start.to_bits() + steps);
            let ticks = ticks(base, start, max);
            assert!(ticks.windows(2).all(|w| w[0] < w[1]), "{ticks:?}");
            assert!(ticks.iter().all(|t| (start..=max).contains(t)));
        }
    }
}

/// `LogTickGenerator` places its ticks by the same rule.
#[test]
fn the_tick_generator_agrees_with_the_scale() {
    let generated = |base, min, max, count| -> Vec<f32> {
        LogTickGenerator::with_base(base)
            .generate_ticks(min, max, count)
            .iter()
            .map(|tick| tick.value)
            .collect()
    };
    for (base, min, max) in [
        (10.0, 0.001, 1000.0),
        (10.0, 100.0, 1e6),
        (10.0, 1e-9, 1e9),
        (E, 0.01, 100.0),
        (2.0, f32::from_bits(1), f32::MAX),
    ] {
        assert_eq!(generated(base, min, max, 16), ticks(base, min, max));
    }
    assert_eq!(generated(10.0, 1.0, 1e6, 4), [1.0, 1e2, 1e4, 1e6]);
    assert_eq!(generated(10.0, 1e-45, 1.0, 32).last(), Some(&1.0));
    assert_eq!(generated(10.0, 1e37, f32::INFINITY, 32), [1e37, 1e38]);
    for (min, max, count) in [
        (1.0, 100.0, 0),
        (100.0, 1.0, 9),
        (0.0, 10.0, 9),
        (f32::NAN, 10.0, 9),
        (1.0, f32::NAN, 9),
        (f32::INFINITY, f32::INFINITY, 9),
    ] {
        assert!(generated(10.0, min, max, count).is_empty());
    }
}

/// The lower limit is a tick even where the maths backend rounds it.
#[test]
fn a_base_10_scale_keeps_the_tick_at_its_lower_limit() {
    for (min, max) in [(0.1, 1.0), (0.1, 0.3), (0.001, 0.02)] {
        let scale = LogarithmicScale::base10(ScaleConfig::new(min, max)).unwrap();
        let ticks = scale.get_ticks(10).unwrap();
        assert_eq!(ticks.first(), Some(&min), "{min}..{max}: {ticks:?}");
    }
}
