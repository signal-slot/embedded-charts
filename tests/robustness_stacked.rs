//! Robustness properties for stacked bars and stacked lines/areas.
#![cfg(feature = "stacked-charts")]

mod robustness_support;

use embedded_charts::chart::traits::{Chart, ChartConfig, Margins};
use embedded_charts::chart::{
    AnimatedStackedBarChart, AnimatedStackedLineChart, StackedBarWidth, StackedData,
};
use embedded_charts::data::{series::StaticDataSeries, Point2D};
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};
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

/// Discards area fills and folds the outline pixels, in order, into a hash, so
/// that wide viewports stay cheap.
struct OutlineTarget {
    pixels: u64,
    hash: u64,
}

impl OutlineTarget {
    fn new() -> Self {
        Self { pixels: 0, hash: 0 }
    }
}

/// Large enough that the clip to the viewport keeps all of `OUTLINE_MARGIN`.
impl Dimensions for OutlineTarget {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::new_equal(-(1 << 29)), Size::new_equal(1 << 30))
    }
}

/// Room around the plot for the widest stroke: the chart is clipped to its
/// viewport, and these tests compare whole strokes.
const OUTLINE_MARGIN: u32 = 30_000;

impl DrawTarget for OutlineTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            self.pixels += 1;
            for v in [p.x, p.y] {
                self.hash = (self.hash ^ v as u32 as u64)
                    .wrapping_mul(0x0000_0100_0000_01b3)
                    .rotate_left(23);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, _: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// Outline of one layer from corner to corner of a `size` viewport.
fn corner_outline(size: Size, rising: bool, line_width: u32) -> OutlineTarget {
    let (first, last) = if rising { (0.0, 1.0) } else { (1.0, 0.0) };
    chart_outline(size, first, last, line_width)
}

/// Outline of one layer with two values in a `size` plot at the origin.
fn chart_outline(size: Size, first: f32, last: f32, line_width: u32) -> OutlineTarget {
    let data = build(&[vec![Point2D::new(0.0, first), Point2D::new(1.0, last)]]);
    let mut chart = AnimatedStackedLineChart::<Rgb565>::new();
    chart.set_line_width(line_width);
    let mut target = OutlineTarget::new();
    let config = ChartConfig {
        margins: Margins::all(OUTLINE_MARGIN),
        ..clipping_config()
    };
    let viewport = Rectangle::new(
        Point::new_equal(-(OUTLINE_MARGIN as i32)),
        size + Size::new_equal(2 * OUTLINE_MARGIN),
    );
    chart.draw(&data, &config, viewport, &mut target).unwrap();
    target
}

/// A line drawn by embedded-graphics alone; `None` if it overflows. Only a
/// build with overflow checks can tell.
fn plain_outline(start: Point, end: Point, line_width: u32) -> Option<OutlineTarget> {
    std::panic::catch_unwind(|| {
        let mut target = OutlineTarget::new();
        Line::new(start, end)
            .into_styled(PrimitiveStyle::with_stroke(Rgb565::RED, line_width))
            .draw(&mut target)
            .unwrap();
        target
    })
    .ok()
}

/// Draws the outline, and checks that one embedded-graphics can draw is
/// unchanged.
fn check_outline(size: Size, rising: bool, line_width: u32) {
    let drawn = corner_outline(size, rising, line_width);
    if line_width == 0 {
        assert_eq!(drawn.pixels, 0);
    }
    if cfg!(debug_assertions) {
        let (right, bottom) = (size.width as i32 - 1, size.height as i32 - 1);
        let (first, last) = if rising { (bottom, 0) } else { (0, bottom) };
        let (start, end) = (Point::new(0, first), Point::new(right, last));
        if let Some(plain) = plain_outline(start, end, line_width) {
            assert_eq!(
                (drawn.pixels, drawn.hash),
                (plain.pixels, plain.hash),
                "{size:?}, rising {rising}, width {line_width}"
            );
        }
    }
}

// Regression: embedded-graphics squares stroke width times length in `i32`,
// so an ordinary thick outline on a large display overflowed.
#[test]
fn lines_thick_outline_on_large_viewport() {
    for rising in [false, true] {
        let drawn = corner_outline(Size::new(1200, 800), rising, 20);
        assert!(drawn.pixels > 1200, "{} pixels", drawn.pixels);
    }
}

// A segment too long for any stroke is left out, not a panic.
#[test]
fn lines_outline_too_long_for_any_width() {
    for width in [0, 1, 20, u32::MAX] {
        let drawn = corner_outline(Size::new(1 << 30, 10), true, width);
        assert_eq!(drawn.pixels, 0);
    }
    assert!(corner_outline(Size::new(15_000, 1), true, 1).pixels > 0);
}

// Regression: embedded-graphics measures a segment without length as one pixel
// long, so its widest stroke is limited too. In a draw area one pixel wide,
// equal values share a pixel.
#[test]
fn lines_outline_without_length() {
    let size = Size::new(1, 10);
    for (line_width, drawn_width) in [
        (0, 0),
        (1, 1),
        (20, 20),
        (23_169, 23_169),
        (23_170, 11_585),
        (u32::MAX, 11_585),
    ] {
        let drawn = chart_outline(size, 1.0, 1.0, line_width);
        let plain = plain_outline(Point::zero(), Point::zero(), drawn_width).unwrap();
        assert_eq!(
            (drawn.pixels, drawn.hash),
            (plain.pixels, plain.hash),
            "width {line_width}"
        );
    }
}

fn outline_width_strategy() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(1u32),
        Just(20u32),
        Just(u32::MAX),
        1u32..64,
        any::<u32>(),
    ]
}

proptest! {
    #[test]
    fn lines_outline_any_width(
        width in prop_oneof![4 => 1u32..=1200, 1 => 1200u32..=50_000],
        height in 1u32..=800,
        rising in any::<bool>(),
        line_width in outline_width_strategy(),
    ) {
        check_outline(Size::new(width, height), rising, line_width);
    }

    // Around the widest stroke embedded-graphics can compute, where
    // `2 * line_width * length` is close to the square root of `i32::MAX`.
    #[test]
    fn lines_outline_at_the_limit(
        line_width in 1u32..100,
        permille in 940u32..1010,
        long in 0u32..=1000,
        short in 0u32..=1000,
        upright in any::<bool>(),
        rising in any::<bool>(),
    ) {
        let (long, short) = (long.max(short).max(1) as f32, long.min(short) as f32);
        let length = 46_340.0 * permille as f32 / 1000.0 / (2 * line_width + 1) as f32;
        let scale = length / long.hypot(short);
        let (long, short) = ((long * scale) as u32 + 1, (short * scale) as u32 + 1);
        let size = if upright { Size::new(short, long) } else { Size::new(long, short) };
        check_outline(size, rising, line_width);
    }
}

/// Ordinary-sized viewports that reach past `i32::MAX`.
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

/// Stacked bars in viewports reaching past `i32::MAX`, with and without a
/// background. The stacked charts draw no axes, borders or title.
#[test]
fn clipping_target_stacked_bars_past_limit() {
    let data = clipping_stack();
    for background_color in [None, Some(Rgb565::BLACK)] {
        for margins in [Margins::all(0), Margins::all(10)] {
            let config = ChartConfig {
                background_color,
                margins,
                ..Default::default()
            };
            for width in [
                StackedBarWidth::Auto,
                StackedBarWidth::Fixed(u32::MAX),
                StackedBarWidth::Percentage(1.0),
            ] {
                let mut bars = AnimatedStackedBarChart::<Rgb565>::new();
                bars.set_bar_width(width);
                assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                    bars.draw(&data, &config, viewport, target).unwrap();
                });
            }
        }
    }
}

/// Stacked areas and their outlines (the dots, for one point) in viewports
/// reaching past `i32::MAX`, with and without a background.
#[test]
fn clipping_target_stacked_lines_past_limit() {
    let mut one = Data::new();
    for (name, color) in [("a", Rgb565::RED), ("b", Rgb565::BLUE)] {
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        series.push(Point2D::new(0.0, 1.0)).unwrap();
        one.add_layer(series, name, color).unwrap();
    }
    let several = clipping_stack();
    for background_color in [None, Some(Rgb565::BLACK)] {
        for margins in [Margins::all(0), Margins::all(10)] {
            let config = ChartConfig {
                background_color,
                margins,
                ..Default::default()
            };
            for line_width in [0, 1, 2, 9, u32::MAX] {
                let mut lines = AnimatedStackedLineChart::<Rgb565>::new();
                lines.set_line_width(line_width);
                for data in [&several, &one] {
                    assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                        lines.draw(data, &config, viewport, target).unwrap();
                    });
                }
            }
        }
    }
}
