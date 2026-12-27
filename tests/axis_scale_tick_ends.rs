//! The ticks of a linear scale stay inside its limits, start at `min`, end at
//! `max`, and are spread over the whole range for every count.
//!
//! The arithmetic is plain `f32`, so the expected values hold for every maths
//! backend.

use embedded_charts::axes::scale::{
    AxisScale, AxisScaleType, CustomScale, LinearScale, ScaleConfig, ScaleTransform,
};

/// The largest number of ticks a scale can return.
const CAPACITY: usize = 16;

fn ticks(min: f32, max: f32, count: usize) -> Vec<f32> {
    let scale = LinearScale::new(ScaleConfig::new(min, max)).unwrap();
    scale.get_ticks(count).unwrap().to_vec()
}

#[track_caller]
fn assert_spans(min: f32, max: f32, count: usize) {
    let ticks = ticks(min, max, count);
    let case = format!("{min:e}..{max:e}, count {count}: {ticks:?}");
    assert_eq!(ticks.len(), count.min(CAPACITY), "{case}");
    assert_eq!(ticks[0], min, "{case}");
    assert_eq!(ticks[ticks.len() - 1], max, "{case}");
    assert!(ticks.iter().all(|t| (min..=max).contains(t)), "{case}");
    assert!(ticks.windows(2).all(|pair| pair[0] <= pair[1]), "{case}");
}

#[test]
fn rounding_does_not_put_the_last_tick_past_max() {
    assert_eq!(ticks(-0.09, 0.005, 2), [-0.09, 0.005]);
    assert_spans(-0.09, 0.005, 2);
}

#[test]
fn counts_above_the_capacity_reach_max() {
    let ticks_of_17 = ticks(3.0, 6.0, 17);
    assert_eq!(ticks_of_17.len(), CAPACITY);
    assert_eq!(ticks_of_17[CAPACITY - 1], 6.0);
    for (i, tick) in ticks_of_17.iter().enumerate() {
        let expected = 3.0 + i as f32 * 0.2;
        assert!((tick - expected).abs() < 1e-5, "tick {i} is {tick}");
    }

    for count in [17, 32, 1000, usize::MAX] {
        assert_eq!(ticks(3.0, 6.0, count), ticks(3.0, 6.0, CAPACITY), "{count}");
    }
}

#[test]
fn ordinary_counts_keep_their_ticks() {
    assert_eq!(ticks(0.0, 100.0, 2), [0.0, 100.0]);
    assert_eq!(ticks(0.0, 100.0, 5), [0.0, 25.0, 50.0, 75.0, 100.0]);
    assert_eq!(ticks(-10.0, 10.0, 5), [-10.0, -5.0, 0.0, 5.0, 10.0]);
    let sixteen: Vec<f32> = (0..16).map(|i| i as f32).collect();
    assert_eq!(ticks(0.0, 15.0, 16), sixteen);
    assert_eq!(ticks(0.0, 100.0, 1), [50.0]);
    assert!(ticks(0.0, 100.0, 0).is_empty());
}

#[test]
fn ticks_of_many_ranges_span_them() {
    for low in -100..100 {
        let min = low as f32 * 0.03;
        for width in [0.001, 0.095, 0.7, 3.0, 11.0, 1234.5] {
            for count in 2..=20 {
                assert_spans(min, min + width, count);
            }
        }
    }
}

#[test]
fn ticks_of_extreme_ranges_span_them() {
    // The smallest positive `f32`: the step of so narrow a range rounds up to it.
    let tiny = f32::from_bits(1);
    for (min, max) in [
        (0.0, 8.0 * tiny),
        (-8.0 * tiny, 0.0),
        (1.0, 1.0 + f32::EPSILON),
        (16_777_216.0, 16_777_220.0),
        (f32::MIN, f32::MAX),
        (-1.0e38, 3.0e38),
        (f32::MIN_POSITIVE, f32::MAX),
    ] {
        for count in 2..=20 {
            assert_spans(min, max, count);
        }
    }
}

#[test]
fn axis_and_custom_scales_have_the_same_ticks() {
    let config = ScaleConfig::new(3.0, 6.0);
    let axis = AxisScale::new(AxisScaleType::Linear, config).unwrap();
    let custom = CustomScale::new(config, Ok, Ok);
    let expected = ticks(3.0, 6.0, 17);
    assert_eq!(axis.get_ticks(17).unwrap().to_vec(), expected);
    assert_eq!(custom.get_ticks(17).unwrap().to_vec(), expected);
}
