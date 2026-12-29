//! `RingBuffer::moving_average` stays between the smallest and the largest
//! value of its window.
//!
//! Nothing here depends on the math backend.

use embedded_charts::data::{Point2D, PointRingBuffer};

/// The average of the last `values.len()` of the pushed points; `x` and `y`
/// are given the same values. The buffer wraps around first.
fn average(values: &[f32]) -> Point2D {
    let mut buffer: PointRingBuffer<8> = PointRingBuffer::new();
    for _ in 0..11 {
        buffer.push(Point2D::new(-7.5, -7.5)).unwrap();
    }
    for &value in values {
        buffer.push(Point2D::new(value, value)).unwrap();
    }
    buffer.moving_average(values.len()).unwrap()
}

/// Both coordinates of the average of `values`.
fn mean(values: &[f32]) -> f32 {
    let got = average(values);
    assert_eq!(got.x.to_bits(), got.y.to_bits(), "{values:?}");
    got.x
}

#[test]
fn average_of_equal_times_is_that_time() {
    assert_eq!(mean(&[16_777_215.0; 5]), 16_777_215.0);
}

#[test]
fn average_of_seven_tenths_is_a_tenth() {
    assert_eq!(mean(&[0.1; 7]), 0.1);
}

#[test]
fn average_of_equal_values_is_that_value() {
    let values = [
        0.0,
        0.1,
        -0.7,
        1.0 / 3.0,
        16_777_215.0,
        -1.234_567e30,
        1.0e-45,
        // Subnormal, and large enough that a plain sum of them is rounded.
        1.175_494e-38,
        -7.0e-39,
        f32::MIN_POSITIVE,
        f32::MAX,
        f32::MIN,
    ];
    for value in values {
        for count in 1..=8 {
            assert_eq!(mean(&[value; 8][..count]), value, "{count} x {value:e}");
        }
    }
}

#[test]
fn late_sample_times_average_to_the_nearest_time() {
    // 15 samples, 1 s apart, after 90 days: `f32` steps are 0.5 s there, and
    // the sum of the samples is far above 2^24.
    let mut buffer: PointRingBuffer<16> = PointRingBuffer::new();
    let mut sum = 0.0f64;
    for k in 0..15 {
        let x = 7_776_001.0 + k as f32;
        sum += f64::from(x);
        buffer.push(Point2D::new(x, 0.0)).unwrap();
    }
    assert_eq!(buffer.moving_average(15).unwrap().x, (sum / 15.0) as f32);
}

#[test]
fn average_of_finite_values_near_the_limit_is_finite() {
    let max = f32::MAX;
    for (values, expected) in [
        (&[1.6e38, 2.0e38][..], 1.8e38),
        (&[-1.6e38, -2.0e38], -1.8e38),
        (&[0.0, 1.6e38, 2.0e38], 1.2e38),
        (&[max, max, -max, -max], 0.0),
        (&[-max, -max, max, max], 0.0),
        (&[max, -max], 0.0),
        (&[3.0e38, 3.0e38, -3.0e38], 1.0e38),
        // Two "no reading" markers among ordinary values.
        (&[max, 20.0, max, 21.0], max / 2.0),
    ] {
        let got = mean(values);
        assert!(
            (got - expected).abs() <= expected.abs() * 1.0e-6,
            "{values:?}: {got:e}"
        );
    }
}

#[test]
fn average_of_non_finite_values_is_unchanged() {
    const INF: f32 = f32::INFINITY;
    let max = f32::MAX;
    for (values, expected) in [
        (&[1.0, INF][..], INF),
        (&[INF, 1.0], INF),
        (&[-INF, -INF], -INF),
        (&[max, max, -INF], f32::NAN),
        (&[-max, -max, INF], f32::NAN),
        (&[INF, -INF], f32::NAN),
        (&[1.0, f32::NAN, 2.0], f32::NAN),
        (&[f32::NAN], f32::NAN),
        // A NaN whose bits are next to those of infinity.
        (&[INF, INF, INF, f32::from_bits(0x7F80_0001)], f32::NAN),
        (&[INF], INF),
    ] {
        let got = mean(values);
        assert!(
            got == expected || (got.is_nan() && expected.is_nan()),
            "{values:?}: {got}"
        );
    }
}

#[test]
fn coordinates_are_averaged_separately() {
    let mut buffer: PointRingBuffer<4> = PointRingBuffer::new();
    buffer.push(Point2D::new(f32::NAN, 1.0)).unwrap();
    buffer.push(Point2D::new(1.0, 2.0)).unwrap();
    let got = buffer.moving_average(2).unwrap();
    assert!(got.x.is_nan());
    assert_eq!(got.y, 1.5);
}

/// Small deterministic generator (xorshift32), so a failure is reproducible.
struct Rng(u32);

impl Rng {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

/// Windows of close values, of mixed signs and of very different sizes,
/// compared with an `f64` mean.
#[test]
fn average_lies_in_the_window_and_near_the_f64_mean() {
    let mut rng = Rng(1);
    for round in 0..20_000 {
        let base = [0.0, 0.1, -3.7, 1.0e6, 16_777_216.0, -2.5e20, 3.0e38][round % 7];
        let spread = [0.0, 1.0e-6, 1.0e-3, 1.0, 100.0][round % 5];
        let mut buffer: PointRingBuffer<64> = PointRingBuffer::new();
        let mut values = Vec::new();
        for _ in 0..rng.below(130) + 1 {
            let part = rng.below(2001) as f32 / 1000.0 - 1.0;
            let value = if base == 0.0 {
                part * spread
            } else {
                base + base * (part * spread * 0.001)
            };
            values.push(value);
            buffer.push(Point2D::new(value, -value)).unwrap();
        }
        let window = rng.below(70) as usize + 1;
        let values = &values[values.len() - window.min(buffer.len())..];
        let (min, max) = values
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        let exact = values.iter().map(|&v| f64::from(v)).sum::<f64>() / values.len() as f64;
        let size = f64::from(min.abs().max(max.abs()));
        // A few rounding steps of the largest value; less than a plain `f32`
        // sum of 64 values guarantees.
        let tolerance = size * 4.0 * f64::from(f32::EPSILON) + 1.0e-44;

        let got = buffer.moving_average(window).unwrap();
        for (got, min, max, exact) in [(got.x, min, max, exact), (got.y, -max, -min, -exact)] {
            assert!(min <= got && got <= max, "{got:e} outside {min:e}..{max:e}");
            assert!(
                (f64::from(got) - exact).abs() <= tolerance,
                "round {round}: {got:e}, f64 {exact:e}"
            );
        }
    }
}

/// With thousands of points the rounding errors of the sum are larger than the
/// distance of the mean from the end of the window.
#[test]
fn average_of_a_huge_window_lies_in_the_window() {
    const N: usize = 65_536;
    // Too large for the test thread's stack in a debug build.
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(|| {
            let mut buffer = Box::new(PointRingBuffer::<N>::new());
            let mut rng = Rng(12_345);
            for _ in 0..60 {
                let a = rng.below(1 << 24) as f32 / (1 << 23) as f32 + 0.001;
                let b = a + rng.below(1 << 24) as f32 / (1 << 24) as f32;
                buffer.clear();
                buffer.push(Point2D::new(a, -a)).unwrap();
                for _ in 1..N {
                    buffer.push(Point2D::new(b, -b)).unwrap();
                }
                let got = buffer.moving_average(N).unwrap();
                assert!(a <= got.x && got.x <= b, "{} outside {a}..{b}", got.x);
                assert!(-b <= got.y && got.y <= -a, "{} outside -{b}..-{a}", got.y);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

/// Values of one sign, close together: the result is the `f64` mean rounded to
/// `f32`, ties included, from the subnormals to the largest values.
#[test]
fn average_of_close_values_is_correctly_rounded() {
    let mut rng = Rng(7);
    for round in 0..40_000 {
        let exponent = [0, 1, 2, 3, 127, 150, 253, 254][round % 8];
        let fraction = [0, 0x007F_FFF8, rng.below(1 << 23)][round % 3];
        let base = ((exponent << 23) | fraction).min(f32::MAX.to_bits() - 999);
        let spread = [2, 8, 1000][round % 7 % 3];
        let sign = (rng.below(2)) << 31;
        let mut values = [0.0f32; 8];
        let values = &mut values[..rng.below(8) as usize + 1];
        for value in values.iter_mut() {
            *value = f32::from_bits(sign | (base + rng.below(spread)));
        }
        let exact = values.iter().map(|&v| f64::from(v)).sum::<f64>() / values.len() as f64;
        assert_eq!(
            mean(values).to_bits(),
            (exact as f32).to_bits(),
            "{values:?}"
        );
    }
}

/// The same with hundreds and thousands of values, whose sum needs more than
/// 32 bits: all with one exponent, or around a power of two.
#[test]
fn average_of_many_close_values_is_correctly_rounded() {
    let mut rng = Rng(11);
    let mut buffer: PointRingBuffer<3000> = PointRingBuffer::new();
    for round in 0..200 {
        let count = [511, 512, 513, 514, 1024, 3000][round % 6];
        let base = [0x3F80_0000, 0x3FFF_0000, 0x4048_0000, 0x7EFF_FFF0][round % 4];
        let spread = [3, 0x1_0000, 0x7F_FFFF][round % 3].min(0x7F7F_FFFF - base);
        let mut sum = 0.0f64;
        for _ in 0..count {
            let value = f32::from_bits(base + rng.below(spread));
            sum += f64::from(value);
            buffer.push(Point2D::new(value, -value)).unwrap();
        }
        let expected = (sum / count as f64) as f32;
        let got = buffer.moving_average(count).unwrap();
        assert_eq!(got.x.to_bits(), expected.to_bits(), "round {round}");
        assert_eq!(got.y.to_bits(), (-expected).to_bits(), "round {round}");
    }
}
