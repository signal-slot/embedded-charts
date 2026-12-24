//! Robustness properties for stacked bars and stacked lines/areas.
#![cfg(feature = "stacked-charts")]

mod robustness_support;

use embedded_charts::chart::traits::{Chart, ChartConfig, Margins};
use embedded_charts::chart::{
    AnimatedStackedBarChart, AnimatedStackedLineChart, StackedBarWidth, StackedData,
};
use embedded_charts::data::{series::StaticDataSeries, Point2D};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

type Data = StackedData<Point2D, 256>;

fn build(layers: &[Vec<Point2D>]) -> Data {
    let mut d = Data::new();
    for l in layers {
        let mut s = StaticDataSeries::<Point2D, 256>::new();
        for p in l {
            let _ = s.push(*p);
        }
        let _ = d.add_layer(s, "L", Rgb565::RED);
    }
    d
}

fn layers_strategy() -> impl Strategy<Value = Vec<Vec<Point2D>>> {
    proptest::collection::vec(series_of(0..12usize), 0..10usize)
}

/// Equal-length layers so the draw path is actually exercised.
fn equal_layers_strategy() -> impl Strategy<Value = Vec<Vec<Point2D>>> {
    (0usize..10, 1usize..8)
        .prop_flat_map(|(n, len)| proptest::collection::vec(series_of(len..=len), n..=n))
}

fn margins_strategy() -> impl Strategy<Value = Margins> {
    prop_oneof![
        Just(Margins::all(0)),
        Just(Margins::all(10)),
        Just(Margins::all(u32::MAX)),
        (0u32..100, 0u32..100, 0u32..100, 0u32..100)
            .prop_map(|(a, b, c, d)| Margins::new(a, b, c, d)),
    ]
}

/// Adversarial positions (down to `i32::MIN`/`MAX`) and sizes (0, 1, tiny), but
/// at most 400 px a side: `RecordingTarget` fills rectangles pixel by pixel, so
/// a billion-pixel viewport would only test the test target.
fn bounded_adversarial_viewport() -> impl Strategy<Value = Rectangle> {
    adversarial_viewport().prop_map(|r| {
        Rectangle::new(
            r.top_left,
            Size::new(r.size.width.min(400), r.size.height.min(400)),
        )
    })
}

fn width_strategy() -> impl Strategy<Value = StackedBarWidth> {
    prop_oneof![
        Just(StackedBarWidth::Auto),
        any::<u32>().prop_map(StackedBarWidth::Fixed),
        (0u32..2000).prop_map(StackedBarWidth::Fixed),
        adversarial_f32().prop_map(StackedBarWidth::Percentage),
    ]
}

fn draw_both(
    data: &Data,
    viewport: Rectangle,
    margins: Margins,
    width: StackedBarWidth,
    spacing: u32,
    line_width: u32,
) {
    let config = ChartConfig::<Rgb565> {
        margins,
        ..Default::default()
    };
    let mut bars = AnimatedStackedBarChart::<Rgb565>::new();
    bars.set_bar_width(width);
    bars.set_spacing(spacing);
    let mut t = RecordingTarget::<Rgb565>::new();
    let _ = bars.draw(data, &config, viewport, &mut t);

    let mut lines = AnimatedStackedLineChart::<Rgb565>::new();
    lines.set_line_width(line_width);
    let mut t = RecordingTarget::<Rgb565>::new();
    let _ = lines.draw(data, &config, viewport, &mut t);
}

proptest! {
    #[test]
    fn cumulative_never_panics(layers in layers_strategy()) {
        let d = build(&layers);
        let _ = d.calculate_cumulative();
    }

    #[test]
    fn cumulative_equal_lengths(layers in equal_layers_strategy()) {
        let d = build(&layers);
        if let Ok(c) = d.calculate_cumulative() {
            prop_assert_eq!(c.len(), d.layer_count());
        }
    }

    #[test]
    fn draw_normal_viewport(
        layers in equal_layers_strategy(),
        vp in normal_viewport(),
        margins in margins_strategy(),
        width in width_strategy(),
        spacing in prop_oneof![0u32..50, any::<u32>()],
        lw in 0u32..20,
    ) {
        draw_both(&build(&layers), vp, margins, width, spacing, lw);
    }

    #[test]
    fn draw_adversarial_viewport(
        layers in equal_layers_strategy(),
        vp in bounded_adversarial_viewport(),
        margins in margins_strategy(),
        width in width_strategy(),
    ) {
        draw_both(&build(&layers), vp, margins, width, 5, 1);
    }

    #[test]
    fn draw_unequal_layers(
        layers in layers_strategy(),
        vp in normal_viewport(),
    ) {
        draw_both(&build(&layers), vp, Margins::all(10), StackedBarWidth::Auto, 5, 1);
    }

    #[test]
    fn draw_all_equal_and_zero(
        n in 0usize..9,
        len in 0usize..6,
        v in prop_oneof![Just(0.0f32), Just(-0.0f32), Just(f32::MAX), Just(f32::MIN), Just(1.0f32)],
        vp in normal_viewport(),
    ) {
        let layers: Vec<Vec<Point2D>> = (0..n)
            .map(|_| (0..len).map(|i| Point2D::new(i as f32, v)).collect())
            .collect();
        draw_both(&build(&layers), vp, Margins::all(10), StackedBarWidth::Auto, 5, 1);
    }
}

#[test]
fn layer_capacity_returns_err() {
    let mut d = Data::new();
    for i in 0..12 {
        let r = d.add_layer(StaticDataSeries::new(), "x", Rgb565::RED);
        assert_eq!(r.is_ok(), i < 8);
    }
    assert_eq!(d.layer_count(), 8);
    let mut s = StaticDataSeries::<Point2D, 256>::new();
    for i in 0..300 {
        assert_eq!(s.push(Point2D::new(i as f32, 1.0)).is_ok(), i < 256);
    }
    let mut d = Data::new();
    for _ in 0..8 {
        d.add_layer(s.clone(), "full", Rgb565::RED).unwrap();
    }
    let vp = Rectangle::new(Point::new(0, 0), Size::new(300, 200));
    draw_both(&d, vp, Margins::all(10), StackedBarWidth::Auto, 5, 1);
    let _ = d.calculate_cumulative();
}

#[test]
fn empty_and_zero_viewports() {
    for vp_size in [(0, 0), (1, 1), (0, 100), (100, 0), (5, 5)] {
        let vp = Rectangle::new(Point::zero(), Size::new(vp_size.0, vp_size.1));
        for d in [
            build(&[]),
            build(&[vec![]]),
            build(&[vec![Point2D::new(0.0, 1.0)]]),
        ] {
            draw_both(&d, vp, Margins::all(10), StackedBarWidth::Auto, 5, 1);
        }
    }
}

/// Allowed rectangle is the viewport itself: bars and the 1 px outline stay in
/// it. Exception: none expected; see the property below for the area fill.
fn drawn_outside(data: &Data, vp: Rectangle, lines: bool) -> u64 {
    let config = ChartConfig::<Rgb565> {
        margins: Margins::all(10),
        ..Default::default()
    };
    let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
    if lines {
        let mut c = AnimatedStackedLineChart::<Rgb565>::new();
        c.set_line_width(1);
        let _ = c.draw(data, &config, vp, &mut t);
    } else {
        let c = AnimatedStackedBarChart::<Rgb565>::new();
        let _ = c.draw(data, &config, vp, &mut t);
    }
    t.outside()
}

proptest! {
    #[test]
    fn nothing_outside_viewport(
        layers in equal_layers_strategy(),
        vp in bounded_adversarial_viewport(),
        lines in any::<bool>(),
    ) {
        prop_assert_eq!(drawn_outside(&build(&layers), vp, lines), 0);
    }
}

fn one_point_layers(ys: &[f32]) -> Data {
    let layers: Vec<Vec<Point2D>> = ys.iter().map(|&y| vec![Point2D::new(0.0, y)]).collect();
    build(&layers)
}

// Regression: a tiny negative cumulative over a zero maximum gave -inf, and
// `base_y - i32::MIN` overflowed in the bar draw path.
#[test]
fn bars_negative_stack_does_not_overflow() {
    let vp = Rectangle::new(Point::zero(), Size::new(40, 40));
    for ys in [
        [-1e-45f32, 0.0],
        [-1.0, -2.0],
        [f32::MIN, f32::MIN],
        [f32::MAX, f32::MAX],
    ] {
        let d = one_point_layers(&ys);
        assert_eq!(drawn_outside(&d, vp, false), 0);
    }
}

// Regression: Fixed(u32::MAX) bar width and a huge spacing overflowed `u32`
// arithmetic and drew far outside the viewport.
#[test]
fn bars_huge_width_and_spacing_are_clipped() {
    let vp = Rectangle::new(Point::zero(), Size::new(100, 100));
    let layers = [vec![
        Point2D::new(0.0, 1.0),
        Point2D::new(1.0, 2.0),
        Point2D::new(2.0, 3.0),
    ]];
    let d = build(&layers);
    for (w, sp) in [(u32::MAX, 0), (10, u32::MAX), (u32::MAX, u32::MAX)] {
        let mut bars = AnimatedStackedBarChart::<Rgb565>::new();
        bars.set_bar_width(StackedBarWidth::Fixed(w));
        bars.set_spacing(sp);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
        bars.draw(&d, &ChartConfig::default(), vp, &mut t).unwrap();
        t.assert_inside();
    }
}

// Regression: margins larger than the viewport or a viewport at i32::MAX
// overflowed when the draw area was computed.
#[test]
fn extreme_viewports_and_margins() {
    let d = one_point_layers(&[1.0, 2.0]);
    for top_left in [
        Point::new(i32::MAX, i32::MAX),
        Point::new(i32::MIN, i32::MIN),
        Point::new(i32::MAX - 5, 0),
    ] {
        for size in [Size::new(0, 0), Size::new(1, 1), Size::new(300, 300)] {
            for m in [Margins::all(u32::MAX), Margins::all(10), Margins::all(0)] {
                draw_both(
                    &d,
                    Rectangle::new(top_left, size),
                    m,
                    StackedBarWidth::Auto,
                    5,
                    1,
                );
            }
        }
    }
}

// Regression: thick outlines at coordinates near i32::MAX overflowed inside
// embedded-graphics; areas that far from the origin are now treated as empty.
#[test]
fn lines_near_i32_max() {
    let layers = vec![
        vec![
            Point2D::new(0.0, 1.0),
            Point2D::new(1.0, 5.0),
            Point2D::new(2.0, 2.0)
        ];
        3
    ];
    let d = build(&layers);
    let vp = Rectangle::new(
        Point::new(i32::MAX - 100, i32::MAX - 100),
        Size::new(100, 100),
    );
    draw_both(&d, vp, Margins::all(0), StackedBarWidth::Auto, 5, 3);
}

// Regression: a negative or NaN cumulative stack gave an `i32::MIN` y and the
// area fill scanned billions of rows; a zero-sized draw area gave x = -1.
#[test]
fn lines_negative_stack_and_empty_area() {
    let d = one_point_layers(&[-1e-45, 0.0]);
    let d2 = build(&vec![
        vec![
            Point2D::new(0.0, -1.0),
            Point2D::new(1.0, f32::MIN)
        ];
        2
    ]);
    for data in [&d, &d2] {
        for size in [Size::new(0, 0), Size::new(1, 1), Size::new(40, 40)] {
            let vp = Rectangle::new(Point::zero(), size);
            assert_eq!(drawn_outside(data, vp, true), 0);
        }
    }
}

// Regression: the area fill rounded the scan-line crossing through the math
// backend, which overflows the fixed-point types for coordinates this large.
#[test]
fn lines_far_from_origin_fill() {
    let d = build(&vec![
        vec![
            Point2D::new(0.0, 1.0),
            Point2D::new(1.0, 5.0),
            Point2D::new(2.0, 2.0)
        ];
        3
    ]);
    let vp = Rectangle::new(Point::new(500_000_000, -500_000_000), Size::new(60, 60));
    let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
    AnimatedStackedLineChart::<Rgb565>::new()
        .draw(&d, &ChartConfig::default(), vp, &mut t)
        .unwrap();
    t.assert_inside();
}

// Regression: NaN, infinite values and sums overflowing to infinity gave Ok
// with non-finite cumulative values.
#[cfg(any(feature = "floating-point", feature = "libm-math"))]
#[test]
fn cumulative_rejects_non_finite() {
    for ys in [
        [1.0, f32::NAN],
        [f32::NAN, 1.0],
        [1.0, f32::INFINITY],
        [f32::NEG_INFINITY, 1.0],
        [f32::MAX, f32::MAX],
        [f32::MIN, f32::MIN],
    ] {
        let d = one_point_layers(&ys);
        assert!(d.calculate_cumulative().is_err(), "{ys:?}");
    }
    assert!(one_point_layers(&[1.0, 2.0]).calculate_cumulative().is_ok());
}

fn clipping_stack() -> Data {
    let mut data = Data::new();
    data.add_layer(clipping_series(), "a", Rgb565::RED).unwrap();
    data.add_layer(clipping_series(), "b", Rgb565::BLUE)
        .unwrap();
    data
}

fn clipping_config() -> ChartConfig<Rgb565> {
    ChartConfig {
        background_color: Some(Rgb565::BLACK),
        margins: Margins::all(0),
        ..Default::default()
    }
}

#[test]
fn clipping_target_stacked() {
    let (data, config) = (clipping_stack(), clipping_config());
    let bars = AnimatedStackedBarChart::<Rgb565>::new();
    let lines = AnimatedStackedLineChart::<Rgb565>::new();
    assert_draws_clipped(CLIPPING_VIEWPORTS, |viewport, target| {
        let _ = bars.draw(&data, &config, viewport, target);
    });
    assert_draws_clipped(CLIPPING_VIEWPORTS, |viewport, target| {
        let _ = lines.draw(&data, &config, viewport, target);
    });
}
