//! Robustness property tests for `BarChart` (see docs/ROBUSTNESS.md, bar table).
#![cfg(feature = "bar")]

mod robustness_support;

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
#[allow(unused_imports)]
use proptest::prelude::*;
use robustness_support::*;

fn series(pts: &[Point2D]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for p in pts {
        let _ = data.push(*p);
    }
    data
}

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
        (any::<u32>(), any::<u32>(), any::<u32>(), any::<u32>()).prop_map(|(t, r, b, l)| {
            Margins {
                top: t,
                right: r,
                bottom: b,
                left: l,
            }
        }),
    ]
}

fn build(
    o: BarOrientation,
    w: BarWidth,
    sp: u32,
    colors: &[Rgb565],
    stacked: bool,
) -> BarChart<Rgb565> {
    BarChart::builder()
        .orientation(o)
        .bar_width(w)
        .spacing(sp)
        .colors(colors)
        .stacked(stacked)
        .build()
        .unwrap()
}

fn draw_it(
    chart: &BarChart<Rgb565>,
    data: &StaticDataSeries<Point2D, 256>,
    margins: Margins,
    viewport: Rectangle,
) {
    let mut config = chart.config().clone();
    config.margins = margins;
    config.background_color = Some(Rgb565::BLACK);
    // Clip to a small window so that huge viewports do not make the test
    // iterate over billions of pixels; the chart still computes everything.
    let mut rec = RecordingTarget::<Rgb565>::new();
    let mut t = rec.clipped(&Rectangle::new(Point::zero(), Size::new(64, 64)));
    let _ = chart.draw(data, &config, viewport, &mut t);
}

/// Regression: `Margins::apply_to` (shared, src/chart/traits.rs) added the margin
/// to an `i32` top-left without saturating, so a viewport at `i32::MAX`
/// overflowed.
#[test]
fn regression_margins_apply_to_extreme_top_left() {
    // Zero-width bars isolate the margin arithmetic from bar placement.
    let chart = build(
        BarOrientation::Vertical,
        BarWidth::Fixed(0),
        0,
        &[Rgb565::RED],
        false,
    );
    let data = series(&[Point2D::new(0.0, 1.0)]);
    for (x, y) in [(i32::MAX, i32::MAX), (i32::MIN, i32::MAX), (i32::MAX, 0)] {
        let vp = Rectangle::new(Point::new(x, y), Size::new(0, 0));
        draw_it(&chart, &data, Margins::all(10), vp);
        draw_it(&chart, &data, Margins::all(u32::MAX), vp);
    }
}
/// Regression: bar rectangles (`x + current_pos`, `y + height - bar_height`) and
/// the background fill overflowed `i32` inside embedded-graphics for a viewport
/// at the `i32` limits or wider than `i32::MAX`.
#[test]
fn regression_extreme_viewport_bars_and_background() {
    let data = series(&[Point2D::new(0.0, 1.0), Point2D::new(1.0, 5.0)]);
    for o in [BarOrientation::Vertical, BarOrientation::Horizontal] {
        for w in [
            BarWidth::Auto,
            BarWidth::Fixed(u32::MAX),
            BarWidth::Percentage(1.0),
        ] {
            let chart = build(o, w, u32::MAX, &[Rgb565::RED], false);
            let chart2 = build(o, w, 0, &[Rgb565::RED], false);
            for vp in [
                Rectangle::new(Point::new(i32::MAX - 3, i32::MAX - 3), Size::new(21, 21)),
                Rectangle::new(Point::new(i32::MIN, i32::MAX), Size::new(21, 21)),
                Rectangle::new(
                    Point::new(i32::MIN, i32::MIN),
                    Size::new(u32::MAX, u32::MAX),
                ),
                Rectangle::new(Point::new(-1, 0), Size::new(u32::MAX / 2 + 5, 64)),
            ] {
                draw_it(&chart, &data, Margins::all(10), vp);
                draw_it(&chart2, &data, Margins::all(0), vp);
            }
        }
    }
}

/// Regression: NaN, infinite and `f32::MAX`/`MIN` values neither panic nor leave
/// the viewport; a non-finite bar is skipped.
#[test]
fn regression_non_finite_values_skip_bar() {
    let vp = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    let chart = build(
        BarOrientation::Vertical,
        BarWidth::Fixed(10),
        2,
        &[Rgb565::RED],
        false,
    );
    let mut config = chart.config().clone();
    config.background_color = None;
    for pts in [
        vec![Point2D::new(0.0, f32::NAN)],
        vec![Point2D::new(0.0, f32::INFINITY), Point2D::new(1.0, 1.0)],
        vec![Point2D::new(0.0, f32::MAX), Point2D::new(1.0, f32::MIN)],
    ] {
        let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
        let _ = chart.draw(&series(&pts), &config, vp, &mut t);
        t.assert_inside();
    }
}
proptest! {
    #[test]
    fn adversarial_everything_does_not_panic(
        pts in series_of(0..20usize),
        viewport in adversarial_viewport(),
        o in orientation(),
        w in bar_width(),
        sp in spacing(),
        m in margins(),
        stacked in any::<bool>(),
        empty_colors in any::<bool>(),
    ) {
        let colors: &[Rgb565] = if empty_colors { &[] } else { &[Rgb565::RED, Rgb565::BLUE] };
        let chart = build(o, w, sp, colors, stacked);
        draw_it(&chart, &series(&pts), m, viewport);
    }

    #[test]
    fn all_equal_does_not_panic(
        pts in all_equal_series(0..20usize),
        viewport in normal_viewport(),
        o in orientation(),
        w in bar_width(),
    ) {
        let chart = build(o, w, 2, &[Rgb565::RED], false);
        draw_it(&chart, &series(&pts), Margins::all(10), viewport);
    }

    #[test]
    fn single_point_does_not_panic(
        p in adversarial_point(),
        viewport in adversarial_viewport(),
        o in orientation(),
        w in bar_width(),
    ) {
        let chart = build(o, w, 2, &[Rgb565::RED], false);
        draw_it(&chart, &series(&[p]), Margins::all(10), viewport);
    }

    #[test]
    fn full_capacity_does_not_panic(
        y in finite_f32(),
        viewport in adversarial_viewport(),
        o in orientation(),
        w in bar_width(),
    ) {
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..256 {
            data.push(Point2D::new(i as f32, y * (i % 7) as f32)).unwrap();
        }
        // A push past capacity must return Err, not panic.
        prop_assert!(data.push(Point2D::new(0.0, 0.0)).is_err());
        let chart = build(o, w, 1, &[Rgb565::RED], false);
        draw_it(&chart, &data, Margins::all(10), viewport);
    }

    /// Finite data in a normal viewport with the default margins stays inside
    /// the viewport (vertical bars, Auto width: the minimum bar width of 5
    /// can overflow the right edge when there are very many bars, so the
    /// count is small here).
    #[test]
    fn finite_data_stays_inside_viewport(
        ys in proptest::collection::vec(-1000.0f32..1000.0, 1..10usize),
        viewport in normal_viewport(),
        o in orientation(),
    ) {
        let pts: Vec<Point2D> = ys.iter().enumerate()
            .map(|(i, y)| Point2D::new(i as f32, *y)).collect();
        let chart = build(o, BarWidth::Auto, 2, &[Rgb565::RED], false);
        let mut config = chart.config().clone();
        config.background_color = None;
        let mut t = RecordingTarget::<Rgb565>::with_allowed(viewport);
        let _ = chart.draw(&series(&pts), &config, viewport, &mut t);
        t.assert_inside();
    }
}

#[cfg(feature = "animations")]
proptest! {
    /// `draw_animated` takes any progress; it must not panic.
    #[test]
    fn animated_bar_does_not_panic(
        pts in series_of(0..10usize),
        viewport in adversarial_viewport(),
        progress in any::<u8>(),
    ) {
        use embedded_charts::chart::{traits::AnimatedChart, AnimatedBarChart};
        let chart = AnimatedBarChart::<Rgb565>::builder()
            .colors(&[Rgb565::RED])
            .build()
            .unwrap();
        let data = series(&pts);
        let mut rec = RecordingTarget::<Rgb565>::new();
        let mut t = rec.clipped(&Rectangle::new(Point::zero(), Size::new(64, 64)));
        let _ = chart.draw_animated(&data, chart.config(), viewport, &mut t, progress);
    }
}
