//! Robustness property tests for the gauge chart (`src/chart/gauge.rs`,
//! `src/chart/gauge_spans.rs`). Draws only into an in-memory target.
#![cfg(feature = "gauge")]

mod robustness_support;

use embedded_charts::{
    chart::{
        gauge::{GaugeChart, GaugeType, NeedleShape},
        traits::{Chart, ChartConfig, Margins},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

type Series = StaticDataSeries<Point2D, 1>;

fn gauge_type() -> impl Strategy<Value = GaugeType> {
    prop_oneof![
        Just(GaugeType::Semicircle),
        Just(GaugeType::ThreeQuarter),
        Just(GaugeType::FullCircle),
        (adversarial_f32(), adversarial_f32()).prop_map(|(start_angle, end_angle)| {
            GaugeType::Custom {
                start_angle,
                end_angle,
            }
        }),
    ]
}

fn needle_shape() -> impl Strategy<Value = NeedleShape> {
    prop_oneof![
        Just(NeedleShape::Line),
        Just(NeedleShape::Arrow),
        Just(NeedleShape::Pointer),
    ]
}

fn zones() -> impl Strategy<Value = Vec<(f32, f32)>> {
    proptest::collection::vec((adversarial_f32(), adversarial_f32()), 0..12)
}

fn series(value: Option<f32>) -> Series {
    let mut s = Series::new();
    if let Some(v) = value {
        s.push(Point2D::new(0.0, v)).unwrap();
    }
    s
}

#[allow(clippy::too_many_arguments)]
fn build(
    gt: GaugeType,
    min: f32,
    max: f32,
    radius: u32,
    shape: NeedleShape,
    length: f32,
    width: u32,
    zs: &[(f32, f32)],
) -> GaugeChart<Rgb565> {
    let mut b = GaugeChart::<Rgb565>::builder()
        .gauge_type(gt)
        .value_range(min, max)
        .radius(radius)
        .needle_style(shape, Rgb565::BLACK, length, width);
    for &(s, e) in zs {
        b = b.add_threshold_zone(s, e, Rgb565::RED);
    }
    b.build().unwrap()
}

fn draw(
    chart: &GaugeChart<Rgb565>,
    data: &Series,
    margins: u32,
    vp: Rectangle,
) -> RecordingTarget<Rgb565> {
    let cfg = ChartConfig::<Rgb565> {
        margins: Margins::all(margins),
        ..Default::default()
    };
    let mut t = RecordingTarget::<Rgb565>::new();
    let _ = chart.draw(data, &cfg, vp, &mut t);
    t
}

proptest! {
    /// Everything adversarial at once, with a bounded radius (a huge radius is
    /// covered separately: the arc scan is O(radius^2) by design).
    #[test]
    fn adversarial_gauge_does_not_panic(
        gt in gauge_type(),
        min in adversarial_f32(),
        max in adversarial_f32(),
        value in proptest::option::of(adversarial_f32()),
        radius in 0u32..300,
        shape in needle_shape(),
        length in adversarial_f32(),
        width in 0u32..20,
        zs in zones(),
        margins in 0u32..400,
        vp in adversarial_viewport(),
    ) {
        let chart = build(gt, min, max, radius, shape, length, width, &zs);
        draw(&chart, &series(value), margins, vp);
    }

    /// Value below min, above max and non-finite, on every gauge type.
    #[test]
    fn out_of_range_values_do_not_panic(
        gt in prop_oneof![Just(GaugeType::Semicircle), Just(GaugeType::ThreeQuarter), Just(GaugeType::FullCircle)],
        value in adversarial_f32(),
        vp in normal_viewport(),
    ) {
        let chart = build(gt, 0.0, 100.0, 60, NeedleShape::Arrow, 0.8, 2, &[(-50.0, 20.0), (10.0, 500.0)]);
        draw(&chart, &series(Some(value)), 10, vp);
    }

    /// min == max, min > max, non-finite and full-range scales.
    #[test]
    fn degenerate_ranges_do_not_panic(
        gt in gauge_type(),
        a in adversarial_f32(),
        value in adversarial_f32(),
        vp in normal_viewport(),
    ) {
        for (min, max) in [(a, a), (a, -a), (f32::MIN, f32::MAX), (f32::MAX, f32::MIN), (5.0, 5.0)] {
            let chart = build(gt, min, max, 50, NeedleShape::Pointer, 1.0, 3, &[(min, max), (max, min)]);
            draw(&chart, &series(Some(value)), 10, vp);
        }
    }

    /// Extreme viewport positions and sizes with the default gauge.
    #[test]
    fn extreme_viewports_do_not_panic(vp in adversarial_viewport(), margins in 0u32..100) {
        let chart = GaugeChart::<Rgb565>::new();
        draw(&chart, &series(Some(50.0)), margins, vp);
        draw(&chart, &series(None), margins, vp);
    }

    /// Nothing is drawn outside the viewport when the whole gauge fits.
    /// Exception: none; the radius is bounded by the viewport and margins.
    #[test]
    fn gauge_stays_inside_viewport(
        gt in gauge_type(),
        value in adversarial_f32(),
        vp in normal_viewport(),
        zs in zones(),
    ) {
        // Needle (<= radius) plus arrowheads (8) plus line width stay within
        // `radius + 12`; margins 10.
        let radius = (vp.size.width.min(vp.size.height) / 2).saturating_sub(10 + 14);
        let chart = build(gt, 0.0, 100.0, radius, NeedleShape::Arrow, 1.0, 2, &zs);
        let cfg = ChartConfig::<Rgb565> {
            margins: Margins::all(10),
            ..Default::default()
        };
        let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
        let _ = chart.draw(&series(Some(value)), &cfg, vp, &mut t);
        t.assert_inside();
    }
}

#[test]
fn huge_radius_is_clamped() {
    // Arc bands clamp at 2^15 px; a clipped target keeps the scan short.
    let chart = build(
        GaugeType::FullCircle,
        0.0,
        1.0,
        u32::MAX,
        NeedleShape::Line,
        1.0,
        1,
        &[],
    );
    let vp = Rectangle::new(Point::zero(), Size::new(64, 64));
    let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
    let _ = chart.draw(&series(Some(0.5)), &ChartConfig::default(), vp, &mut t);
}

#[test]
fn empty_series_draws_at_min() {
    let chart = GaugeChart::<Rgb565>::new();
    let vp = Rectangle::new(Point::zero(), Size::new(200, 200));
    let t = draw(&chart, &series(None), 10, vp);
    assert!(t.pixels() > 0);
}

#[test]
fn zones_beyond_capacity_are_dropped() {
    let mut b = GaugeChart::<Rgb565>::builder();
    for i in 0..20 {
        b = b.add_threshold_zone(i as f32, i as f32 + 1.0, Rgb565::RED);
    }
    assert!(b.build().is_ok());
}

#[test]
fn regression_viewport_at_i32_limits() {
    let chart = GaugeChart::<Rgb565>::new();
    for (x, y) in [
        (i32::MIN, i32::MIN),
        (i32::MAX, i32::MAX),
        (i32::MAX - 5, i32::MIN),
    ] {
        for size in [Size::zero(), Size::new(1, 1), Size::new(200, 200)] {
            let vp = Rectangle::new(Point::new(x, y), size);
            draw(&chart, &series(Some(50.0)), 10, vp);
        }
    }
}

#[test]
fn regression_tall_viewport_and_huge_needle_sizes() {
    // Centre at y = i32::MAX / 2: the needle and hub primitives overflow there.
    let chart = GaugeChart::<Rgb565>::new();
    let vp = Rectangle::new(Point::zero(), Size::new(0, i32::MAX as u32));
    draw(&chart, &series(Some(50.0)), 0, vp);
    // Huge needle width, length and hub radius.
    let chart = build(
        GaugeType::Semicircle,
        0.0,
        1.0,
        u32::MAX,
        NeedleShape::Arrow,
        1.0,
        u32::MAX,
        &[],
    );
    let vp = Rectangle::new(Point::zero(), Size::new(64, 64));
    let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
    let _ = chart.draw(&series(Some(0.5)), &ChartConfig::default(), vp, &mut t);
}

#[test]
fn regression_needle_end_scale_on_every_backend() {
    // Under `integer-math` the needle end was computed 1000x too far out and
    // overflowed the line primitive for any ordinary gauge.
    let chart = GaugeChart::<Rgb565>::new();
    let vp = Rectangle::new(Point::zero(), Size::new(200, 200));
    draw(&chart, &series(Some(50.0)), 10, vp);
    draw(&chart, &series(Some(0.0)), 10, vp);
    draw(&chart, &series(Some(100.0)), 10, vp);
}
