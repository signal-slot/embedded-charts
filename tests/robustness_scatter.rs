//! Robustness properties for the scatter and bubble chart: no panic for any
//! data, style or viewport, and no pixel outside the viewport.
#![cfg(feature = "scatter")]

mod robustness_support;

use embedded_charts::chart::{BorderStyle, LinePattern, *};
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

type Series = StaticDataSeries<Point2D, 256>;

fn series_from(pts: &[Point2D]) -> Series {
    let mut s = Series::new();
    for p in pts {
        let _ = s.push(*p);
    }
    s
}

fn shape() -> impl Strategy<Value = PointShape> {
    prop_oneof![
        Just(PointShape::Circle),
        Just(PointShape::Square),
        Just(PointShape::Diamond),
        Just(PointShape::Triangle),
        Just(PointShape::Cross),
        Just(PointShape::X),
        Just(PointShape::Star),
    ]
}

fn any_u32() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(1u32),
        Just(u32::MAX),
        Just(u32::MAX / 2),
        0u32..40,
        any::<u32>()
    ]
}

fn scaling() -> impl Strategy<Value = SizeScaling> {
    prop_oneof![
        Just(SizeScaling::Linear),
        Just(SizeScaling::SquareRoot),
        Just(SizeScaling::Logarithmic)
    ]
}

fn strategy_c() -> impl Strategy<Value = CollisionStrategy> {
    prop_oneof![
        Just(CollisionStrategy::Hide),
        Just(CollisionStrategy::Offset),
        Just(CollisionStrategy::Merge),
        Just(CollisionStrategy::None)
    ]
}

fn color_mapping() -> impl Strategy<Value = Option<ColorMapping<Rgb565>>> {
    let strat = prop_oneof![
        Just(ColorMappingStrategy::ValueBased),
        Just(ColorMappingStrategy::IndexBased),
        Just(ColorMappingStrategy::DistanceBased)
    ];
    prop_oneof![
        Just(None),
        (strat, 0usize..=16).prop_map(|(strategy, n)| {
            let mut colors = heapless::Vec::new();
            for i in 0..n {
                let _ = colors.push(Rgb565::new(i as u8, 0, 0));
            }
            Some(ColorMapping { colors, strategy })
        })
    ]
}

#[derive(Debug, Clone)]
struct Cfg {
    shape: PointShape,
    size: u32,
    border: Option<u32>,
    sizes: Option<(u32, u32, SizeScaling)>,
    colors: Option<ColorMapping<Rgb565>>,
    collision: Option<(u32, CollisionStrategy)>,
    connect: Option<u32>,
    margins: u32,
}

fn cfg() -> impl Strategy<Value = Cfg> {
    (
        shape(),
        any_u32(),
        proptest::option::of(any_u32()),
        proptest::option::of((any_u32(), any_u32(), scaling())),
        color_mapping(),
        proptest::option::of((any_u32(), strategy_c())),
        proptest::option::of(any_u32()),
        prop_oneof![Just(0u32), 0u32..30, Just(u32::MAX)],
    )
        .prop_map(
            |(shape, size, border, sizes, colors, collision, connect, margins)| Cfg {
                shape,
                size,
                border,
                sizes,
                colors,
                collision,
                connect,
                margins,
            },
        )
}

/// Keeps the per-point cost small for properties that draw many points; huge
/// sizes are covered by the properties with few points.
fn bounded(mut c: Cfg) -> Cfg {
    c.size = c.size.min(48);
    c.border = c.border.map(|b| b.min(8));
    c.sizes = c.sizes.map(|(a, b, s)| (a.min(48), b.min(48), s));
    c.collision = c.collision.map(|(d, s)| (d.min(64), s));
    c.connect = c.connect.map(|w| w.min(8));
    c
}

fn build(c: &Cfg) -> ScatterChart<Rgb565> {
    let mut b = ScatterChart::<Rgb565>::builder()
        .point_shape(c.shape)
        .point_size(c.size)
        .margins(Margins::all(c.margins));
    if let Some(w) = c.border {
        b = b.point_border(BorderStyle {
            color: Rgb565::WHITE,
            width: w,
        });
    }
    if let Some((min_size, max_size, scaling)) = c.sizes {
        b = b.with_size_mapping(SizeMapping {
            min_size,
            max_size,
            scaling,
        });
    }
    if let Some(m) = c.colors.clone() {
        b = b.with_color_mapping(m);
    }
    if let Some((min_distance, strategy)) = c.collision {
        b = b.with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance,
            strategy,
        });
    }
    if let Some(width) = c.connect {
        b = b.with_connections(ConnectionStyle {
            color: Rgb565::GREEN,
            width,
            pattern: LinePattern::Solid,
        });
    }
    b.build().unwrap()
}

fn draw(
    chart: &ScatterChart<Rgb565>,
    pts: &[Point2D],
    vp: Rectangle,
    allowed: Option<Rectangle>,
) -> Option<RecordingTarget<Rgb565>> {
    let s = series_from(pts);
    let mut t = match allowed {
        Some(a) => RecordingTarget::<Rgb565>::with_allowed(a),
        None => RecordingTarget::<Rgb565>::new(),
    };
    let _ = chart.draw(&s, chart.config(), vp, &mut t);
    Some(t)
}

fn vp40() -> Rectangle {
    Rectangle::new(Point::new(0, 0), Size::new(40, 40))
}

#[test]
fn regression_huge_marker_size_does_not_overflow() {
    let chart = ScatterChart::<Rgb565>::builder()
        .point_size(u32::MAX)
        .margins(Margins::all(0))
        .build()
        .unwrap();
    for shape in [PointShape::Circle, PointShape::Square, PointShape::Cross] {
        let mut c = ScatterChart::<Rgb565>::builder()
            .point_shape(shape)
            .point_size(u32::MAX)
            .margins(Margins::all(0))
            .build()
            .unwrap();
        let _ = &mut c;
        draw(&c, &[Point2D::new(f32::NAN, f32::NAN)], vp40(), None);
    }
    draw(&chart, &[Point2D::new(1.0, 1.0)], vp40(), None);
}

#[test]
fn regression_huge_connection_width() {
    let chart = ScatterChart::<Rgb565>::builder()
        .with_connections(ConnectionStyle {
            color: Rgb565::GREEN,
            width: u32::MAX,
            pattern: LinePattern::Solid,
        })
        .point_size(0)
        .margins(Margins::all(0))
        .build()
        .unwrap();
    draw(
        &chart,
        &[Point2D::new(1.0, 1.0), Point2D::new(2.0, 2.0)],
        vp40(),
        None,
    );
}

#[test]
fn regression_connection_next_to_i32_max() {
    let chart = ScatterChart::<Rgb565>::builder()
        .with_connections(ConnectionStyle {
            color: Rgb565::GREEN,
            width: 1,
            pattern: LinePattern::Solid,
        })
        .point_size(0)
        .margins(Margins::all(u32::MAX))
        .build()
        .unwrap();
    draw(
        &chart,
        &[Point2D::new(1.0, 1.0), Point2D::new(2.0, 2.0)],
        vp40(),
        None,
    );
    let vp = Rectangle::new(Point::new(i32::MAX - 5, i32::MAX - 5), Size::new(5, 5));
    draw(
        &chart,
        &[Point2D::new(1.0, 1.0), Point2D::new(2.0, 2.0)],
        vp,
        None,
    );
}

#[test]
fn regression_connection_segment_length_overflow() {
    let chart = ScatterChart::<Rgb565>::builder()
        .with_connections(ConnectionStyle {
            color: Rgb565::GREEN,
            width: 1,
            pattern: LinePattern::Solid,
        })
        .point_size(0)
        .margins(Margins::all(0))
        .build()
        .unwrap();
    let vp = Rectangle::new(
        Point::new(i32::MIN, i32::MIN),
        Size::new(u32::MAX, u32::MAX),
    );
    draw(
        &chart,
        &[Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0)],
        vp,
        None,
    );
}

#[test]
fn regression_distance_color_mapping_large_values() {
    let mut colors = heapless::Vec::new();
    for i in 0..4u8 {
        colors.push(Rgb565::new(i, 0, 0)).unwrap();
    }
    let chart = ScatterChart::<Rgb565>::builder()
        .with_color_mapping(ColorMapping {
            colors,
            strategy: ColorMappingStrategy::DistanceBased,
        })
        .build()
        .unwrap();
    let pts = [
        Point2D::new(1.0e9, 1.0e9),
        Point2D::new(f32::MAX, f32::MIN),
        Point2D::new(f32::NAN, 3.0),
    ];
    draw(&chart, &pts, vp40(), None);
}

#[test]
fn regression_thick_connection_accumulator_overflow() {
    // embedded-graphics squares an accumulator that grows with the segment
    // length: long thick segments overflowed `i32` there.
    for width in [1u32, 2, 3, 16, 512] {
        let chart = ScatterChart::<Rgb565>::builder()
            .with_connections(ConnectionStyle {
                color: Rgb565::GREEN,
                width,
                pattern: LinePattern::Solid,
            })
            .point_size(0)
            .margins(Margins::all(0))
            .build()
            .unwrap();
        for side in [100u32, 2000, 8000, 8192, 9000, 16_000, 30_000] {
            let vp = Rectangle::new(Point::new(0, 0), Size::new(side, side));
            let pts = [Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0)];
            // the target is not clipped: keep the pixel count in check
            if width <= 3 || side <= 2000 {
                draw(&chart, &pts, vp, None);
            }
        }
    }
}

#[test]
fn regression_huge_margins_do_not_overflow() {
    let m = Margins::new(u32::MAX, u32::MAX, u32::MAX, u32::MAX);
    let r = m.apply_to(Rectangle::new(
        Point::new(i32::MAX, i32::MIN),
        Size::new(5, 5),
    ));
    assert_eq!(r.size, Size::zero());
    assert_eq!(m.horizontal(), u32::MAX);
}

#[test]
fn regression_marker_at_extreme_coordinates() {
    // Huge margins push the drawing area to i32::MAX; the marker extent must
    // not overflow inside embedded-graphics.
    let chart = ScatterChart::<Rgb565>::builder()
        .margins(Margins::all(u32::MAX))
        .point_border(BorderStyle {
            color: Rgb565::WHITE,
            width: u32::MAX,
        })
        .build()
        .unwrap();
    draw(&chart, &[Point2D::new(1.0, 2.0)], vp40(), None);
}

#[test]
fn regression_drawing_area_at_i32_edge() {
    let chart = ScatterChart::<Rgb565>::builder()
        .margins(Margins::all(0))
        .point_size(2)
        .build()
        .unwrap();
    let pts = [Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0)];
    for (x, y) in [
        (i32::MAX - 3, i32::MAX - 3),
        (i32::MIN, i32::MIN),
        (i32::MAX, 0),
    ] {
        let vp = Rectangle::new(Point::new(x, y), Size::new(u32::MAX, u32::MAX));
        draw(&chart, &pts, vp, None);
    }
}

#[test]
fn regression_reversed_size_range() {
    let chart = ScatterChart::<Rgb565>::builder()
        .with_size_mapping(SizeMapping {
            min_size: 20,
            max_size: 4,
            scaling: SizeScaling::Linear,
        })
        .build()
        .unwrap();
    let pts = [Point2D::new(0.0, 0.0), Point2D::new(1.0, 5.0)];
    draw(&chart, &pts, vp40(), None);
}

#[test]
fn regression_marker_doubled_coordinates_overflow() {
    // embedded-graphics' Circle doubles the coordinates: a centre beyond
    // i32::MAX / 2 overflowed even with a small marker.
    let chart = ScatterChart::<Rgb565>::new();
    let vp = Rectangle::new(Point::new(i32::MAX / 2 + 100, 0), Size::new(50, 50));
    draw(
        &chart,
        &[Point2D::new(1.0, 1.0), Point2D::new(2.0, 2.0)],
        vp,
        None,
    );
    let vp = Rectangle::new(Point::new(i32::MIN + 5, i32::MIN + 5), Size::new(50, 50));
    draw(
        &chart,
        &[Point2D::new(1.0, 1.0), Point2D::new(2.0, 2.0)],
        vp,
        None,
    );
}

#[test]
fn regression_connection_segment_at_extreme_bounds() {
    let chart = ScatterChart::<Rgb565>::builder()
        .with_connections(ConnectionStyle {
            color: Rgb565::GREEN,
            width: 1,
            pattern: LinePattern::Solid,
        })
        .margins(Margins::all(0))
        .build()
        .unwrap();
    let vp = Rectangle::new(
        Point::new(i32::MAX - 20, i32::MAX - 20),
        Size::new(100, 100),
    );
    draw(
        &chart,
        &[Point2D::new(1.0, 1.0), Point2D::new(2.0, 2.0)],
        vp,
        None,
    );
}

#[test]
fn regression_empty_color_palette() {
    for strategy in [
        ColorMappingStrategy::ValueBased,
        ColorMappingStrategy::IndexBased,
        ColorMappingStrategy::DistanceBased,
    ] {
        let chart = ScatterChart::<Rgb565>::builder()
            .with_color_mapping(ColorMapping {
                colors: heapless::Vec::new(),
                strategy,
            })
            .build()
            .unwrap();
        let pts = [Point2D::new(1.0, 1.0), Point2D::new(2.0, 3.0)];
        let t = draw(&chart, &pts, vp40(), None).unwrap();
        assert!(t.pixels() > 0);
    }
}

#[test]
fn regression_collision_distance_overflow() {
    for strategy in [
        CollisionStrategy::Hide,
        CollisionStrategy::Offset,
        CollisionStrategy::Merge,
        CollisionStrategy::None,
    ] {
        let chart = ScatterChart::<Rgb565>::builder()
            .point_size(u32::MAX)
            .with_collision_detection(CollisionSettings {
                enabled: true,
                min_distance: u32::MAX,
                strategy,
            })
            .margins(Margins::all(0))
            .build()
            .unwrap();
        let pts = [Point2D::new(1.0, 1.0), Point2D::new(2.0, 2.0)];
        draw(&chart, &pts, vp40(), None);
        // far apart on screen: the coordinate difference exceeds i32::MAX
        let vp = Rectangle::new(
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
        );
        draw(&chart, &pts, vp, None);
    }
}

#[test]
fn collision_hide_still_hides_close_points() {
    let chart = ScatterChart::<Rgb565>::builder()
        .point_size(6)
        .with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: 5,
            strategy: CollisionStrategy::Hide,
        })
        .margins(Margins::all(0))
        .build()
        .unwrap();
    let one = draw(&chart, &[Point2D::new(0.0, 0.0)], vp40(), None).unwrap();
    let two = draw(
        &chart,
        &[Point2D::new(0.0, 0.0), Point2D::new(0.0, 0.0)],
        vp40(),
        None,
    )
    .unwrap();
    assert_eq!(one.pixels(), two.pixels());
}

proptest! {
    #[test]
    fn adversarial_everything(c in cfg(), pts in series_of(0..40), vp in adversarial_viewport()) {
        draw(&build(&c), &pts, vp, None);
    }

    #[test]
    fn adversarial_viewport_only(pts in series_of(1..20), vp in adversarial_viewport()) {
        draw(&ScatterChart::<Rgb565>::new(), &pts, vp, None);
    }

    #[test]
    fn all_equal_points(c in cfg().prop_map(bounded), pts in all_equal_series(1..60), vp in normal_viewport()) {
        draw(&build(&c), &pts, vp, None);
    }

    #[test]
    fn single_point_and_empty(c in cfg(), p in adversarial_point(), vp in adversarial_viewport()) {
        let chart = build(&c);
        draw(&chart, &[], vp, None);
        draw(&chart, &[p], vp, None);
    }

    #[test]
    fn identical_clustered_points_full_capacity(c in cfg().prop_map(bounded), p in adversarial_point(), vp in normal_viewport()) {
        let pts = [p; 256];
        draw(&build(&c), &pts, vp, None);
    }

    #[test]
    fn push_past_capacity_is_err(p in adversarial_point()) {
        let mut s = Series::new();
        for _ in 0..256 {
            prop_assert!(s.push(p).is_ok());
        }
        prop_assert!(s.push(p).is_err());
    }

    // Exception: connection lines and anti-aliasing are not clipped to the
    // viewport by the chart itself, and the point markers may overhang the
    // viewport edge by half their size, so this property pins the default
    // style (no connections, no border, small markers, finite data).
    #[test]
    fn default_style_stays_inside_viewport(
        pts in proptest::collection::vec((-1.0e6f32..1.0e6, -1.0e6f32..1.0e6), 1..40),
        vp in normal_viewport(),
        size in 0u32..8,
    ) {
        let pts: Vec<Point2D> = pts.into_iter().map(|(x, y)| Point2D::new(x, y)).collect();
        let chart = ScatterChart::<Rgb565>::builder()
            .point_size(size)
            .margins(Margins::all(0))
            .build()
            .unwrap();
        // markers are centred inside the viewport and extend by `size`
        let pad = size as i32 + 1;
        let allowed = Rectangle::new(
            vp.top_left - Point::new(pad, pad),
            Size::new(vp.size.width + 2 * pad as u32, vp.size.height + 2 * pad as u32),
        );
        let t = draw(&chart, &pts, vp, Some(allowed)).unwrap();
        t.assert_inside();
    }
}

#[cfg(feature = "anti-aliasing")]
proptest! {
    #[test]
    fn anti_aliased_markers(
        size in any_u32(),
        border in proptest::option::of(any_u32()),
        pts in series_of(0..20),
        vp in adversarial_viewport(),
    ) {
        let mut b = ScatterChart::<Rgb565>::builder()
            .anti_alias(Rgb565::BLACK)
            .point_size(size);
        if let Some(w) = border {
            b = b.point_border(BorderStyle { color: Rgb565::WHITE, width: w });
        }
        draw(&b.build().unwrap(), &pts, vp, None);
    }
}

/// Ordinary-sized viewports next to the last `i32` coordinate, and one wider
/// than `i32` holds.
const BACKGROUND_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (0, 0, 240, 240),
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
    (0, 0, u32::MAX, 240),
    (0, 0, 240, u32::MAX),
];

#[test]
fn regression_background_fill_next_to_i32_max() {
    for shape in [
        PointShape::Circle,
        PointShape::Square,
        PointShape::Diamond,
        PointShape::Triangle,
    ] {
        let chart = ScatterChart::<Rgb565>::builder()
            .point_shape(shape)
            .background_color(Rgb565::BLUE)
            .build()
            .unwrap();
        let data: Series = clipping_series();
        assert_draws_clipped(BACKGROUND_VIEWPORTS, |viewport, target| {
            let _ = chart.draw(&data, chart.config(), viewport, target);
        });
    }
}

/// The marker sizes for three points with these y values, taken from the width
/// of the square drawn for each, from left to right.
#[cfg(any(feature = "floating-point", feature = "libm-math"))]
fn bubble_sizes(ys: [f32; 3]) -> [u32; 3] {
    let chart = ScatterChart::<Rgb565>::builder()
        .point_shape(PointShape::Square)
        .with_size_mapping(SizeMapping {
            min_size: 4,
            max_size: 40,
            scaling: SizeScaling::Linear,
        })
        .margins(Margins::all(30))
        .build()
        .unwrap();
    let pts = [0, 1, 2].map(|i| Point2D::new(i as f32, ys[i]));
    // The margins keep the markers whole, each in its own third of the width.
    let viewport = Rectangle::new(Point::zero(), Size::new_equal(360));
    let mut display = Columns([None; 3]);
    chart
        .draw(&series_from(&pts), chart.config(), viewport, &mut display)
        .unwrap();
    display.0.map(|range| {
        let (left, right, _) = range.expect("a marker in every third");
        (right - left + 1) as u32
    })
}

/// The leftmost and rightmost pixel drawn in each third of 360 pixels, and the
/// colour of the last one.
#[cfg(any(feature = "floating-point", feature = "libm-math"))]
struct Columns([Option<(i32, i32, Rgb565)>; 3]);

#[cfg(any(feature = "floating-point", feature = "libm-math"))]
impl embedded_graphics::geometry::OriginDimensions for Columns {
    fn size(&self) -> Size {
        Size::new_equal(360)
    }
}

#[cfg(any(feature = "floating-point", feature = "libm-math"))]
impl embedded_graphics::draw_target::DrawTarget for Columns {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = embedded_graphics::Pixel<Rgb565>>,
    {
        for embedded_graphics::Pixel(p, color) in pixels {
            let column = (p.x / 120).clamp(0, 2) as usize;
            let (left, right, last) = self.0[column].get_or_insert((p.x, p.x, color));
            *left = (*left).min(p.x);
            *right = (*right).max(p.x);
            *last = color;
        }
        Ok(())
    }
}

#[cfg(any(feature = "floating-point", feature = "libm-math"))]
#[test]
fn regression_bubble_sizes_over_the_whole_f32_range() {
    assert_eq!(bubble_sizes([0.0, 50.0, 100.0]), [4, 22, 40]);
    assert_eq!(bubble_sizes([f32::MIN, 0.0, f32::MAX]), [4, 22, 40]);
}

/// The colour drawn in each third of 360 pixels, from left to right, for three
/// points with these y values and `ValueBased` colours.
#[cfg(any(feature = "floating-point", feature = "libm-math"))]
fn value_colors(ys: [f32; 3]) -> [Rgb565; 3] {
    let mut colors = heapless::Vec::new();
    colors
        .extend_from_slice(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE])
        .unwrap();
    let chart = ScatterChart::<Rgb565>::builder()
        .point_shape(PointShape::Square)
        .with_color_mapping(ColorMapping {
            strategy: ColorMappingStrategy::ValueBased,
            colors,
        })
        .margins(Margins::all(30))
        .build()
        .unwrap();
    let pts = [0, 1, 2].map(|i| Point2D::new(i as f32, ys[i]));
    let viewport = Rectangle::new(Point::zero(), Size::new_equal(360));
    let mut display = Columns([None; 3]);
    chart
        .draw(&series_from(&pts), chart.config(), viewport, &mut display)
        .unwrap();
    display
        .0
        .map(|drawn| drawn.expect("a marker in every third").2)
}

#[cfg(any(feature = "floating-point", feature = "libm-math"))]
#[test]
fn regression_value_colors_over_the_whole_f32_range() {
    let expected = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE];
    assert_eq!(value_colors([0.0, 50.0, 100.0]), expected);
    assert_eq!(value_colors([f32::MIN, 0.0, f32::MAX]), expected);
}
