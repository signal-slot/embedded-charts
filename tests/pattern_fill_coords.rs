//! `PatternFill` at any `i32` coordinate and any `u32` parameter, and the
//! gradients' colour at a NaN position.

use embedded_charts::style::{
    GradientDirection, LinearGradient, PatternFill, PatternType, RadialGradient,
};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

const FG: Rgb565 = Rgb565::RED;
const BG: Rgb565 = Rgb565::BLUE;

fn fill(pattern: PatternType) -> PatternFill<Rgb565> {
    PatternFill::new(FG, BG, pattern)
}

/// Every pattern type, `a` being the spacing or size and `b` the width or radius.
fn all_types(a: u32, b: u32) -> [PatternType; 6] {
    [
        PatternType::HorizontalLines {
            spacing: a,
            width: b,
        },
        PatternType::VerticalLines {
            spacing: a,
            width: b,
        },
        PatternType::DiagonalLines {
            spacing: a,
            width: b,
        },
        PatternType::Dots {
            spacing: a,
            radius: b,
        },
        PatternType::Checkerboard { size: a },
        PatternType::CrossHatch {
            spacing: a,
            width: b,
        },
    ]
}

/// The documented rule, computed in `i128` where nothing can overflow.
fn reference(pattern: PatternType, x: i32, y: i32) -> bool {
    let (x, y) = (i128::from(x), i128::from(y));
    let n = |v: u32| i128::from(v.max(1));
    match pattern {
        PatternType::HorizontalLines { spacing, width } => {
            y.rem_euclid(n(spacing)) < i128::from(width)
        }
        PatternType::VerticalLines { spacing, width } => {
            x.rem_euclid(n(spacing)) < i128::from(width)
        }
        PatternType::DiagonalLines { spacing, width } => {
            (x + y).rem_euclid(n(spacing)) < i128::from(width)
        }
        PatternType::Dots { spacing, radius } => {
            let s = n(spacing);
            let dx = x.rem_euclid(s) - s / 2;
            let dy = y.rem_euclid(s) - s / 2;
            dx * dx + dy * dy <= i128::from(radius) * i128::from(radius)
        }
        PatternType::Checkerboard { size } => {
            (x.div_euclid(n(size)) + y.div_euclid(n(size))).rem_euclid(2) == 0
        }
        PatternType::CrossHatch { spacing, width } => {
            x.rem_euclid(n(spacing)) < i128::from(width)
                || y.rem_euclid(n(spacing)) < i128::from(width)
        }
        _ => unreachable!("new pattern type: add it to the reference"),
    }
}

fn row<const N: usize>(pattern: PatternType, from: i32) -> [u8; N] {
    let fill = fill(pattern);
    core::array::from_fn(|i| {
        if fill.is_foreground(from + i as i32, 0) {
            b'#'
        } else {
            b'.'
        }
    })
}

#[test]
fn vertical_lines_are_regular_across_zero() {
    let pattern = PatternType::VerticalLines {
        spacing: 5,
        width: 2,
    };
    assert_eq!(&row::<20>(pattern, -10), b"##...##...##...##...");
}

#[test]
fn checkerboard_is_regular_across_zero() {
    let pattern = PatternType::Checkerboard { size: 3 };
    assert_eq!(&row::<18>(pattern, -9), b"...###...###...###");
}

#[test]
fn every_type_repeats_after_one_period_including_across_zero() {
    for (spacing, extent) in [(1, 1), (4, 1), (5, 2), (7, 3), (8, 8)] {
        for pattern in all_types(spacing, extent) {
            let fill = fill(pattern);
            // A checkerboard repeats after two squares, the others after one
            // spacing.
            let period = match pattern {
                PatternType::Checkerboard { size } => 2 * size as i32,
                _ => spacing as i32,
            };
            for y in -2 * period..=2 * period {
                for x in -2 * period..=2 * period {
                    let here = fill.color_at(x, y);
                    for (sx, sy) in [(period, 0), (0, period), (-period, -period)] {
                        assert_eq!(
                            here,
                            fill.color_at(x + sx, y + sy),
                            "{pattern:?} at ({x}, {y}) shifted by ({sx}, {sy})"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn zero_spacing_and_size_act_as_one() {
    for extent in [0, 1, 2] {
        for (zero, one) in all_types(0, extent).into_iter().zip(all_types(1, extent)) {
            for y in -3..=3 {
                for x in -3..=3 {
                    assert_eq!(
                        fill(zero).is_foreground(x, y),
                        fill(one).is_foreground(x, y),
                        "{zero:?} at ({x}, {y})"
                    );
                }
            }
        }
    }
}

#[test]
fn extreme_parameters_and_coordinates_do_not_panic() {
    let params = [0, u32::MAX];
    let coords = [i32::MIN, -1, 0, i32::MAX];
    for a in params {
        for b in params {
            for pattern in all_types(a, b) {
                let fill = fill(pattern);
                for x in coords {
                    for y in coords {
                        let expected = reference(pattern, x, y);
                        assert_eq!(
                            fill.is_foreground(x, y),
                            expected,
                            "{pattern:?} at ({x}, {y})"
                        );
                        let colour = if expected { FG } else { BG };
                        assert_eq!(fill.color_at(x, y), colour);
                    }
                }
            }
        }
    }
}

#[test]
fn matches_wide_integer_reference() {
    let params = [
        0,
        1,
        2,
        3,
        5,
        16,
        65_535,
        65_536,
        1 << 31,
        u32::MAX - 1,
        u32::MAX,
    ];
    let coords = [
        i32::MIN,
        i32::MIN + 1,
        -65_537,
        -17,
        -5,
        -2,
        -1,
        0,
        1,
        2,
        7,
        46_341,
        i32::MAX - 1,
        i32::MAX,
    ];
    for a in params {
        for b in params {
            for pattern in all_types(a, b) {
                let fill = fill(pattern);
                for x in coords {
                    for y in coords {
                        assert_eq!(
                            fill.is_foreground(x, y),
                            reference(pattern, x, y),
                            "{pattern:?} at ({x}, {y})"
                        );
                    }
                }
            }
        }
    }
}

/// Stops away from 0.0 and 1.0, so "first stop" differs from "position 0.0"
/// arithmetic.
const STOPS: [(f32, Rgb565); 3] = [
    (0.25, Rgb565::RED),
    (0.5, Rgb565::GREEN),
    (0.75, Rgb565::BLUE),
];

fn linear() -> LinearGradient<Rgb565, 4> {
    let mut gradient = LinearGradient::new(GradientDirection::Horizontal);
    for (position, color) in STOPS {
        gradient.add_stop(position, color).unwrap();
    }
    gradient
}

fn radial() -> RadialGradient<Rgb565, 4> {
    let mut gradient = RadialGradient::new(embedded_graphics::geometry::Point::new(50, 50));
    for (position, color) in STOPS {
        gradient.add_stop(position, color).unwrap();
    }
    gradient
}

#[test]
fn linear_color_at_nan_is_the_first_stop() {
    for nan in [f32::NAN, -f32::NAN] {
        assert_eq!(linear().color_at(nan), Some(Rgb565::RED));
    }
}

#[test]
fn radial_color_at_nan_is_the_first_stop() {
    for nan in [f32::NAN, -f32::NAN] {
        assert_eq!(radial().color_at_distance(nan), Some(Rgb565::RED));
    }
}

#[cfg(feature = "color-support")]
#[test]
fn linear_interpolated_color_at_nan_is_the_first_stop() {
    use embedded_charts::style::GradientInterpolation;
    assert_eq!(linear().interpolated_color_at(f32::NAN), Some(Rgb565::RED));
}

#[cfg(feature = "color-support")]
#[test]
fn radial_interpolated_color_at_nan_is_the_first_stop() {
    use embedded_charts::style::RadialGradientInterpolation;
    assert_eq!(
        radial().interpolated_color_at_distance(f32::NAN),
        Some(Rgb565::RED)
    );
}
