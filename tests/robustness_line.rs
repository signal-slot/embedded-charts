//! Robustness (no-panic) tests for the line chart.
#![cfg(feature = "line")]

mod robustness_support;

#[cfg(any(feature = "floating-point", feature = "libm-math"))]
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, Margins},
        LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use robustness_support::*;

/// Viewports of ordinary size that reach past `i32::MAX`.
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

fn draw_default(pts: &[Point2D], viewport: Rectangle) {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for p in pts {
        let _ = data.push(*p);
    }
    let c = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .margins(Margins::all(10))
        .build()
        .unwrap();
    let mut t = RecordingTarget::<Rgb565>::new();
    let _ = c.draw(&data, c.config(), viewport, &mut t);
}

/// `Margins::apply_to` overflowed `i32` for a viewport at the i32 limits.
#[test]
fn regression_viewport_at_i32_max_with_margins() {
    let pts = [Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0)];
    for (x, y) in [(i32::MAX, i32::MAX), (i32::MAX - 5, 0)] {
        draw_default(&pts, Rectangle::new(Point::new(x, y), Size::new(100, 100)));
    }
}

fn draw_with(
    pts: &[(f32, f32)],
    viewport: Rectangle,
    f: impl FnOnce(
        embedded_charts::chart::LineChartBuilder<Rgb565>,
    ) -> embedded_charts::chart::LineChartBuilder<Rgb565>,
) {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (x, y) in pts {
        let _ = data.push(Point2D::new(*x, *y));
    }
    let c = f(LineChart::builder().line_color(Rgb565::BLUE))
        .build()
        .unwrap();
    let mut t = RecordingTarget::<Rgb565>::new();
    let _ = c.draw(&data, c.config(), viewport, &mut t);
}

fn vp() -> Rectangle {
    Rectangle::new(Point::new(0, 0), Size::new(200, 100))
}

/// Strokes wider than embedded-graphics can square in `i32` overflowed
/// (the builder clamps to 10, but `LineChartStyle::line_width` is public).
#[test]
fn regression_huge_line_width() {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for p in [(0.0, 0.0), (1.0, 1.0), (2.0, 0.5)] {
        data.push(Point2D::new(p.0, p.1)).unwrap();
    }
    for w in [255, 1000, 46_341, u32::MAX] {
        let mut c = LineChart::<Rgb565>::builder().build().unwrap();
        let mut style = c.style().clone();
        style.line_width = w;
        c.set_style(style);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = c.draw(
            &data,
            c.config(),
            Rectangle::new(Point::zero(), Size::new(600, 400)),
            &mut t,
        );
    }
}

/// Marker sizes near `u32::MAX` overflowed the marker corner arithmetic.
#[test]
fn regression_huge_marker() {
    use embedded_charts::chart::{MarkerShape, MarkerStyle};
    for shape in [
        MarkerShape::Circle,
        MarkerShape::Square,
        MarkerShape::Diamond,
        MarkerShape::Triangle,
    ] {
        draw_with(&[(0.0, 0.0), (1.0, 1.0)], vp(), |b| {
            b.with_markers(MarkerStyle {
                shape,
                size: u32::MAX,
                color: Rgb565::RED,
                visible: true,
            })
        });
    }
}

/// Margins larger than the viewport left a zero-sized plot area whose
/// baseline was above its top (`clamp` with min > max).
#[test]
fn regression_area_fill_with_margins_larger_than_viewport() {
    for (w, h) in [(0, 0), (1, 1), (100, 15), (100, 20), (100, 21), (15, 100)] {
        draw_with(
            &[(0.0, 0.0), (1.0, 1.0), (2.0, 3.0)],
            Rectangle::new(Point::zero(), Size::new(w, h)),
            |b| b.fill_area(Rgb565::GREEN),
        );
    }
}

/// Non-finite and `f32::MAX` data put screen points at the `i32` limits, and
/// the area fill walked every column between them.
#[cfg(any(feature = "floating-point", feature = "libm-math"))]
#[test]
fn regression_extreme_data_area_fill() {
    let pts = [
        (f32::MIN, f32::MAX),
        (f32::MAX, f32::MIN),
        (f32::NAN, 1.0),
        (1.0, f32::INFINITY),
        (f32::NEG_INFINITY, 0.0),
    ];
    for smooth in [false, true] {
        for line_width in [1, 3] {
            draw_with(&pts, vp(), |b| {
                b.fill_area(Rgb565::GREEN)
                    .smooth(smooth)
                    .smooth_subdivisions(if smooth { u32::MAX } else { 4 })
                    .line_width(line_width)
            });
        }
        draw_with(&pts, vp(), |b| b.smooth(smooth).line_width(10));
        draw_with(&pts[..2], vp(), |b| b.smooth(smooth));
        // Fixed axes far from the data put points at the `i32` limits.
        draw_with(&[(1e30, 1e30), (-1e30, 5.0), (3.0, -1e30)], vp(), |b| {
            b.smooth(smooth)
                .with_x_axis(LinearAxis::new(
                    0.0,
                    10.0,
                    AxisOrientation::Horizontal,
                    AxisPosition::Bottom,
                ))
                .with_y_axis(LinearAxis::new(
                    0.0,
                    10.0,
                    AxisOrientation::Vertical,
                    AxisPosition::Left,
                ))
        });
    }
}

/// Under `fixed-point` (I16F16) the data range subtraction overflowed for a
/// range wider than about 65535.
#[test]
fn regression_wide_data_range() {
    draw_with(
        &[(-30_000.0, -30_000.0), (30_000.0, 30_000.0), (0.0, 1.0)],
        vp(),
        |b| b,
    );
    draw_with(&[(-1.0e9, -1.0e9), (1.0e9, 1.0e9)], vp(), |b| {
        b.fill_area(Rgb565::GREEN)
    });
}

/// A viewport far beyond any display draws nothing instead of overflowing.
#[test]
fn regression_enormous_viewport() {
    for vp in [
        Rectangle::new(
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
        ),
        Rectangle::new(Point::new(0, 0), Size::new(u32::MAX, 100)),
        Rectangle::new(Point::new(-1_000_000, 0), Size::new(2_000_000, 100)),
    ] {
        draw_with(&[(0.0, 0.0), (1.0, 1.0)], vp, |b| {
            b.fill_area(Rgb565::GREEN)
        });
    }
}

/// Property tests.
///
/// Intended exception to the "nothing outside the viewport" assertion: the
/// line chart does not clip, so a stroke or marker centred on the plot-area
/// edge extends past it; the check allows a slack of `MAX_STROKE` pixels and
/// is only made for ordinary finite data and viewports.
mod props {
    use super::robustness_support::*;
    use embedded_charts::{
        axes::{AxisOrientation, AxisPosition, LinearAxis},
        chart::{
            traits::{Chart, ChartBuilder, Margins},
            LineChart, MarkerShape, MarkerStyle,
        },
        data::{point::Point2D, series::StaticDataSeries},
        grid::{GridBuilder, GridSpacing},
    };
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
    use proptest::prelude::*;

    const MAX_STROKE: i32 = 40;

    fn series(pts: &[Point2D]) -> StaticDataSeries<Point2D, 256> {
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for p in pts {
            let _ = data.push(*p);
        }
        data
    }

    /// Build one of several line chart configurations.
    fn chart(kind: u8, width: u32, margins: Margins) -> LineChart<Rgb565> {
        let mut b = LineChart::builder()
            .line_color(Rgb565::BLUE)
            .line_width(width)
            .margins(margins);
        let marker = MarkerStyle {
            shape: MarkerShape::Circle,
            size: 6,
            color: Rgb565::RED,
            visible: true,
        };
        match kind % 7 {
            0 => {}
            1 => b = b.with_markers(marker),
            2 => b = b.fill_area(Rgb565::GREEN),
            3 => b = b.smooth(true).smooth_subdivisions(4),
            4 => {
                b = b
                    .smooth(true)
                    .smooth_subdivisions(u32::MAX)
                    .fill_area(Rgb565::GREEN)
                    .with_markers(MarkerStyle {
                        shape: MarkerShape::Triangle,
                        ..marker
                    })
            }
            5 => {
                b = b
                    .with_grid(
                        GridBuilder::new()
                            .horizontal_linear(GridSpacing::Pixels(20))
                            .vertical_linear(GridSpacing::Auto)
                            .build(),
                    )
                    .with_x_axis(LinearAxis::new(
                        0.0,
                        10.0,
                        AxisOrientation::Horizontal,
                        AxisPosition::Bottom,
                    ))
                    .with_y_axis(LinearAxis::new(
                        0.0,
                        10.0,
                        AxisOrientation::Vertical,
                        AxisPosition::Left,
                    ))
            }
            _ => {
                b = b
                    .with_title("t")
                    .background_color(Rgb565::WHITE)
                    .with_markers(MarkerStyle {
                        shape: MarkerShape::Diamond,
                        ..marker
                    })
            }
        }
        b.build().unwrap()
    }

    fn draw_one(
        pts: &[Point2D],
        viewport: Rectangle,
        kind: u8,
        width: u32,
        margins: Margins,
    ) -> RecordingTarget<Rgb565> {
        let data = series(pts);
        let c = chart(kind, width, margins);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = c.draw(&data, c.config(), viewport, &mut t);
        t
    }

    fn margins_strategy() -> impl Strategy<Value = Margins> {
        prop_oneof![
            Just(Margins::all(10)),
            Just(Margins::all(0)),
            Just(Margins::all(u32::MAX)),
            (any::<u32>(), any::<u32>(), any::<u32>(), any::<u32>())
                .prop_map(|(a, b, c, d)| Margins::new(a, b, c, d)),
        ]
    }

    fn width_strategy() -> impl Strategy<Value = u32> {
        prop_oneof![Just(0u32), Just(1), 1u32..8, Just(u32::MAX), any::<u32>()]
    }

    proptest! {
        #[test]
        fn adversarial_data_and_viewport(
            pts in series_of(0..20usize),
            viewport in adversarial_viewport(),
            kind in 0u8..7,
            width in width_strategy(),
            margins in margins_strategy(),
        ) {
            let _ = draw_one(&pts, viewport, kind, width, margins);
        }

        #[test]
        fn adversarial_data_normal_viewport(
            pts in series_of(0..20usize),
            viewport in normal_viewport(),
            kind in 0u8..7,
            width in 1u32..6,
        ) {
            let _ = draw_one(&pts, viewport, kind, width, Margins::all(10));
        }

        #[test]
        fn all_equal_values(
            pts in all_equal_series(1..10usize),
            viewport in adversarial_viewport(),
            kind in 0u8..7,
        ) {
            let _ = draw_one(&pts, viewport, kind, 1, Margins::all(10));
        }

        #[test]
        fn tiny_viewports(
            pts in series_of(0..10usize),
            x in -5i32..5, y in -5i32..5, w in 0u32..40, h in 0u32..40,
            kind in 0u8..7,
        ) {
            let vp = Rectangle::new(Point::new(x, y), Size::new(w, h));
            let _ = draw_one(&pts, vp, kind, 1, Margins::all(10));
        }

        #[test]
        fn full_capacity_series(
            pts in long_series_of(256..300usize),
            viewport in normal_viewport(),
            kind in 0u8..7,
        ) {
            let mut data = StaticDataSeries::<Point2D, 256>::new();
            for (i, p) in pts.iter().enumerate() {
                let r = data.push(*p);
                prop_assert_eq!(r.is_ok(), i < 256);
            }
            let c = chart(kind, 1, Margins::all(10));
            let mut t = RecordingTarget::<Rgb565>::new();
            let _ = c.draw(&data, c.config(), viewport, &mut t);
        }

        #[test]
        fn finite_data_stays_inside_viewport(
            pts in prop::collection::vec((-1.0e6f32..1.0e6, -1.0e6f32..1.0e6), 0..30usize),
            viewport in normal_viewport(),
            kind in 0u8..3,
        ) {
            let pts: Vec<Point2D> = pts.into_iter().map(|(x, y)| Point2D::new(x, y)).collect();
            let mut grown = viewport;
            grown.top_left -= Point::new(MAX_STROKE, MAX_STROKE);
            grown.size += Size::new(2 * MAX_STROKE as u32, 2 * MAX_STROKE as u32);
            let data = series(&pts);
            let c = chart(kind, 1, Margins::all(10));
            let mut t = RecordingTarget::<Rgb565>::with_allowed(grown);
            let _ = c.draw(&data, c.config(), viewport, &mut t);
            t.assert_inside();
        }
    }

    #[cfg(any(feature = "floating-point", feature = "libm-math"))]
    mod float_only {
        use super::*;

        #[test]
        fn extreme_values_do_not_panic() {
            let vp = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
            for kind in 0..7 {
                for pts in [
                    vec![
                        Point2D::new(f32::MIN, f32::MAX),
                        Point2D::new(f32::MAX, f32::MIN),
                    ],
                    vec![
                        Point2D::new(f32::NAN, 1.0),
                        Point2D::new(1.0, f32::INFINITY),
                    ],
                    vec![Point2D::new(f32::NEG_INFINITY, f32::NAN)],
                    vec![Point2D::new(1.0, 1.0), Point2D::new(1.0, 1.0)],
                ] {
                    let _ = draw_one(&pts, vp, kind, 1, Margins::all(10));
                }
            }
        }
    }

    /// Regression: `Margins::apply_to` overflowed `i32` for a viewport at the
    /// i32 limits.
    #[test]
    fn regression_viewport_at_i32_max_with_margins() {
        let vp = Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(100, 100));
        let pts = [Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0)];
        let _ = draw_one(&pts, vp, 0, 1, Margins::all(10));
    }
}

#[test]
fn clipping_target_line() {
    use embedded_charts::grid::{GridBuilder, GridSpacing};
    let plain = LineChart::builder()
        .background_color(Rgb565::BLACK)
        .with_title("T")
        .fill_area(Rgb565::BLUE)
        .smooth(true)
        .build()
        .unwrap();
    let grid = GridBuilder::new()
        .horizontal_linear(GridSpacing::Auto)
        .vertical_linear(GridSpacing::Pixels(20));
    let grid = LineChart::builder()
        .with_grid(grid.build())
        .build()
        .unwrap();
    for chart in [plain, grid] {
        assert_draws_clipped::<Rgb565>(CLIPPING_VIEWPORTS, |viewport, target| {
            let _ = chart.draw(&clipping_series(), chart.config(), viewport, target);
        });
    }
}

#[test]
fn clipping_target_line_past_limit() {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::chart::{MarkerShape, MarkerStyle};
    use embedded_charts::grid::{GridBuilder, GridSpacing};
    for background in [false, true] {
        let builder = || {
            let b = LineChart::builder().with_title("T");
            if background {
                b.background_color(Rgb565::BLACK)
            } else {
                b
            }
        };
        let marker = MarkerStyle {
            shape: MarkerShape::Circle,
            size: 6,
            color: Rgb565::RED,
            visible: true,
        };
        let grid = GridBuilder::new()
            .horizontal_linear(GridSpacing::Auto)
            .vertical_linear(GridSpacing::Pixels(20));
        let x_axis = LinearAxis::new(0.0, 2.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
        let y_axis = LinearAxis::new(0.0, 3.0, AxisOrientation::Vertical, AxisPosition::Left);
        let charts = [
            builder(),
            builder().with_markers(marker),
            builder().fill_area(Rgb565::BLUE),
            builder().fill_area(Rgb565::BLUE).smooth(true),
            builder()
                .with_grid(grid.build())
                .with_x_axis(x_axis)
                .with_y_axis(y_axis),
        ];
        for chart in charts {
            let chart = chart.build().unwrap();
            assert_draws_clipped::<Rgb565>(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                let _ = chart.draw(&clipping_series(), chart.config(), viewport, target);
            });
        }
    }
}
