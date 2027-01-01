//! Robustness properties for `BarChart` (see docs/ROBUSTNESS.md, bar table).
#![cfg(feature = "bar")]

mod robustness_support;

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, Margins},
        BarChart, BarOrientation, BarWidth,
    },
    data::{point::Point2D, series::StaticDataSeries},
    style::{BorderStyle, LineStyle},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

fn series(pts: &[Point2D]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for p in pts {
        let _ = data.push(*p);
    }
    data
}

/// Build a bar chart whose own config carries `margins` and `background`.
/// `draw` reads both from the config passed to it, so the chart's config is
/// what gets passed to `draw`.
fn chart_with(
    o: BarOrientation,
    w: BarWidth,
    sp: u32,
    margins: Margins,
    colors: &[Rgb565],
    background: Option<Rgb565>,
    stacked: bool,
) -> BarChart<Rgb565> {
    let mut chart = BarChart::builder()
        .orientation(o)
        .bar_width(w)
        .spacing(sp)
        .colors(colors)
        .stacked(stacked)
        .build()
        .unwrap();
    let mut config = chart.config().clone();
    config.margins = margins;
    config.background_color = background;
    chart.set_config(config);
    chart
}

/// Regression: `draw_bars` accumulated each bar position in `u32`/`i32` and
/// added it to the `i32` viewport corner without checking, and computed
/// `total_spacing = spacing * (count - 1)` in `u32`. Both overflowed (a panic
/// in debug builds) for a viewport at the `i32` limits, a spacing of
/// `u32::MAX` or many bars. Positions are now `i64`, clipped to the
/// margin-reduced draw area, and the sums saturate.
#[test]
fn regression_extreme_viewport_bars() {
    // 20 points so `current_pos` walks far enough to overflow.
    let pts: Vec<Point2D> = (0..20).map(|i| Point2D::new(i as f32, i as f32)).collect();
    let data = series(&pts);
    for o in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        // `BarWidth::Fixed(u32::MAX)` is not exercised here: on unfixed code a
        // bar wider than `i32::MAX` hangs in the pixel walk before any
        // overflow, so it would not demonstrate the panic. The property tests
        // below cover it on the fixed code (the bar is clipped to the draw
        // area).
        for w in [
            BarWidth::Auto,
            BarWidth::Percentage(1.0),
            BarWidth::Fixed(1),
        ] {
            for sp in [0u32, 2, u32::MAX] {
                for margins in [Margins::all(10), Margins::all(0)] {
                    // A background exercises the fill as well: embedded-graphics
                    // computes the rectangle centre when filling, which overflowed
                    // for a viewport past i32::MAX.
                    let chart = chart_with(
                        o,
                        w,
                        sp,
                        margins,
                        &[Rgb565::RED],
                        Some(Rgb565::BLACK),
                        false,
                    );
                    for vp in [
                        // Corners at the i32 limits.
                        Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(0, 0)),
                        Rectangle::new(Point::new(i32::MAX - 20, i32::MAX - 20), Size::new(20, 20)),
                        Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(20, 20)),
                        Rectangle::new(Point::new(0, i32::MAX - 5), Size::new(20, 20)),
                        Rectangle::new(Point::new(i32::MAX - 5, 0), Size::new(20, 20)),
                        // Zero-width or zero-height, and smaller than the
                        // margins: an empty draw area draws nothing.
                        Rectangle::new(Point::new(-1, 0), Size::new(0, 20)),
                        Rectangle::new(Point::new(0, 0), Size::new(20, 0)),
                        Rectangle::new(Point::new(0, 0), Size::new(10, 10)),
                    ] {
                        let mut t = RecordingTarget::<Rgb565>::new();
                        let _ = chart.draw(&data, chart.config(), vp, &mut t);
                    }
                }
            }
        }
    }
}

/// Non-finite values (NaN, ±inf) are skipped instead of normalised to NaN,
/// and a `f32::MIN..f32::MAX` data range no longer yields a NaN bar height
/// (the range overflows `f32`; the normalisation halves the terms first).
/// An all-NaN series draws nothing. Nothing is drawn outside the viewport.
#[test]
fn regression_non_finite_values_skip_bar() {
    let vp = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    for o in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        for pts in [
            vec![Point2D::new(0.0, f32::NAN)],
            vec![Point2D::new(0.0, f32::INFINITY), Point2D::new(1.0, 1.0)],
            vec![Point2D::new(0.0, f32::NEG_INFINITY)],
            vec![Point2D::new(0.0, f32::MAX), Point2D::new(1.0, f32::MIN)],
        ] {
            let chart = chart_with(
                o,
                BarWidth::Fixed(10),
                2,
                Margins::all(10),
                &[Rgb565::RED],
                None,
                false,
            );
            let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
            let _ = chart.draw(&series(&pts), chart.config(), vp, &mut t);
            t.assert_inside();
            if pts.iter().all(|p| p.y.is_nan()) {
                // Every bar is skipped: nothing at all is drawn.
                assert_eq!(t.pixels(), 0, "an all-NaN series must draw nothing");
            }
        }
    }
}
// ---- properties ------------------------------------------------------------

fn orientation() -> impl Strategy<Value = BarOrientation> {
    prop_oneof![
        Just(BarOrientation::Vertical),
        Just(BarOrientation::Horizontal)
    ]
}

fn bar_width() -> impl Strategy<Value = BarWidth> {
    prop_oneof![
        Just(BarWidth::Auto),
        Just(BarWidth::Fixed(0)),
        Just(BarWidth::Fixed(1)),
        Just(BarWidth::Fixed(u32::MAX)),
        (0u32..500).prop_map(BarWidth::Fixed),
        adversarial_f32().prop_map(BarWidth::Percentage),
    ]
}

fn spacing() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(u32::MAX),
        Just(u32::MAX / 2),
        0u32..100,
        any::<u32>()
    ]
}

fn margins() -> impl Strategy<Value = Margins> {
    prop_oneof![
        Just(Margins::all(10)),
        Just(Margins::all(0)),
        Just(Margins::all(u32::MAX)),
        (any::<u32>(), any::<u32>(), any::<u32>(), any::<u32>()).prop_map(|(t, r, b, l)| Margins {
            top: t,
            right: r,
            bottom: b,
            left: l,
        }),
    ]
}

/// Viewport with corners anywhere in i32 space (including the limits) but a
/// *bounded* size: the recording target visits every drawn pixel and a bar
/// chart fills its whole draw area, so a viewport larger than a few hundred
/// pixels would take minutes per case (the fill cost scales with the area;
/// see the known limitation in the CHANGELOG entry above). The unbounded
/// sizes still matter for the arithmetic, which keeps everything in i64 and
/// clips to the draw area, so they are covered by the regression tests.
fn bounded_adversarial_viewport() -> impl Strategy<Value = Rectangle> {
    adversarial_viewport().prop_map(|vp| {
        Rectangle::new(
            vp.top_left,
            Size::new(vp.size.width.min(320), vp.size.height.min(320)),
        )
    })
}

proptest! {
    /// Every combination of adversarial data, orientation, bar width, spacing,
    /// margins, colours and viewport draws without panicking, and nothing is
    /// drawn outside the viewport: the background is exactly the viewport
    /// rectangle and the bars are clipped to the margin-reduced draw area.
    /// (No exception: borders are off here, and a stroke could reach past the
    /// rectangle edge.)
    #[test]
    fn adversarial_everything_does_not_panic(
        pts in series_of(0..20usize),
        viewport in bounded_adversarial_viewport(),
        o in orientation(),
        w in bar_width(),
        sp in spacing(),
        m in margins(),
        stacked in any::<bool>(),
        empty_colors in any::<bool>(),
    ) {
        let colors: &[Rgb565] = if empty_colors { &[] } else { &[Rgb565::RED, Rgb565::BLUE] };
        let chart = chart_with(o, w, sp, m, colors, Some(Rgb565::BLACK), stacked);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(viewport);
        let _ = chart.draw(&series(&pts), chart.config(), viewport, &mut t);
        t.assert_inside();
    }

    /// All values equal (zero range, including NaN and ±inf): never a divide
    /// by zero, nothing outside the viewport.
    #[test]
    fn all_equal_does_not_panic(
        pts in all_equal_series(0..20usize),
        viewport in normal_viewport(),
        o in orientation(),
        w in bar_width(),
        sp in spacing(),
    ) {
        let chart = chart_with(o, w, sp, Margins::all(10), &[Rgb565::RED], Some(Rgb565::BLACK), false);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(viewport);
        let _ = chart.draw(&series(&pts), chart.config(), viewport, &mut t);
        t.assert_inside();
    }

    /// A single point (with adversarial coordinates) in any viewport.
    #[test]
    fn single_point_does_not_panic(
        p in adversarial_point(),
        viewport in bounded_adversarial_viewport(),
        o in orientation(),
        w in bar_width(),
        sp in spacing(),
    ) {
        let chart = chart_with(o, w, sp, Margins::all(10), &[Rgb565::RED], Some(Rgb565::BLACK), false);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(viewport);
        let _ = chart.draw(&series(&[p]), chart.config(), viewport, &mut t);
        t.assert_inside();
    }

    /// Full heapless capacity: 256 pushes succeed, the 257th returns
    /// `Err(DataError::BufferFull)` instead of panicking, and the full series
    /// draws without panicking.
    #[test]
    fn full_capacity_does_not_panic(
        y in finite_f32(),
        viewport in bounded_adversarial_viewport(),
        o in orientation(),
        w in bar_width(),
    ) {
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..256 {
            // 256 pushes into capacity 256 must all succeed.
            data.push(Point2D::new(i as f32, y * (i % 7) as f32)).unwrap();
        }
        prop_assert!(data.push(Point2D::new(0.0, 0.0)).is_err());
        let chart = chart_with(o, w, 1, Margins::all(10), &[Rgb565::RED], Some(Rgb565::BLACK), false);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(viewport);
        let _ = chart.draw(&data, chart.config(), viewport, &mut t);
        t.assert_inside();
    }
}

#[cfg(feature = "animations")]
proptest! {
    /// `draw_animated` takes any progress byte; it delegates to `draw`, which
    /// must not panic.
    #[test]
    fn animated_bar_does_not_panic(
        pts in series_of(0..10usize),
        viewport in bounded_adversarial_viewport(),
        progress in any::<u8>(),
    ) {
        use embedded_charts::chart::{traits::AnimatedChart, AnimatedBarChart};
        let chart = AnimatedBarChart::<Rgb565>::builder()
            .colors(&[Rgb565::RED])
            .build()
            .unwrap();
        let mut t = RecordingTarget::<Rgb565>::with_allowed(viewport);
        let _ = chart.draw_animated(&series(&pts), chart.config(), viewport, &mut t, progress);
        t.assert_inside();
    }
}

#[test]
fn clipping_target_bar() {
    for o in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        let chart = BarChart::<Rgb565>::builder()
            .orientation(o)
            .background_color(Rgb565::BLACK)
            .with_title("T")
            .build()
            .unwrap();
        assert_draws_clipped(CLIPPING_VIEWPORTS, |viewport, target| {
            let _ = chart.draw(&clipping_series(), chart.config(), viewport, target);
        });
    }
}

/// Ordinary-sized viewports that reach past `i32::MAX`.
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

/// Bars in viewports reaching past `i32::MAX`, with and without background and
/// border, on a display that computes the corner of every fill in `i32`.
/// `BarChart` draws no axes and no title.
#[test]
fn clipping_target_bar_past_limit() {
    let mut mixed = StaticDataSeries::<Point2D, 256>::new();
    for (x, y) in [(0.0, -2.0), (1.0, 3.0), (2.0, 0.0), (3.0, 1.0)] {
        mixed.push(Point2D::new(x, y)).unwrap();
    }
    for o in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        for w in [
            BarWidth::Auto,
            BarWidth::Fixed(u32::MAX),
            BarWidth::Percentage(0.8),
        ] {
            for background in [None, Some(Rgb565::BLACK)] {
                for border in [0, 1, 2, 9] {
                    for margins in [Margins::all(0), Margins::all(10)] {
                        let mut chart =
                            chart_with(o, w, 2, margins, &[Rgb565::RED], background, false);
                        if border > 0 {
                            let mut style = chart.style().clone();
                            let mut stroke = BorderStyle::<Rgb565>::default();
                            stroke.line = LineStyle::solid(Rgb565::WHITE).width(border);
                            stroke.visible = true;
                            style.border = Some(stroke);
                            chart.set_style(style);
                        }
                        for data in [&clipping_series(), &mixed] {
                            assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                                chart.draw(data, chart.config(), viewport, target).unwrap();
                            });
                        }
                    }
                }
            }
        }
    }
}
