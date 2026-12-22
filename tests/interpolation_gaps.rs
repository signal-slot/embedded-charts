//! Tests for `embedded_charts::math::interpolation`.

use embedded_charts::data::Point2D;
use embedded_charts::math::interpolation::{
    CurveInterpolator, InterpolationConfig, InterpolationIter, InterpolationType,
};

/// The bits of both coordinates. Every NaN counts as the same value, because
/// its sign and payload are not specified.
fn bits(p: Point2D) -> (u32, u32) {
    let of = |v: f32| if v.is_nan() { f32::NAN } else { v }.to_bits();
    (of(p.x), of(p.y))
}

const NOT_FINITE: [f32; 3] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

/// Factors that are 0 after clamping.
const ZERO_FACTORS: [f32; 5] = [0.0, -0.0, -0.5, f32::MIN, f32::NEG_INFINITY];

/// Three points whose first and last carry `bad` in x, in y or in both.
fn bad_neighbours(bad: f32) -> [[Point2D; 3]; 6] {
    let mid = Point2D::new(1.0, 2.0);
    let good = Point2D::new(2.0, 0.0);
    [
        Point2D::new(bad, 0.0),
        Point2D::new(0.0, bad),
        Point2D::new(bad, bad),
    ]
    .map(|b| [[b, mid, good], [good, mid, b]])
    .concat()
    .try_into()
    .unwrap()
}

#[test]
fn factor_zero_leaves_point_unchanged_next_to_non_finite_neighbours() {
    for bad in NOT_FINITE {
        for points in bad_neighbours(bad) {
            for factor in ZERO_FACTORS {
                let got = CurveInterpolator::smooth_point(&points, 1, factor).unwrap();
                assert_eq!(
                    bits(got),
                    bits(points[1]),
                    "factor {factor}, points {points:?}"
                );
            }
        }
    }
}

#[test]
fn factor_zero_leaves_series_unchanged_next_to_non_finite_neighbours() {
    for bad in NOT_FINITE {
        for points in bad_neighbours(bad) {
            for factor in ZERO_FACTORS {
                let got = CurveInterpolator::smooth_series(&points, factor, 3).unwrap();
                assert!(
                    got.iter().copied().map(bits).eq(points.map(bits)),
                    "factor {factor}, points {points:?}, got {got:?}"
                );
            }
        }
    }
}

#[test]
fn factors_above_zero_match_the_weighted_average_bit_for_bit() {
    let values = [
        0.0,
        -0.0,
        1.0,
        -2.5,
        0.1,
        1.0e-45,
        1.0e7,
        f32::MAX,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    let factors = [
        1.0e-45,
        f32::EPSILON,
        0.1,
        0.25,
        0.5,
        0.9,
        1.0,
        7.0,
        f32::INFINITY,
    ];
    for a in values {
        for b in values {
            for c in values {
                let points = [Point2D::new(a, c), Point2D::new(b, a), Point2D::new(c, b)];
                for factor in factors {
                    let [prev, curr, next] = points;
                    let f = factor.clamp(0.0, 1.0);
                    let expected = Point2D::new(
                        curr.x * (1.0 - f) + (prev.x + next.x) * 0.5 * f,
                        curr.y * (1.0 - f) + (prev.y + next.y) * 0.5 * f,
                    );
                    let got = CurveInterpolator::smooth_point(&points, 1, factor).unwrap();
                    assert_eq!(
                        bits(got),
                        bits(expected),
                        "factor {factor}, points {points:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn smoothing_moves_a_point_towards_the_midpoint_of_its_neighbours() {
    let points = [(1.0, 3.0), (2.0, 11.0), (5.0, 5.0), (9.0, 1.0)].map(|(x, y)| Point2D::new(x, y));
    for (factor, expected) in [(1.0, (3.0, 4.0)), (0.25, (2.25, 9.25))] {
        let got = CurveInterpolator::smooth_point(&points, 1, factor).unwrap();
        assert_eq!((got.x, got.y), expected, "factor {factor}");
    }
}

#[test]
fn two_points_give_a_straight_line_for_every_method() {
    let points = [Point2D::new(0.0, 0.0), Point2D::new(8.0, 4.0)];
    for closed in [false, true] {
        let curve = |kind| {
            let config = InterpolationConfig::new(kind)
                .with_subdivisions(4)
                .with_closed(closed);
            CurveInterpolator::interpolate(&points, &config).unwrap()
        };
        let linear = curve(InterpolationType::Linear);
        for kind in [
            InterpolationType::CubicSpline,
            InterpolationType::CatmullRom,
            InterpolationType::Bezier,
        ] {
            assert_eq!(curve(kind), linear, "{kind:?}, closed {closed}");
        }
    }
}

#[test]
fn catmull_rom_iterator_yields_the_interpolated_points() {
    let points = [(0.0, 1.0), (2.0, 7.0), (5.0, 2.0)].map(|(x, y)| Point2D::new(x, y));
    for subdivisions in [1, 4, 16] {
        let config =
            InterpolationConfig::new(InterpolationType::CatmullRom).with_subdivisions(subdivisions);
        let expected = CurveInterpolator::interpolate(&points, &config).unwrap();
        let got = InterpolationIter::catmull_rom(&points, subdivisions).unwrap();
        assert!(
            got.map(bits).eq(expected.iter().copied().map(bits)),
            "subdivisions {subdivisions}"
        );
    }
}
