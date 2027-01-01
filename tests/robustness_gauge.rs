//! Robustness properties for the gauge chart (docs/ROBUSTNESS.md, "Gauge").
//!
//! Every test draws into the in-memory [`RecordingTarget`] and asserts that
//! nothing panics; debug builds count an integer overflow as a panic.
//!
//! The gauge takes `f32` values, ranges and angles under every math backend,
//! so the NaN / infinity / `f32::MAX` cases run under all of them; no test
//! here needs a float-only gate. `gauge` is not a default feature: under the
//! default features this file is empty.
//!
//! Draws that could cover a huge area (a background over an adversarial
//! viewport, a 32768 px ring) go through `clipped()` to a small window, as a
//! display would clip them; the chart then sees that window as the target.
#![cfg(feature = "gauge")]

mod robustness_support;

use embedded_charts::prelude::*;
use embedded_graphics::{draw_target::DrawTargetExt, pixelcolor::Rgb565};
use proptest::prelude::*;
use robustness_support::*;

/// A one-point gauge series holding `value`.
fn series(value: f32) -> StaticDataSeries<Point2D, 1> {
    let mut data = StaticDataSeries::new();
    let _ = data.push(Point2D::new(0.0, value));
    data
}

/// Builds `builder` with the range `min..max`: `None` for a range that is
/// empty or whose span is not finite (which includes a bound that is not),
/// which must be rejected. Any other range must build.
fn build_for_range(
    builder: GaugeChartBuilder<Rgb565>,
    min: f32,
    max: f32,
) -> Option<GaugeChart<Rgb565>> {
    let result = builder.value_range(min, max).build();
    if (max - min).is_finite() && min != max {
        Some(result.unwrap())
    } else {
        assert!(matches!(result, Err(ChartError::InvalidConfiguration)));
        None
    }
}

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
        (-720.0f32..720.0, -720.0f32..720.0).prop_map(|(start_angle, end_angle)| {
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

/// Any `u32`, weighted towards the edges.
fn adversarial_u32() -> impl Strategy<Value = u32> {
    prop_oneof![
        2 => Just(0u32),
        2 => Just(1u32),
        4 => 2u32..64,
        3 => 64u32..40_000,
        1 => Just(i32::MAX as u32),
        1 => Just(i32::MAX as u32 + 1),
        2 => Just(u32::MAX),
        1 => any::<u32>(),
    ]
}

/// A small window somewhere near the origin, to clip a draw to.
fn window() -> impl Strategy<Value = Rectangle> {
    (-40i32..200, -40i32..200, 0u32..=96, 0u32..=96)
        .prop_map(|(x, y, w, h)| Rectangle::new(Point::new(x, y), Size::new(w, h)))
}

fn margins() -> impl Strategy<Value = Margins> {
    (
        adversarial_u32(),
        adversarial_u32(),
        adversarial_u32(),
        adversarial_u32(),
    )
        .prop_map(|(t, r, b, l)| Margins::new(t, r, b, l))
}

proptest! {
    /// I1-I4, I13: any value in any range on any gauge type.
    #[test]
    fn adversarial_value_range_and_angles_do_not_panic(
        value in adversarial_f32(),
        min in adversarial_f32(),
        max in adversarial_f32(),
        gauge_type in gauge_type(),
        shape in needle_shape(),
        radius in 0u32..=64,
        viewport in normal_viewport(),
    ) {
        let builder = GaugeChart::<Rgb565>::builder()
            .gauge_type(gauge_type)
            .radius(radius)
            .needle_style(shape, Rgb565::BLUE, 0.8, 2);
        if let Some(chart) = build_for_range(builder, min, max) {
            let mut t = RecordingTarget::<Rgb565>::new();
            let _ = chart.draw(&series(value), chart.config(), viewport, &mut t);
        }
    }

    /// I4: a zero range (`min == max`) is rejected.
    #[test]
    fn zero_range_is_rejected(bound in adversarial_f32()) {
        let builder = GaugeChart::<Rgb565>::builder().radius(30);
        prop_assert!(build_for_range(builder, bound, bound).is_none());
    }

    /// I5: an empty series draws the gauge at 0.
    #[test]
    fn empty_series_does_not_panic(
        min in adversarial_f32(),
        max in adversarial_f32(),
        viewport in normal_viewport(),
    ) {
        let builder = GaugeChart::<Rgb565>::builder().radius(30);
        if let Some(chart) = build_for_range(builder, min, max) {
            let mut t = RecordingTarget::<Rgb565>::new();
            let _ = chart.draw(&StaticDataSeries::new(), chart.config(), viewport, &mut t);
        }
    }

    /// I8-I11: zero, one, huge and extreme-coordinate viewports, with any
    /// margins.
    #[test]
    fn adversarial_viewport_and_margins_do_not_panic(
        viewport in adversarial_viewport(),
        margins in margins(),
        default_margins in any::<bool>(),
        value in -50.0f32..150.0,
        gauge_type in gauge_type(),
        shape in needle_shape(),
        radius in 0u32..=48,
    ) {
        let chart = GaugeChart::<Rgb565>::builder()
            .gauge_type(gauge_type)
            .radius(radius)
            .needle_style(shape, Rgb565::BLUE, 0.8, 2)
            .build()
            .unwrap();
        let mut config = chart.config().clone();
        if !default_margins {
            config.margins = margins;
        }
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = chart.draw(&series(value), &config, viewport, &mut t);
    }

    /// I8-I11 with a background colour: the fill covers the viewport, so the
    /// draw is clipped to a small window to keep the pixel count bounded.
    #[test]
    fn adversarial_viewport_with_background_does_not_panic(
        viewport in adversarial_viewport(),
        window in window(),
        value in -50.0f32..150.0,
        radius in 0u32..=48,
    ) {
        let chart = GaugeChart::<Rgb565>::builder().radius(radius).build().unwrap();
        let mut config = chart.config().clone();
        config.background_color = Some(Rgb565::WHITE);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(window);
        let _ = chart.draw(&series(value), &config, viewport, &mut t.clipped(&window));
        t.assert_inside();
    }

    /// A zero or huge radius, needle width and needle length, and more
    /// threshold zones than the style holds. Clipped to a small window: a
    /// 32768 px ring is beyond any display.
    #[test]
    fn adversarial_radius_needle_and_zones_do_not_panic(
        radius in adversarial_u32(),
        width in adversarial_u32(),
        length in adversarial_f32(),
        shape in needle_shape(),
        gauge_type in gauge_type(),
        value in adversarial_f32(),
        zones in proptest::collection::vec((adversarial_f32(), adversarial_f32()), 0..12),
        viewport in normal_viewport(),
        window in window(),
    ) {
        let mut builder = GaugeChart::<Rgb565>::builder()
            .gauge_type(gauge_type)
            .radius(radius)
            .needle_style(shape, Rgb565::BLUE, length, width);
        for (start, end) in zones {
            builder = builder.add_threshold_zone(start, end, Rgb565::RED);
        }
        let chart = builder.build().unwrap();
        prop_assert!(chart.style().threshold_zones.len() <= 8);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(window);
        let _ = chart.draw(&series(value), chart.config(), viewport, &mut t.clipped(&window));
        t.assert_inside();
    }

    /// Radii and needle widths a real display can have, unclipped.
    #[test]
    fn display_sized_gauges_do_not_panic(
        radius in 0u32..=400,
        width in 0u32..=24,
        length in 0.0f32..=1.0,
        shape in needle_shape(),
        gauge_type in gauge_type(),
        value in adversarial_f32(),
        viewport in normal_viewport(),
    ) {
        let chart = GaugeChart::<Rgb565>::builder()
            .gauge_type(gauge_type)
            .radius(radius)
            .needle_style(shape, Rgb565::BLUE, length, width)
            .build()
            .unwrap();
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = chart.draw(&series(value), chart.config(), viewport, &mut t);
    }

    /// R2: a gauge that fits its viewport draws nothing outside it, whatever
    /// the value, range and gauge type.
    #[test]
    fn fitting_gauge_stays_inside_viewport(
        value in adversarial_f32(),
        min in adversarial_f32(),
        max in adversarial_f32(),
        gauge_type in gauge_type(),
        shape in needle_shape(),
        radius in 0u32..=60,
        width in 0u32..=6,
        length in adversarial_f32(),
        origin in (-200i32..200, -200i32..200),
        extra in (0u32..100, 0u32..100),
        background in any::<bool>(),
    ) {
        // Ring half-width 4, arrow head 8 px, needle half-width and the
        // fixed-point backend's needle error all fit in 16 px of slack; the
        // default margins take 10 px a side.
        let side = 2 * (radius + 16) + 20;
        let viewport = Rectangle::new(
            Point::new(origin.0, origin.1),
            Size::new(side + extra.0, side + extra.1),
        );
        let builder = GaugeChart::<Rgb565>::builder()
            .gauge_type(gauge_type)
            .radius(radius)
            .needle_style(shape, Rgb565::BLUE, length, width);
        if let Some(chart) = build_for_range(builder, min, max) {
            let mut config = chart.config().clone();
            if background {
                config.background_color = Some(Rgb565::WHITE);
            }
            let mut t = RecordingTarget::<Rgb565>::with_allowed(viewport);
            let _ = chart.draw(&series(value), &config, viewport, &mut t);
            t.assert_inside();
        }
    }
}

/// Regression: the centre was `top_left + margin + width as i32 / 2` in `i32`
/// through `Margins::apply_to`, which overflowed for a viewport wider than
/// `i32::MAX` and for margins whose sum exceeds `u32::MAX`.
#[test]
fn centre_does_not_overflow_for_huge_viewport_or_margins() {
    let chart = GaugeChart::<Rgb565>::builder().radius(20).build().unwrap();
    let data = series(50.0);

    let wide = Rectangle::new(
        Point::new(i32::MIN, i32::MIN),
        Size::new(i32::MAX as u32 + 101, i32::MAX as u32 + 101),
    );
    let mut t = RecordingTarget::<Rgb565>::new();
    chart.draw(&data, chart.config(), wide, &mut t).unwrap();

    let mut config = chart.config().clone();
    config.margins = Margins::new(1, u32::MAX, u32::MAX, 1);
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    let mut t = RecordingTarget::<Rgb565>::new();
    chart.draw(&data, &config, viewport, &mut t).unwrap();
    // No room is left inside the margins: the gauge sits at their corner.
    assert!(t.pixels() > 0);
}

/// Regression: the needle end was `center + offset` in `i32`, and
/// embedded-graphics' `Line` and `Circle` double their coordinates in `i32`,
/// so a centre at the `i32` limits overflowed. The arcs are still drawn
/// there; the needle and the hub are left out.
#[test]
fn needle_and_hub_survive_centre_at_i32_limits() {
    let data = series(50.0);
    for shape in [NeedleShape::Line, NeedleShape::Arrow] {
        let chart = GaugeChart::<Rgb565>::builder()
            .radius(20)
            .needle_style(shape, Rgb565::BLUE, 0.8, 2)
            .build()
            .unwrap();
        for corner in [
            Point::new(i32::MAX - 5, i32::MAX - 5),
            Point::new(i32::MAX, i32::MIN),
            Point::new(i32::MIN, i32::MAX),
            Point::new(i32::MIN, i32::MIN),
            Point::new(i32::MAX / 2, i32::MAX / 2),
            Point::new(i32::MAX / 4, i32::MAX / 4),
        ] {
            for size in [0, 1, 40] {
                let viewport = Rectangle::new(corner, Size::new(size, size));
                let mut t = RecordingTarget::<Rgb565>::new();
                chart.draw(&data, chart.config(), viewport, &mut t).unwrap();
            }
        }
    }
}

/// Regression: embedded-graphics' thick line squares `2 * width * length` in
/// `i32`, so a needle of 800 px with width 30 (and any longer or wider one)
/// overflowed. The stroke width is now limited to what the line's length
/// allows, and the needle length to 16384 px.
#[test]
fn long_and_wide_needles_do_not_overflow() {
    let window = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(320, 240));
    let draw = |radius: u32, width: u32, shape: NeedleShape, value: f32| {
        let chart = GaugeChart::<Rgb565>::builder()
            .gauge_type(GaugeType::FullCircle)
            .radius(radius)
            .needle_style(shape, Rgb565::BLUE, 0.8, width)
            .build()
            .unwrap();
        let mut t = RecordingTarget::<Rgb565>::with_allowed(window);
        chart
            .draw(
                &series(value),
                chart.config(),
                viewport,
                &mut t.clipped(&window),
            )
            .unwrap();
        t.assert_inside();
    };

    // The smallest realistic case that used to panic.
    draw(1000, 30, NeedleShape::Line, 12.5);
    // A zero-length needle is stroked as a 1 px line.
    draw(0, 23_170, NeedleShape::Line, 0.0);
    draw(0, u32::MAX, NeedleShape::Arrow, 0.0);
    draw(u32::MAX, u32::MAX, NeedleShape::Arrow, 37.0);
    draw(u32::MAX, 1, NeedleShape::Pointer, 37.0);

    // Lengths and widths on both sides of the limit, in several directions.
    let widths = [
        0, 1, 2, 3, 5, 8, 13, 30, 100, 1000, 1820, 5000, 23_169, 23_170, 46_341,
    ];
    for radius in (1..=30_000u32).step_by(487) {
        for width in widths {
            for value in [0.0, 12.5, 37.0, 50.0, 87.5] {
                draw(radius, width, NeedleShape::Arrow, value);
            }
        }
    }
}

/// Regression: the background was filled as the whole viewport rectangle,
/// and embedded-graphics adds a rectangle's size to its corner in `i32`, so
/// a viewport reaching past `i32::MAX` overflowed. Only the part on the
/// target is filled now.
#[test]
fn background_fill_survives_extreme_viewports() {
    let chart = GaugeChart::<Rgb565>::builder().radius(20).build().unwrap();
    let mut config = chart.config().clone();
    config.background_color = Some(Rgb565::WHITE);
    let data = series(50.0);
    let window = Rectangle::new(Point::new(10, 20), Size::new(30, 40));
    let window_pixels = 30 * 40;

    // (viewport, whether it covers the window)
    let cases = [
        (Point::new(i32::MAX, i32::MAX), Size::new(3, 3), false),
        (Point::new(i32::MAX - 5, 0), Size::new(100, 100), false),
        (Point::new(0, 0), Size::new(u32::MAX, u32::MAX), true),
        (
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
            true,
        ),
        (Point::new(i32::MIN, i32::MIN), Size::new(1, 1), false),
        (
            Point::new(-5, -5),
            Size::new(i32::MAX as u32 + 10, 100),
            true,
        ),
        (Point::new(0, 0), Size::new(0, 0), false),
    ];
    for (top_left, size, covers) in cases {
        let viewport = Rectangle::new(top_left, size);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(window);
        chart
            .draw(&data, &config, viewport, &mut t.clipped(&window))
            .unwrap();
        t.assert_inside();
        if covers {
            assert!(t.pixels() >= window_pixels, "{viewport:?}");
        }
    }
}

#[test]
fn clipping_target_gauge() {
    let chart = GaugeChart::<Rgb565>::builder()
        .value_range(0.0, 3.0)
        .with_title("T")
        .add_threshold_zone(0.0, 1.0, Rgb565::GREEN)
        .build()
        .unwrap();
    let mut config = chart.config().clone();
    config.background_color = Some(Rgb565::BLACK);
    assert_draws_clipped(CLIPPING_VIEWPORTS, |viewport, target| {
        let _ = chart.draw(&clipping_series(), &config, viewport, target);
    });
}

/// Viewports of ordinary size that reach past `i32::MAX`.
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

/// Every gauge type and needle shape, with threshold zones, hub and title,
/// with and without a background colour, in [`PAST_LIMIT_VIEWPORTS`]. The
/// gauge draws no ticks or value text. The last custom sweep is above 1800
/// degrees.
#[test]
fn clipping_target_gauge_past_limit() {
    let custom = |start_angle, end_angle| GaugeType::Custom {
        start_angle,
        end_angle,
    };
    for gauge_type in [
        GaugeType::Semicircle,
        GaugeType::ThreeQuarter,
        GaugeType::FullCircle,
        custom(30.0, 210.0),
        custom(0.0, 2000.0),
    ] {
        for shape in [NeedleShape::Line, NeedleShape::Arrow, NeedleShape::Pointer] {
            let chart = GaugeChart::<Rgb565>::builder()
                .gauge_type(gauge_type)
                .value_range(0.0, 3.0)
                .needle_style(shape, Rgb565::BLUE, 0.8, 3)
                .with_title("T")
                .add_threshold_zone(0.0, 1.0, Rgb565::GREEN)
                .add_threshold_zone(1.0, 3.0, Rgb565::RED)
                .build()
                .unwrap();
            for background in [None, Some(Rgb565::BLACK)] {
                let mut config = chart.config().clone();
                config.background_color = background;
                // Shown if the test fails.
                println!("{gauge_type:?} {shape:?} background {background:?}");
                assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                    chart
                        .draw(&clipping_series(), &config, viewport, target)
                        .unwrap();
                });
            }
        }
    }
}
