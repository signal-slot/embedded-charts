//! Bezier curves do not mix the units of x and y, a cubic spline with repeated
//! x values stays finite, `smooth_point` accepts a NaN factor, and `CurveChart`
//! uses the margins passed to `draw`.
//!
//! Interpolation is plain `f32` arithmetic and the chart is compared with
//! `LineChart`, so everything here holds for every math backend.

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
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        CurveChart, LineChart, MarkerShape, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::{ChartError, ChartResult},
    grid::{GridSpacing, GridSystem},
    math::interpolation::{
        CurveInterpolator, InterpolationConfig, InterpolationIter, InterpolationType,
        MAX_INTERPOLATED_POINTS,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const KINDS: [InterpolationType; 4] = [
    InterpolationType::Linear,
    InterpolationType::CubicSpline,
    InterpolationType::CatmullRom,
    InterpolationType::Bezier,
];
const TENSIONS: [f32; 5] = [0.0, 0.25, 0.5, 0.8, 1.0];
const SUBDIVISIONS: usize = 16;

/// Sorted by x: even and uneven spacing, peaks, steps and plateaus.
const SORTED: [&[(f32, f32)]; 6] = [
    &[(0.0, 0.0), (1.0, 100.0), (2.0, 0.0)],
    &[(0.0, 0.0), (1000.0, 1.0), (2000.0, 0.0)],
    &[(0.0, 5.0), (1.0, 9.0), (2.0, 9.0), (3.0, -4.0), (4.0, 1.0)],
    &[
        (-3.0, 1.0),
        (-2.9, 7.0),
        (4.0, 6.0),
        (90.0, 6.5),
        (91.0, 0.0),
    ],
    &[(0.0, 0.0), (1.0, 5.0), (1.0, 7.0), (2.0, 0.0)],
    &[
        (1e6, 3.0),
        (1000000.1, 9.0),
        (1000000.2, 1.0),
        (1000001.0, 2.0),
    ],
];

fn points(data: &[(f32, f32)]) -> Vec<Point2D> {
    data.iter().map(|&(x, y)| Point2D::new(x, y)).collect()
}

fn interpolate(data: &[Point2D], config: &InterpolationConfig) -> Vec<Point2D> {
    CurveInterpolator::interpolate(data, config)
        .unwrap()
        .to_vec()
}

fn bezier(tension: f32) -> InterpolationConfig {
    InterpolationConfig::new(InterpolationType::Bezier)
        .with_subdivisions(SUBDIVISIONS as u32)
        .with_tension(tension)
}

/// Every open and closed curve of the sorted shapes at every tension.
fn for_each_bezier(mut check: impl FnMut(&[Point2D], &InterpolationConfig, &[Point2D])) {
    for shape in SORTED {
        let data = points(shape);
        for tension in TENSIONS {
            for closed in [false, true] {
                let config = bezier(tension).with_closed(closed);
                check(&data, &config, &interpolate(&data, &config));
            }
        }
    }
}

// ------------------------------------------------------------------ Bezier

/// Scaling x or y of the data scales the curve in the same way. Powers of two
/// scale without rounding, so the points must be equal.
#[test]
fn bezier_scales_with_each_axis() {
    for_each_bezier(|data, config, curve| {
        for (sx, sy) in [
            (1024.0, 1.0),
            (1.0, 1024.0),
            (0.125, 64.0),
            (-2.0, 1.0),
            (1.0, -0.5),
        ] {
            let scale = |p: &Point2D| Point2D::new(p.x * sx, p.y * sy);
            let scaled: Vec<_> = data.iter().map(scale).collect();
            let expected: Vec<_> = curve.iter().map(scale).collect();
            assert!(
                interpolate(&scaled, config) == expected,
                "scale ({sx}, {sy}), {config:?}: {data:?}"
            );
        }
    });
}

/// x of an open curve through x-sorted points never runs backwards.
#[test]
fn bezier_keeps_the_x_order() {
    for_each_bezier(|data, config, curve| {
        if config.closed {
            return;
        }
        for w in curve.windows(2) {
            assert!(
                w[0].x <= w[1].x,
                "tension {}: {:?} before {:?} in {data:?}",
                config.tension,
                w[0],
                w[1]
            );
        }
    });
}

/// Each segment stays in the box of its two data points: no overshoot at all.
#[test]
fn bezier_segments_stay_between_their_points() {
    for_each_bezier(|data, config, curve| {
        let (_, all_but_last) = curve.split_last().unwrap();
        for (i, p) in all_but_last.iter().enumerate() {
            let segment = i / SUBDIVISIONS;
            let (a, b) = (data[segment], data[(segment + 1) % data.len()]);
            assert!(
                a.x.min(b.x) <= p.x
                    && p.x <= a.x.max(b.x)
                    && a.y.min(b.y) <= p.y
                    && p.y <= a.y.max(b.y),
                "tension {}: {p:?} is not between {a:?} and {b:?}",
                config.tension
            );
        }
    });
}

#[test]
fn bezier_passes_through_the_points() {
    for_each_bezier(|data, config, curve| {
        for (i, p) in data.iter().enumerate() {
            assert_eq!(curve[i * SUBDIVISIONS], *p, "{config:?}");
        }
    });
}

/// The two examples of the defect: x ran back to -2.5, y fell to -49.5.
#[test]
fn bezier_examples_are_symmetric_and_in_range() {
    for (data, top) in [(SORTED[0], 100.0), (SORTED[1], 1.0)] {
        let curve = interpolate(&points(data), &bezier(0.5));
        let end = data[2].0;
        for (p, q) in curve.iter().zip(curve.iter().rev()) {
            assert!((0.0..=top).contains(&p.y), "{p:?}");
            assert!((p.x + q.x - end).abs() <= end * 1e-6, "{p:?} and {q:?}");
            assert!((p.y - q.y).abs() <= top * 1e-6, "{p:?} and {q:?}");
        }
    }
}

/// Tension 0 is the straight connection; more tension bends the curve
/// further away from it. Data on a line stays there at every tension.
#[test]
fn bezier_tension_sets_the_bulge() {
    let data = points(SORTED[0]);
    let linear =
        InterpolationConfig::new(InterpolationType::Linear).with_subdivisions(SUBDIVISIONS as u32);
    let straight = interpolate(&data, &linear);
    assert_eq!(interpolate(&data, &bezier(0.0)), straight);

    let bulge = |tension| {
        let curve = interpolate(&data, &bezier(tension));
        let distances = curve.iter().zip(&straight).map(|(p, q)| (p.y - q.y).abs());
        distances.fold(0.0, f32::max)
    };
    for w in TENSIONS.windows(2) {
        assert!(bulge(w[0]) < bulge(w[1]), "{w:?}");
    }

    let line: Vec<_> = [-1.0f32, -0.75, 1.0, 1.125, 4.0, 4.5]
        .iter()
        .map(|&x| Point2D::new(x, 3.0 - 2.5 * x))
        .collect();
    for tension in TENSIONS {
        for p in interpolate(&line, &bezier(tension)) {
            assert!((p.y - (3.0 - 2.5 * p.x)).abs() <= 1e-5, "{p:?}");
        }
    }
}

// -------------------------------------------------------------- repeated x

/// Repeated x, or steps so small that a slope times the next step overflows:
/// every value is finite and the curve passes through the points.
#[test]
fn repeated_x_is_finite_and_passes_through_the_points() {
    let shapes: [&[(f32, f32)]; 7] = [
        &[(0.0, 0.0), (1.0, 5.0), (1.0, 7.0), (2.0, 0.0)],
        &[(1.0, 5.0), (1.0, 7.0), (2.0, 0.0)],
        &[(0.0, 0.0), (1.0, 5.0), (1.0, 7.0)],
        &[(0.0, 0.0), (1.0, 5.0), (1.0, 7.0), (1.0, 6.0), (2.0, 0.0)],
        &[(3.0, 1.0), (3.0, 2.0), (3.0, 1.0)],
        // The slope 1e37 is finite, 1e37 * 100 is not
        &[(0.0, 0.0), (1e-37, 1.0), (100.0, 1.0)],
        &[(-100.0, 1.0), (0.0, 1.0), (1e-37, 0.0)],
    ];
    for shape in shapes {
        let data = points(shape);
        for kind in KINDS {
            for closed in [false, true] {
                let config = InterpolationConfig::new(kind).with_closed(closed);
                let curve = interpolate(&data, &config);
                for p in &curve {
                    assert!(
                        p.x.is_finite() && p.y.is_finite(),
                        "{kind:?}, closed {closed}, {shape:?}: {p:?}"
                    );
                }
                for (i, p) in data.iter().enumerate() {
                    assert_eq!(curve[8 * i], *p, "{kind:?}, closed {closed}");
                }
            }
        }
    }
}

// --------------------------------------------------------------- smoothing

/// A NaN factor counts as 0, as a NaN tension does.
#[test]
fn smoothing_with_a_nan_factor_changes_nothing() {
    let data = points(&[(0.0, 0.0), (1.0, 10.0), (2.0, 0.0), (3.0, 4.0)]);
    for (i, p) in data.iter().enumerate() {
        assert_eq!(
            CurveInterpolator::smooth_point(&data, i, f32::NAN).unwrap(),
            *p
        );
    }
    let series = CurveInterpolator::smooth_series(&data, f32::NAN, 3).unwrap();
    assert_eq!(series.as_slice(), data.as_slice());
    // The limits are as before.
    let at = |factor| CurveInterpolator::smooth_point(&data, 1, factor).unwrap();
    assert_eq!(at(f32::INFINITY), at(1.0));
    assert_eq!(at(-1.0), data[1]);
}

// ----------------------------------------------------------------- margins

const W: u32 = 96;
const H: u32 = 80;

struct Fb(Vec<Option<Rgb565>>);

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if self.bounding_box().contains(p) {
                self.0[(p.y as u32 * W + p.x as u32) as usize] = Some(c);
            }
        }
        Ok(())
    }
}

fn draw<T>(chart: &T, data: &[Point2D], margins: Margins) -> ChartResult<Vec<Option<Rgb565>>>
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let mut series = StaticDataSeries::new();
    for p in data {
        series.push(*p).unwrap();
    }
    let config = ChartConfig {
        margins,
        ..ChartConfig::default()
    };
    let mut fb = Fb(vec![None; (W * H) as usize]);
    let viewport = Rectangle::new(Point::zero(), fb.size());
    chart.draw(&series, &config, viewport, &mut fb)?;
    Ok(fb.0)
}

fn axis(orientation: AxisOrientation, position: AxisPosition) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, 10.0, orientation, position)
}

fn grid() -> GridSystem<Rgb565> {
    GridSystem::builder()
        .horizontal_linear(GridSpacing::Pixels(12))
        .build()
}

const MARKER: MarkerStyle<Rgb565> = MarkerStyle {
    shape: MarkerShape::Square,
    size: 5,
    color: Rgb565::new(0, 63, 0),
    visible: true,
};

/// The passed margins place everything; the stored ones do not matter. The
/// reference is a line chart through the interpolated points that has the
/// passed margins stored as well.
#[test]
fn curve_chart_uses_the_passed_margins() {
    let passed = Margins::new(4, 9, 14, 21);
    let all = points(&[(1.0, 2.0), (3.0, 8.0), (5.0, 4.0), (9.0, 6.0)]);
    for data in [&all[..], &all[..1]] {
        for kind in KINDS {
            for (axes, with_grid) in [(false, false), (true, false), (false, true), (true, true)] {
                // Without markers: the line chart has them at every point.
                let mut line = LineChart::builder()
                    .line_color(Rgb565::RED)
                    .fill_area(Rgb565::BLUE)
                    .margins(passed);
                if axes {
                    line = line
                        .with_x_axis(axis(AxisOrientation::Horizontal, AxisPosition::Bottom))
                        .with_y_axis(axis(AxisOrientation::Vertical, AxisPosition::Left));
                }
                if with_grid {
                    line = line.with_grid(grid());
                }
                let config = InterpolationConfig::new(kind);
                let through = match data.len() {
                    1 => data.to_vec(),
                    _ => interpolate(data, &config),
                };
                let expected = draw(&line.build().unwrap(), &through, passed).unwrap();

                for stored in [Margins::default(), passed, Margins::new(20, 2, 3, 5)] {
                    let mut curve = CurveChart::builder()
                        .line_color(Rgb565::RED)
                        .fill_area(Rgb565::BLUE)
                        .interpolation_type(kind)
                        .margins(stored);
                    if axes {
                        curve = curve
                            .with_x_axis(axis(AxisOrientation::Horizontal, AxisPosition::Bottom))
                            .with_y_axis(axis(AxisOrientation::Vertical, AxisPosition::Left));
                    }
                    if with_grid {
                        curve = curve.with_grid(grid());
                    }
                    assert!(
                        draw(&curve.build().unwrap(), data, passed).unwrap() == expected,
                        "{kind:?}, {} points, axes {axes}, grid {with_grid}, stored {stored:?}",
                        data.len()
                    );
                }
            }
        }
    }
}

/// Markers of the first and last point are centred on the plot area's edges.
#[test]
fn markers_follow_the_passed_margins() {
    let data = points(&[(0.0, 0.0), (1.0, 1.0)]);
    let margins = Margins::new(10, 20, 30, 40);
    let chart = CurveChart::builder()
        .with_markers(MARKER)
        .margins(Margins::new(1, 2, 3, 4))
        .build()
        .unwrap();
    let fb = draw(&chart, &data, margins).unwrap();
    let marked = |x: u32, y: u32| fb[(y * W + x) as usize] == Some(MARKER.color);
    let (left, right) = (margins.left, W - 1 - margins.right);
    let (top, bottom) = (margins.top, H - 1 - margins.bottom);
    assert!(marked(left, bottom) && marked(right, top));
    // 5 px squares: nothing further out than 2 px.
    assert!(!marked(left - 3, bottom) && !marked(left, bottom + 3));
    assert!(!marked(right + 3, top) && !marked(right, top - 3));
}

// ------------------------------------------------------------------ limits

/// The documented limits: `segments * max(subdivisions, 1) + 1` points, 512
/// for the interpolator and 256 for the chart. Above them the result is
/// `MemoryFull` and nothing is drawn; the iterator has no limit.
#[test]
fn point_limits_are_as_documented() {
    let data: Vec<_> = (0..256)
        .map(|i| Point2D::new(i as f32, (i % 7) as f32))
        .collect();
    let limit = MAX_INTERPOLATED_POINTS;
    assert_eq!(limit, 512);
    for kind in KINDS {
        let config = InterpolationConfig::new(kind).with_subdivisions(7);
        // 73 segments give 512 points, 74 give 519.
        assert_eq!(interpolate(&data[..74], &config).len(), limit);
        assert_eq!(
            CurveInterpolator::interpolate(&data[..75], &config).err(),
            Some(ChartError::MemoryFull)
        );
        if kind != InterpolationType::CubicSpline {
            let iter = InterpolationIter::new(&data[..75], &config).unwrap();
            assert_eq!(iter.count(), 74 * 7 + 1);
        }

        let chart = |subdivisions| {
            let mut chart = CurveChart::<Rgb565>::new();
            chart.set_interpolation_config(
                InterpolationConfig::new(kind).with_subdivisions(subdivisions),
            );
            chart
        };
        let margins = Margins::default();
        // 51 * 5 + 1 = 256 and 255 * 1 + 1 = 256 fit.
        assert!(draw(&chart(5), &data[..52], margins).is_ok());
        assert!(draw(&chart(0), &data, margins).is_ok());
        assert_eq!(
            draw(&chart(5), &data[..53], margins).err(),
            Some(ChartError::MemoryFull)
        );

        // Nothing is drawn above the limit, not even the background.
        let mut series = StaticDataSeries::new();
        for p in &data[..53] {
            series.push(*p).unwrap();
        }
        let config = ChartConfig {
            background_color: Some(Rgb565::WHITE),
            ..ChartConfig::default()
        };
        let mut fb = Fb(vec![None; (W * H) as usize]);
        let viewport = Rectangle::new(Point::zero(), fb.size());
        assert!(chart(5).draw(&series, &config, viewport, &mut fb).is_err());
        assert!(fb.0.iter().all(Option::is_none));
    }
}
