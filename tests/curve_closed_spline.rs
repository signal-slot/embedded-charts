//! Shape of interpolated curves: straight data stays straight, `closed` joins
//! the last point to the first, and `tension` bends Catmull-Rom curves.
//!
//! Interpolation is plain `f32` arithmetic, so everything here holds for every
//! math backend.

#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig},
        CurveChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::ChartResult,
    math::interpolation::{CurveInterpolator, InterpolationConfig, InterpolationType},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const KINDS: [InterpolationType; 4] = [
    InterpolationType::Linear,
    InterpolationType::CubicSpline,
    InterpolationType::CatmullRom,
    InterpolationType::Bezier,
];

const EVEN: [f32; 5] = [0.0, 1.0, 2.0, 3.0, 4.0];
const UNEVEN: [f32; 6] = [-1.0, -0.75, 1.0, 1.125, 4.0, 4.5];

fn points(data: &[(f32, f32)]) -> Vec<Point2D> {
    data.iter().map(|&(x, y)| Point2D::new(x, y)).collect()
}

fn interpolate(data: &[Point2D], config: &InterpolationConfig) -> Vec<Point2D> {
    CurveInterpolator::interpolate(data, config)
        .unwrap()
        .to_vec()
}

/// Draw `data` as a 64x64 curve chart.
fn draw(config: &InterpolationConfig, data: &[Point2D]) -> ChartResult<Vec<bool>> {
    struct Fb(Vec<bool>);
    impl OriginDimensions for Fb {
        fn size(&self) -> Size {
            Size::new(64, 64)
        }
    }
    impl DrawTarget for Fb {
        type Color = Rgb565;
        type Error = core::convert::Infallible;
        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            for Pixel(p, _) in pixels {
                if (0..64).contains(&p.x) && (0..64).contains(&p.y) {
                    self.0[(p.y * 64 + p.x) as usize] = true;
                }
            }
            Ok(())
        }
    }

    let mut series = StaticDataSeries::<Point2D, 256>::new();
    for p in data {
        series.push(*p).unwrap();
    }
    let mut chart = CurveChart::<Rgb565>::new();
    chart.set_interpolation_config(config.clone());
    let mut fb = Fb(vec![false; 64 * 64]);
    let viewport = Rectangle::new(Point::zero(), fb.size());
    chart.draw(&series, &ChartConfig::default(), viewport, &mut fb)?;
    Ok(fb.0)
}

/// Every interpolated point of straight data is within 1e-4 of the line.
fn assert_straight(closed: bool, tension: f32) {
    for xs in [&EVEN[..], &UNEVEN[..]] {
        for (slope, offset) in [(1.0, 0.0), (-2.5, 3.0), (0.0, 5.0)] {
            let line = |x: f32| slope * x + offset;
            let data: Vec<_> = xs.iter().map(|&x| Point2D::new(x, line(x))).collect();
            for kind in KINDS {
                // Bezier bulges to the side by its tension.
                let tension = match kind {
                    InterpolationType::Bezier => 0.0,
                    _ => tension,
                };
                let config = InterpolationConfig::new(kind)
                    .with_tension(tension)
                    .with_closed(closed);
                for p in interpolate(&data, &config) {
                    assert!(
                        (p.y - line(p.x)).abs() <= 1e-4,
                        "{kind:?}, closed {closed}: {p:?} is not on y = {slope} x + {offset}"
                    );
                }
            }
        }
    }
}

// ------------------------------------------------------------ cubic spline

#[test]
fn straight_data_stays_straight() {
    assert_straight(false, 0.5);
}

#[test]
fn cubic_spline_draws_straight_data_like_linear() {
    let data = points(&[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0), (3.0, 3.0)]);
    let spline = InterpolationConfig::new(InterpolationType::CubicSpline);
    let linear = InterpolationConfig::new(InterpolationType::Linear);
    assert_eq!(interpolate(&data, &spline)[2], Point2D::new(0.25, 0.25));
    assert!(draw(&spline, &data).unwrap() == draw(&linear, &data).unwrap());
}

/// The three-point slope is exact for a parabola, however uneven the spacing.
#[test]
fn cubic_spline_follows_a_parabola_between_inner_points() {
    let data: Vec<_> = UNEVEN.iter().map(|&x| Point2D::new(x, x * x)).collect();
    let config = InterpolationConfig::new(InterpolationType::CubicSpline);
    let curve = interpolate(&data, &config);
    // The first and last segment use a one-sided slope.
    for p in &curve[8..=8 * (data.len() - 2)] {
        assert!((p.y - p.x * p.x).abs() <= 1e-4, "{p:?} is not on y = x^2");
    }
}

/// A neighbour at the same x does not count for the slope: no NaN, no
/// infinity, and a step stays between its two values.
#[test]
fn cubic_spline_with_repeated_x_is_finite() {
    let shapes: [&[(f32, f32)]; 7] = [
        &[(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (2.0, 0.0)],
        &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (2.0, 1.0)],
        &[(0.0, 0.0), (1.0, 1.0), (2.0, 0.0), (2.0, 1.0)],
        &[(1.0, 0.0), (1.0, 1.0), (1.0, 0.5), (1.0, 1.0)],
        &[(1.0, 1.0), (1.0, 1.0), (1.0, 1.0)],
        // So close together that the slope overflows
        &[(0.0, 0.0), (1e-40, 1.0), (1.0, 1.0)],
        // x turns back by the same distance
        &[(0.0, 0.0), (1.0, 0.5), (0.0, 1.0)],
    ];
    let config = InterpolationConfig::new(InterpolationType::CubicSpline);
    for shape in shapes {
        for p in interpolate(&points(shape), &config) {
            assert!(p.x.is_finite() && p.y.is_finite(), "{shape:?}: {p:?}");
            assert!((-0.2..=1.2).contains(&p.y), "{shape:?}: {p:?}");
        }
    }
}
