//! Robustness properties for the pie and donut chart: no panic on adversarial
//! values, radii, angles and viewports; nothing outside the viewport for
//! ordinary draws.
#![cfg(feature = "pie")]

mod robustness_support;

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

type Data = StaticDataSeries<Point2D, 256>;

fn data_from(points: &[Point2D]) -> Data {
    let mut d = Data::new();
    for p in points {
        if d.push(*p).is_err() {
            break;
        }
    }
    d
}

fn values(vals: &[f32]) -> Data {
    let pts: Vec<Point2D> = vals
        .iter()
        .enumerate()
        .map(|(i, v)| Point2D::new(i as f32, *v))
        .collect();
    data_from(&pts)
}

/// Draws into a `RecordingTarget`. The draw target is clipped to a 300x300
/// window around the viewport centre (and the origin) so that a huge radius
/// does not make the test visit billions of pixels: real displays are small,
/// and the chart clips its rows to the target's bounding box. The outside
/// count is measured against the viewport.
fn draw_chart(
    chart: &PieChart<Rgb565>,
    data: &Data,
    viewport: Rectangle,
) -> RecordingTarget<Rgb565> {
    let mut t = RecordingTarget::with_allowed(viewport);
    let cfg = ChartConfig::<Rgb565>::default();
    let cx = viewport
        .top_left
        .x
        .saturating_add((viewport.size.width / 2) as i32);
    let cy = viewport
        .top_left
        .y
        .saturating_add((viewport.size.height / 2) as i32);
    for origin in [
        Point::new(cx.saturating_sub(150), cy.saturating_sub(150)),
        Point::zero(),
    ] {
        // Keep the window itself inside i32 (embedded-graphics adds its size).
        let origin = Point::new(
            origin.x.clamp(i32::MIN / 2, i32::MAX / 2),
            origin.y.clamp(i32::MIN / 2, i32::MAX / 2),
        );
        let window = Rectangle::new(origin, Size::new(300, 300));
        let mut clipped = t.clipped(&window);
        let _ = chart.draw(data, &cfg, viewport, &mut clipped);
    }
    t
}

fn adversarial_u32() -> impl Strategy<Value = u32> {
    prop_oneof![
        2 => Just(0u32),
        2 => Just(1u32),
        2 => Just(u32::MAX),
        2 => Just(u32::MAX / 2),
        2 => Just(i32::MAX as u32 + 1),
        6 => 2u32..300,
        2 => any::<u32>(),
    ]
}

fn adversarial_center() -> impl Strategy<Value = Point> {
    (
        prop_oneof![Just(i32::MIN), Just(i32::MAX), -300i32..300, any::<i32>()],
        prop_oneof![Just(i32::MIN), Just(i32::MAX), -300i32..300, any::<i32>()],
    )
        .prop_map(|(x, y)| Point::new(x, y))
}

proptest! {
    #[test]
    fn draw_adversarial_series(
        pts in series_of(0..20),
        vp in adversarial_viewport(),
        radius in adversarial_u32(),
        inner in proptest::option::of(adversarial_u32()),
        pct in any::<u32>(),
        angle in adversarial_f32(),
        center in adversarial_center(),
    ) {
        let mut b = PieChart::<Rgb565>::builder().center(center).radius(radius).start_angle(angle);
        b = match inner { Some(i) => b.donut(i), None => b.donut_percentage(pct) };
        let chart = b.build().unwrap();
        let _ = draw_chart(&chart, &data_from(&pts), vp);
    }

    #[test]
    fn draw_all_equal(
        pts in all_equal_series(0..40),
        vp in normal_viewport(),
        inner in 0u32..200,
    ) {
        let chart = PieChart::<Rgb565>::builder().radius(60).donut(inner).build().unwrap();
        let _ = draw_chart(&chart, &data_from(&pts), vp);
    }

    #[test]
    fn draw_full_capacity(v in adversarial_f32(), vp in normal_viewport()) {
        let mut d = Data::new();
        for i in 0..256 {
            prop_assert!(d.push(Point2D::new(i as f32, v)).is_ok());
        }
        prop_assert!(d.push(Point2D::new(0.0, v)).is_err());
        let chart = PieChart::<Rgb565>::builder().radius(50).build().unwrap();
        let _ = draw_chart(&chart, &d, vp);
    }

    #[test]
    fn draw_tiny_viewports(
        pts in series_of(1..6),
        w in 0u32..4, h in 0u32..4,
        x in -3i32..3, y in -3i32..3,
        inner in 0u32..100,
    ) {
        let vp = Rectangle::new(Point::new(x, y), Size::new(w, h));
        let chart = PieChart::<Rgb565>::builder().radius(40).donut(inner).build().unwrap();
        let _ = draw_chart(&chart, &data_from(&pts), vp);
    }

    /// Ordinary values with the radius fitted to the viewport stay inside it.
    /// Exception: the title text is not drawn here (no title configured).
    #[test]
    fn draw_inside_viewport(
        vals in proptest::collection::vec(0.0f32..1000.0, 1..12),
        vp in normal_viewport(),
        inner_pct in 0u32..120,
        angle in -720.0f32..720.0,
    ) {
        let r = vp.size.width.min(vp.size.height) / 2 - 1;
        let chart = PieChart::<Rgb565>::builder()
            .center(vp.center()).radius(r).donut_percentage(inner_pct).start_angle(angle)
            .build().unwrap();
        let t = draw_chart(&chart, &values(&vals), vp);
        prop_assert_eq!(t.outside(), 0, "first outside {:?}", t.first_outside());
    }
}

#[cfg(any(feature = "floating-point", feature = "libm-math"))]
proptest! {
    #[test]
    fn draw_slice_values_adversarial(
        vals in proptest::collection::vec(adversarial_f32(), 1..16),
        vp in normal_viewport(),
        inner in 0u32..200,
    ) {
        let chart = PieChart::<Rgb565>::builder().radius(60).donut(inner).build().unwrap();
        let _ = draw_chart(&chart, &values(&vals), vp);
    }
}

#[test]
fn zero_negative_nan_values() {
    let vp = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    let chart = PieChart::<Rgb565>::builder().radius(40).build().unwrap();
    for vals in [
        &[0.0f32, 0.0][..],
        &[-1.0, -2.0],
        &[1.0],
        &[1.0, -1.0, 2.0],
        &[f32::MAX, f32::MAX, f32::MAX],
        &[f32::INFINITY, 1.0],
        &[f32::NAN, 1.0],
    ] {
        let _ = draw_chart(&chart, &values(vals), vp);
    }
}

#[test]
fn extreme_viewport_corner() {
    let chart = PieChart::<Rgb565>::builder().radius(40).build().unwrap();
    for vp in [
        Rectangle::new(
            Point::new(i32::MAX, i32::MAX),
            Size::new(u32::MAX, u32::MAX),
        ),
        Rectangle::new(
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
        ),
        Rectangle::new(Point::new(i32::MAX, 0), Size::new(100, 100)),
    ] {
        let _ = draw_chart(&chart, &values(&[1.0, 2.0]), vp);
    }
}

#[test]
fn extreme_center_zero_viewport() {
    let vp = Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(0, 0));
    let chart = PieChart::<Rgb565>::builder()
        .center(vp.top_left)
        .radius(0)
        .donut_percentage(0)
        .start_angle(f32::NAN)
        .build()
        .unwrap();
    let _ = draw_chart(&chart, &values(&[526.4876]), vp);
}

#[test]
fn huge_donut_hole() {
    let vp = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    for inner in [16385u32, u32::MAX, u32::MAX / 2] {
        let chart = PieChart::<Rgb565>::builder()
            .radius(40)
            .donut(inner)
            .build()
            .unwrap();
        let _ = draw_chart(&chart, &values(&[1.0, 2.0]), vp);
    }
}

#[cfg(feature = "anti-aliasing")]
proptest! {
    #[test]
    fn draw_anti_aliased_adversarial(
        pts in series_of(0..12),
        vp in adversarial_viewport(),
        radius in adversarial_u32(),
        inner in adversarial_u32(),
        angle in adversarial_f32(),
    ) {
        let chart = PieChart::<Rgb565>::builder()
            .radius(radius).donut(inner).start_angle(angle).anti_alias(Rgb565::WHITE)
            .build().unwrap();
        let _ = draw_chart(&chart, &data_from(&pts), vp);
    }

    #[test]
    fn draw_anti_aliased_inside_viewport(
        vals in proptest::collection::vec(0.0f32..1000.0, 1..12),
        vp in normal_viewport(),
        inner_pct in 0u32..120,
    ) {
        let r = vp.size.width.min(vp.size.height) / 2 - 2;
        let chart = PieChart::<Rgb565>::builder()
            .radius(r).donut_percentage(inner_pct).anti_alias(Rgb565::WHITE)
            .build().unwrap();
        let t = draw_chart(&chart, &values(&vals), vp);
        prop_assert_eq!(t.outside(), 0, "first outside {:?}", t.first_outside());
    }
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_huge_radius() {
    let vp = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    for radius in [u32::MAX, u32::MAX / 2, i32::MAX as u32] {
        let chart = PieChart::<Rgb565>::builder()
            .radius(radius)
            .anti_alias(Rgb565::WHITE)
            .build()
            .unwrap();
        let _ = draw_chart(&chart, &values(&[1.0, 2.0]), vp);
    }
}

/// Ordinary-sized and huge viewports reaching the i32 limits, for the
/// background fill and the title. `(x, y, width, height)`.
const LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (0, 0, 240, 240),
    (i32::MAX - 240, 0, 240, 240),
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
    (i32::MAX - 100, 0, 240, 240),
    (0, i32::MAX - 100, 240, 240),
    (i32::MAX - 20, i32::MAX - 20, 40, 40),
    (i32::MAX, i32::MAX, 240, 240),
    (i32::MIN, i32::MIN, 240, 240),
    (i32::MIN, 0, 1, 240),
    (0, i32::MIN, 240, 240),
    (0, 0, u32::MAX, 240),
    (0, 0, 240, u32::MAX),
    (i32::MIN, i32::MIN, u32::MAX, u32::MAX),
];

/// Draws a pie and a donut, with and without a background, into every
/// viewport of [`LIMIT_VIEWPORTS`].
fn assert_draws_near_the_limits(title: Option<&str>) {
    let data = values(&[1.0, 2.0]);
    for inner in [None, Some(20)] {
        for background in [None, Some(Rgb565::BLACK)] {
            let mut b = PieChart::<Rgb565>::builder().radius(40);
            if let Some(inner) = inner {
                b = b.donut(inner);
            }
            let chart = b.build().unwrap();
            let mut cfg = ChartConfig::<Rgb565> {
                background_color: background,
                ..Default::default()
            };
            cfg.title = title.map(|t| t.try_into().unwrap());
            assert_draws_clipped(LIMIT_VIEWPORTS, |vp, t| {
                chart.draw(&data, &cfg, vp, t).unwrap();
            });
        }
    }
}

#[test]
fn background_near_the_limits() {
    assert_draws_near_the_limits(None);
}

#[test]
fn title_near_the_limits() {
    for title in ["Title", &"W".repeat(64), &"a\n".repeat(32)] {
        assert_draws_near_the_limits(Some(title));
    }
}

/// A title that fits i32 next to the limit is still drawn in full.
#[test]
fn title_next_to_the_limit_is_drawn() {
    let chart = PieChart::<Rgb565>::builder().radius(40).build().unwrap();
    let cfg = ChartConfig::<Rgb565> {
        title: Some("Title".try_into().unwrap()),
        ..Default::default()
    };
    let data = values(&[1.0, 2.0]);
    let pixels = |x, y| {
        let mut t = RecordingTarget::<Rgb565>::new();
        let vp = Rectangle::new(Point::new(x, y), Size::new(240, 240));
        chart.draw(&data, &cfg, vp, &mut t).unwrap();
        t.pixels()
    };
    let far = i32::MAX - 240;
    assert_eq!(pixels(far, 0), pixels(0, 0));
    assert_eq!(pixels(0, far), pixels(0, 0));
}
