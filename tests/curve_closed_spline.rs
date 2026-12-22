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
    error::{ChartError, ChartResult},
    math::interpolation::{
        CurveInterpolator, InterpolationConfig, InterpolationIter, InterpolationType,
    },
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

// ------------------------------------------------------------------ closed

/// A ring with uneven sides; no two neighbours share a coordinate.
const RING: [(f32, f32); 6] = [
    (1.0, 0.0),
    (4.0, 0.5),
    (6.0, 3.0),
    (5.0, 6.0),
    (2.0, 5.0),
    (0.0, 2.0),
];

#[test]
fn closed_curve_ends_at_its_first_point() {
    for kind in KINDS {
        for n in 2..=RING.len() {
            let data = points(&RING[..n]);
            let config = InterpolationConfig::new(kind).with_closed(true);
            let curve = interpolate(&data, &config);
            assert_eq!(curve.len(), 8 * n + 1, "{kind:?}, {n} points");
            for (i, p) in data.iter().enumerate() {
                assert_eq!(curve[8 * i], *p, "{kind:?}, {n} points");
            }
            assert_eq!(curve[8 * n], data[0], "{kind:?}, {n} points");
        }
    }
}

#[test]
fn closed_curve_draws_the_closing_segment() {
    let data = points(&RING);
    for kind in KINDS {
        let open = InterpolationConfig::new(kind);
        let closed = open.clone().with_closed(true);
        assert!(
            draw(&open, &data).unwrap() != draw(&closed, &data).unwrap(),
            "{kind:?}"
        );
    }
}

/// A closed curve has no special point: starting the ring one point later
/// gives the same points, one segment later. So the join is as smooth as
/// every other point.
#[test]
fn closed_curve_does_not_depend_on_the_start_point() {
    let data = points(&RING);
    let mut rotated = data.clone();
    rotated.rotate_left(1);
    for kind in KINDS {
        let config = InterpolationConfig::new(kind).with_closed(true);
        let mut expected = interpolate(&data, &config);
        expected.pop();
        expected.rotate_left(8);
        let mut curve = interpolate(&rotated, &config);
        curve.pop();
        assert!(curve == expected, "{kind:?}");
    }
}

#[test]
fn closed_straight_data_stays_straight() {
    assert_straight(true, 0.5);
}

/// A ring whose last point repeats the first is not closed a second time.
#[test]
fn closed_curve_ignores_a_repeated_first_point() {
    let ring = points(&RING);
    let mut repeated = ring.clone();
    repeated.push(ring[0]);
    for kind in KINDS {
        let config = InterpolationConfig::new(kind).with_closed(true);
        assert!(
            interpolate(&repeated, &config) == interpolate(&ring, &config),
            "{kind:?}"
        );
    }
}

/// The closing segment counts for the limits: an error, not a cut curve.
#[test]
fn closed_curve_over_the_limit_is_memory_full() {
    let data: Vec<_> = (0..64)
        .map(|i| Point2D::new(i as f32, (i % 5) as f32))
        .collect();
    for kind in KINDS {
        let open = InterpolationConfig::new(kind);
        let closed = open.clone().with_closed(true);
        // 256 points in the chart: 31 * 8 + 1 fit, 32 * 8 + 1 do not.
        assert!(draw(&open, &data[..32]).is_ok(), "{kind:?}");
        assert!(draw(&closed, &data[..31]).is_ok(), "{kind:?}");
        assert_eq!(
            draw(&closed, &data[..32]).err(),
            Some(ChartError::MemoryFull),
            "{kind:?}"
        );
        // 512 points in the interpolator: 63 * 8 + 1 fit, 64 * 8 + 1 do not.
        assert!(CurveInterpolator::interpolate(&data, &open).is_ok());
        assert_eq!(
            CurveInterpolator::interpolate(&data, &closed).err(),
            Some(ChartError::MemoryFull),
            "{kind:?}"
        );
    }
}

/// `InterpolationIter` yields the points of `CurveInterpolator`, bit for bit.
#[test]
fn closed_iterator_matches_the_interpolator() {
    for kind in [
        InterpolationType::Linear,
        InterpolationType::CatmullRom,
        InterpolationType::Bezier,
    ] {
        for n in 2..=RING.len() {
            for tension in [0.0, 0.5, 1.0] {
                let data = points(&RING[..n]);
                let config = InterpolationConfig::new(kind)
                    .with_tension(tension)
                    .with_closed(true);
                let streamed: Vec<_> = InterpolationIter::new(&data, &config).unwrap().collect();
                assert_eq!(bits(&streamed), bits(&interpolate(&data, &config)));
            }
        }
    }
}

/// Open Linear and Bezier curves, as they were before `closed` was honoured
/// (FNV-1a over the bits). `catmull_rom_points_baseline.rs` pins Catmull-Rom.
#[test]
fn open_curves_are_unchanged() {
    for (kind, pin) in [
        (InterpolationType::Linear, LINEAR_PIN),
        (InterpolationType::Bezier, BEZIER_PIN),
    ] {
        let curve = interpolate(&points(&RING), &InterpolationConfig::new(kind));
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for (x, y) in bits(&curve) {
            for v in [x, y] {
                hash = (hash ^ u64::from(v)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        assert_eq!(hash, pin, "{kind:?}: {hash:#018x}");
    }
}

fn bits(curve: &[Point2D]) -> Vec<(u32, u32)> {
    curve
        .iter()
        .map(|p| (p.x.to_bits(), p.y.to_bits()))
        .collect()
}

const LINEAR_PIN: u64 = 0x3a50958b2973902d;
const BEZIER_PIN: u64 = 0x399898bffa699ba8;

// ----------------------------------------------------------------- tension

fn catmull_rom(tension: f32) -> InterpolationConfig {
    InterpolationConfig::new(InterpolationType::CatmullRom).with_tension(tension)
}

#[test]
fn tension_changes_catmull_rom() {
    let data = points(&RING);
    for closed in [false, true] {
        let [loose, default, tight] = [0.0, 0.5, 1.0].map(|t| {
            let config = catmull_rom(t).with_closed(closed);
            (interpolate(&data, &config), draw(&config, &data).unwrap())
        });
        assert!(loose.0 != default.0 && default.0 != tight.0 && loose.0 != tight.0);
        assert!(loose.1 != default.1 && default.1 != tight.1 && loose.1 != tight.1);
    }
}

/// The tangents are `(1 - tension) * (next - previous)`: twice the default at
/// 0.0, none at 1.0, so the tightest curve is the straight connection.
#[test]
fn tension_scales_the_catmull_rom_tangents() {
    let data = points(&[(0.0, 0.0), (1.0, 4.0), (3.0, 1.0), (4.0, 3.0)]);
    for tension in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let curve = interpolate(&data, &catmull_rom(tension));
        // Middle of the inner segment: (p1 + p2) / 2 + (m1 - m2) / 8
        let k = 1.0 - tension;
        let (m1, m2) = ((3.0 * k, k), (3.0 * k, -k));
        let expected = Point2D::new(2.0 + (m1.0 - m2.0) / 8.0, 2.5 + (m1.1 - m2.1) / 8.0);
        let p = curve[8 + 4];
        assert!(
            (p.x - expected.x).abs() < 1e-5 && (p.y - expected.y).abs() < 1e-5,
            "tension {tension}: {p:?}, expected {expected:?}"
        );
    }
    for (i, p) in interpolate(&data, &catmull_rom(1.0)).iter().enumerate() {
        let a = data[(i / 8).min(2)];
        let b = data[(i / 8).min(2) + 1];
        let cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        assert!(cross.abs() < 1e-4, "{p:?} is not between {a:?} and {b:?}");
    }
}

#[test]
fn straight_data_stays_straight_at_every_tension() {
    for tension in [0.0, 0.25, 1.0] {
        assert_straight(false, tension);
        assert_straight(true, tension);
    }
}

#[test]
fn tension_is_limited_and_only_used_where_documented() {
    let data = points(&RING);
    let at = |kind, tension, closed| {
        let config = InterpolationConfig::new(kind)
            .with_tension(tension)
            .with_closed(closed);
        interpolate(&data, &config)
    };
    let catmull = InterpolationType::CatmullRom;
    assert_eq!(at(catmull, -3.0, false), at(catmull, 0.0, false));
    assert_eq!(at(catmull, f32::NAN, false), at(catmull, 0.0, false));
    assert_eq!(at(catmull, f32::INFINITY, false), at(catmull, 1.0, false));
    for kind in [InterpolationType::Linear, InterpolationType::CubicSpline] {
        for closed in [false, true] {
            assert_eq!(at(kind, 0.0, closed), at(kind, 1.0, closed), "{kind:?}");
        }
    }
}
