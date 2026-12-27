//! `inverse` never leaves the limits of a scale, and a linear scale gives `max`
//! for 1.
//!
//! Run it with the maths of every backend:
//! `scripts/backend_outside_tests.sh axis_scale_inverse`.

use embedded_charts::axes::scale::{LinearScale, LogarithmicScale, ScaleConfig, ScaleTransform};

/// Reads 0 to 1 back and checks that no value is outside the limits and, with
/// `rising`, that none is below the one before.
fn check(scale: &dyn ScaleTransform, min: f32, max: f32, rising: bool) {
    let mut previous = min;
    for i in 0..=1000 {
        let value = scale.inverse(i as f32 / 1000.0).unwrap();
        assert!(
            (min..=max).contains(&value),
            "{min:e}..{max:e}: {value:e} at {i}/1000"
        );
        assert!(
            !rising || value >= previous,
            "{min:e}..{max:e}: falls at {i}/1000"
        );
        previous = value;
    }
}

#[test]
fn a_linear_scale_reads_back_values_inside_its_limits() {
    for (min, max) in [
        (-8.0, 0.1), // read 0.10000038 at 1
        (-2.0, 0.8), // read 0.79999995 at 1
        (-4.0, 0.4),
        (0.0, 100.0),
        (-3.0e38, 2.0e38),
        (f32::MIN, f32::MAX),
        (1.0, 1.000_000_1),
    ] {
        let scale = LinearScale::new(ScaleConfig::new(min, max)).unwrap();
        check(&scale, min, max, true);
        assert_eq!(scale.inverse(0.0), Ok(min));
        assert_eq!(scale.inverse(1.0), Ok(max));
    }
}

#[test]
fn a_logarithmic_scale_reads_back_values_inside_its_limits() {
    for (min, max, base) in [
        (1.0, 8.0, 2.0),
        (0.1, 1.0, 10.0),
        (1000.0, 1001.0, 10.0),
        (4.0, 6.0, 2.0),
        (1.0e-30, 1.0e30, 10.0),
    ] {
        let scale = LogarithmicScale::new(ScaleConfig::new(min, max), base).unwrap();
        // The approximate power of `floating-point` can fall by a little
        check(&scale, min, max, false);
    }
}

/// The logarithms of these limits are equal on some backends. `transform` is
/// linear then, and `inverse` must undo it.
#[test]
fn a_logarithmic_scale_a_few_steps_wide_reads_back_what_it_placed() {
    for min in [422.0f32, 1.314_790_2e37, 2.848_175e-37, 1.0e14] {
        for steps in [1, 2, 3] {
            let max = f32::from_bits(min.to_bits() + steps);
            for base in [2.0, 10.0, 70.0] {
                let scale = LogarithmicScale::new(ScaleConfig::new(min, max), base).unwrap();
                check(&scale, min, max, false);
            }
        }
    }
}

/// Only 1 itself gives `max`; values just below it do not jump there.
#[test]
fn a_linear_scale_is_even_up_to_its_end() {
    let scale = LinearScale::new(ScaleConfig::new(0.0, 100.0)).unwrap();
    for t in [0.999f32, 0.9995, 0.9999] {
        let value = scale.inverse(t).unwrap();
        assert!((value - t * 100.0).abs() < 1.0e-4, "{value} at {t}");
    }
}

/// With so large a base the logarithms of the limits are equal on every maths
/// backend: the scale is linear.
#[test]
fn a_logarithmic_scale_without_resolution_is_linear() {
    for start in [1.0e14f32, 2.848_175e-37] {
        let point = |steps| f32::from_bits(start.to_bits() + steps);
        let config = ScaleConfig::new(point(0), point(4));
        let scale = LogarithmicScale::new(config, f32::MAX).unwrap();
        for steps in 0..=4 {
            let t = steps as f32 / 4.0;
            assert_eq!(scale.transform(point(steps)), Ok(t));
            assert_eq!(scale.inverse(t), Ok(point(steps)));
        }
    }
}

/// On every backend, not only near the limits.
#[test]
fn a_logarithmic_scale_reads_back_powers() {
    let scale = LogarithmicScale::base10(ScaleConfig::new(1.0, 1.0e4)).unwrap();
    for (t, power) in [(0.25f32, 10.0f32), (0.5, 100.0), (0.75, 1000.0)] {
        let value = scale.inverse(t).unwrap();
        assert!((value / power - 1.0).abs() < 0.01, "{value} at {t}");
    }
}
