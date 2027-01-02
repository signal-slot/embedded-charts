//! Robustness properties for axes, scales (incl. log), ticks, ranges and
//! grids (`src/axes/**`, `src/grid/**`): no panic, no overflow and no hang
//! for adversarial ranges, tick counts, styles and viewports.
//!
//! Drawing goes into [`DisplayTarget`], an in-memory target whose bounding
//! box is a small "display"; it clips `fill_solid` to that box the way a
//! display driver does (`Rectangle::intersection`), so that a viewport
//! billions of pixels wide stays cheap to draw and an area that
//! embedded-graphics cannot represent is caught.
//!
//! Intended exceptions to the "nothing outside the viewport" check: axis tick
//! marks and labels are drawn outside the plot viewport by design (below a
//! bottom axis, left of a left axis), so only grid lines are checked, with a
//! slack of the line width.
#![allow(clippy::field_reassign_with_default)]

mod robustness_support;

use embedded_charts::axes::{
    traits::{Axis, TickGenerator},
    AxisOrientation, AxisPosition, AxisStyle, CustomAxisBuilder, LinearAxis, LinearAxisBuilder,
    LinearTickGenerator, TickStyle,
};
use embedded_charts::grid::{
    CustomGrid, CustomGridBuilder, Grid, GridOrientation, GridSpacing, GridStyle, GridSystem,
    LinearGrid, MajorGridStyle, TickAlignedGrid, TickBasedGrid,
};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    Pixel,
};
use proptest::prelude::*;
use robustness_support::*;

/// Edge length of the simulated display.
const DISPLAY: u32 = 512;

/// In-memory target with a `DISPLAY`-sized bounding box at the origin. It
/// counts every pixel it is given (also those off the display) and, if an
/// allowed rectangle is set, those outside it.
struct DisplayTarget {
    allowed: Option<(i64, i64, i64, i64)>,
    pixels: u64,
    outside: u64,
    first_outside: Option<Point>,
}

impl DisplayTarget {
    fn new() -> Self {
        Self {
            allowed: None,
            pixels: 0,
            outside: 0,
            first_outside: None,
        }
    }

    /// Also count pixels outside `r` grown by `slack` on every side.
    fn with_allowed(r: Rectangle, slack: i64) -> Self {
        let x0 = r.top_left.x as i64 - slack;
        let y0 = r.top_left.y as i64 - slack;
        Self {
            allowed: Some((
                x0,
                y0,
                r.top_left.x as i64 + r.size.width as i64 + slack,
                r.top_left.y as i64 + r.size.height as i64 + slack,
            )),
            ..Self::new()
        }
    }

    fn assert_inside(&self) {
        assert_eq!(
            self.outside, 0,
            "{} pixel(s) outside {:?}, first at {:?}",
            self.outside, self.allowed, self.first_outside
        );
    }

    fn record(&mut self, p: Point) {
        self.pixels += 1;
        if let Some((x0, y0, x1, y1)) = self.allowed {
            let (x, y) = (p.x as i64, p.y as i64);
            if x < x0 || y < y0 || x >= x1 || y >= y1 {
                self.outside += 1;
                self.first_outside.get_or_insert(p);
            }
        }
    }
}

impl OriginDimensions for DisplayTarget {
    fn size(&self) -> Size {
        Size::new(DISPLAY, DISPLAY)
    }
}

impl DrawTarget for DisplayTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            self.record(p);
        }
        Ok(())
    }

    /// Clips with `Rectangle::intersection`, as a display driver does: an
    /// area whose far edge does not fit `i32` panics here (debug build) just
    /// as it would on a real display, and a huge area costs nothing.
    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        let visible = area.intersection(&self.bounding_box());
        for p in visible.points() {
            self.record(p);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Strategies
// ---------------------------------------------------------------------------

fn orientation() -> impl Strategy<Value = AxisOrientation> {
    prop_oneof![
        Just(AxisOrientation::Horizontal),
        Just(AxisOrientation::Vertical)
    ]
}

fn position() -> impl Strategy<Value = AxisPosition> {
    prop_oneof![
        Just(AxisPosition::Bottom),
        Just(AxisPosition::Top),
        Just(AxisPosition::Left),
        Just(AxisPosition::Right),
    ]
}

fn grid_orientation() -> impl Strategy<Value = GridOrientation> {
    prop_oneof![
        Just(GridOrientation::Horizontal),
        Just(GridOrientation::Vertical)
    ]
}

fn pattern() -> impl Strategy<Value = LinePattern> {
    prop_oneof![
        Just(LinePattern::Solid),
        Just(LinePattern::Dashed),
        Just(LinePattern::Dotted),
        Just(LinePattern::DashDot),
        Just(LinePattern::Custom),
    ]
}

/// Lengths, widths, offsets and counts: small, and the `u32` extremes.
fn big_u32() -> impl Strategy<Value = u32> {
    prop_oneof![
        4 => 0u32..16,
        1 => Just(u32::MAX),
        1 => Just(u32::MAX / 2),
        1 => Just(i32::MAX as u32),
        1 => any::<u32>(),
    ]
}

/// Tick counts: 0, 1, small and huge.
fn tick_count() -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(1usize),
        2usize..40,
        Just(usize::MAX),
        any::<usize>(),
    ]
}

/// Any `i32`, with the extremes weighted up.
fn any_i32() -> impl Strategy<Value = i32> {
    prop_oneof![
        Just(i32::MIN),
        Just(i32::MAX),
        Just(0),
        -1000i32..1000,
        any::<i32>(),
    ]
}

/// Ranges the integer-scaled backends can still represent (no NaN or inf):
/// zero, inverted and ordinary ranges.
fn moderate_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        Just(0.0f32),
        Just(1.0f32),
        -1000.0f32..1000.0,
        -1.0e6f32..1.0e6,
    ]
}

/// A line style with an adversarial width and pattern.
fn line_style() -> impl Strategy<Value = LineStyle<Rgb565>> {
    (big_u32(), pattern()).prop_map(|(w, p)| LineStyle::solid(Rgb565::RED).width(w).pattern(p))
}

/// An axis style with adversarial tick lengths, widths and label offset.
fn axis_style() -> impl Strategy<Value = AxisStyle<Rgb565>> {
    (
        line_style(),
        big_u32(),
        big_u32(),
        big_u32(),
        big_u32(),
        line_style(),
        big_u32(),
    )
        .prop_map(|(axis_line, mj_len, mj_w, mn_len, mn_w, grid, offset)| {
            AxisStyle::new()
                .with_axis_line(axis_line)
                .with_major_ticks(TickStyle::new(Rgb565::BLACK, mj_len).with_width(mj_w))
                .with_minor_ticks(TickStyle::new(Rgb565::BLACK, mn_len).with_width(mn_w))
                .with_grid_lines(grid)
                .with_label_offset(offset)
        })
}

fn tick_generator() -> impl Strategy<Value = LinearTickGenerator> {
    (tick_count(), prop::option::of(tick_count())).prop_map(|(n, minor)| {
        let g = LinearTickGenerator::new(n);
        match minor {
            Some(r) => g.with_minor_ticks(r),
            None => g,
        }
    })
}

fn grid_style() -> impl Strategy<Value = GridStyle<Rgb565>> {
    line_style().prop_map(|l| GridStyle::new().with_major(MajorGridStyle::new(l)))
}

fn grid_spacing() -> impl Strategy<Value = GridSpacing> {
    prop_oneof![
        big_u32().prop_map(GridSpacing::Pixels),
        adversarial_f32().prop_map(GridSpacing::DataUnits),
        Just(GridSpacing::Auto),
    ]
}

/// Viewports at extreme coordinates and with extreme sizes, plus ordinary
/// ones on the display.
fn viewport() -> impl Strategy<Value = Rectangle> {
    prop_oneof![
        3 => adversarial_viewport(),
        1 => normal_viewport(),
    ]
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Draw everything an axis can draw, and use every query on it.
fn exercise_axis<T: embedded_charts::axes::AxisValue>(
    axis: &LinearAxis<T, Rgb565>,
    viewport: Rectangle,
    chart_area: Rectangle,
    probe: T,
    coordinate: i32,
) {
    let mut t = DisplayTarget::new();
    let _ = axis.draw(viewport, &mut t);
    let _ = axis.draw_axis_only(viewport, &mut t);
    let _ = axis.draw_grid_lines(viewport, chart_area, &mut t);
    let _ = axis.transform_value(probe, viewport);
    let _ = axis.transform_value(axis.min(), viewport);
    let _ = axis.transform_value(axis.max(), viewport);
    let _ = axis.inverse_transform(coordinate, viewport);
    let _ = axis.required_space();
}

fn f32_axis(
    min: f32,
    max: f32,
    o: AxisOrientation,
    p: AxisPosition,
    style: AxisStyle<Rgb565>,
    gen: LinearTickGenerator,
) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(min, max, o, p)
        .with_style(style)
        .with_tick_generator(gen)
        .show_grid(true)
}

// ---------------------------------------------------------------------------
// Regression tests (one per fix)
// ---------------------------------------------------------------------------

/// The axis line, tick marks and grid lines computed `origin + size - 1`
/// and `position ± length` in plain `i32` and overflowed for a viewport at
/// the edge of the `i32` range or a huge tick length or label offset.
#[test]
fn regression_axis_edges_saturate() {
    let style = AxisStyle::new()
        .with_major_ticks(TickStyle::new(Rgb565::BLACK, u32::MAX))
        .with_minor_ticks(TickStyle::new(Rgb565::BLACK, u32::MAX))
        .with_label_offset(u32::MAX);
    for (o, p) in [
        (AxisOrientation::Horizontal, AxisPosition::Bottom),
        (AxisOrientation::Horizontal, AxisPosition::Top),
        (AxisOrientation::Vertical, AxisPosition::Left),
        (AxisOrientation::Vertical, AxisPosition::Right),
    ] {
        let axis = LinearAxis::<i32, Rgb565>::new(0, 10, o, p)
            .with_style(style)
            .show_labels(false)
            .show_grid(true);
        for vp in [
            Rectangle::new(Point::new(i32::MAX - 5, i32::MAX - 5), Size::new(100, 100)),
            Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(100, 100)),
            Rectangle::new(
                Point::new(i32::MAX, i32::MAX),
                Size::new(u32::MAX, u32::MAX),
            ),
        ] {
            let mut t = DisplayTarget::new();
            let _ = axis.draw(vp, &mut t);
            let _ = axis.draw_grid_lines(vp, vp, &mut t);
            let _ = axis.transform_value(i32::MIN, vp);
            let _ = axis.inverse_transform(i32::MIN, vp);
        }
    }
}

/// `transform_value` added `normalized * (size - 1)` to the origin in `i32`
/// (and halved `size as i32` for a zero range), overflowing for viewports at
/// the `i32` limits and for values far outside the axis range.
#[test]
fn regression_transform_value_saturates() {
    let vps = [
        Rectangle::new(
            Point::new(i32::MAX, i32::MAX),
            Size::new(u32::MAX, u32::MAX),
        ),
        Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(1, 1)),
        Rectangle::new(Point::new(0, 0), Size::new(u32::MAX, u32::MAX)),
    ];
    for o in [AxisOrientation::Horizontal, AxisOrientation::Vertical] {
        for (min, max) in [(0, 10), (5, 5), (i32::MIN, i32::MAX), (10, 0)] {
            let axis = LinearAxis::<i32, Rgb565>::new(min, max, o, AxisPosition::Bottom);
            for vp in vps {
                for v in [i32::MIN, 0, i32::MAX] {
                    let _ = axis.transform_value(v, vp);
                }
                for c in [i32::MIN, 0, i32::MAX] {
                    let _ = axis.inverse_transform(c, vp);
                }
            }
        }
    }
}

/// `required_space` summed the axis line width, tick length, label offset
/// and font size in plain `u32` and overflowed for huge styles.
#[test]
fn regression_required_space_saturates() {
    let style = AxisStyle::new()
        .with_axis_line(LineStyle::solid(Rgb565::BLACK).width(u32::MAX))
        .with_major_ticks(TickStyle::new(Rgb565::BLACK, u32::MAX))
        .with_label_offset(u32::MAX);
    let axis =
        LinearAxis::<i32, Rgb565>::new(0, 10, AxisOrientation::Horizontal, AxisPosition::Bottom)
            .with_style(style);
    assert_eq!(axis.required_space(), u32::MAX);
}

/// An empty viewport still got an axis line, ticks and labels around it, and
/// grid lines were drawn across an empty chart area.
#[test]
fn regression_empty_viewport_draws_nothing() {
    let style = AxisStyle::new().with_grid_lines(LineStyle::solid(Rgb565::BLACK));
    let plot = Rectangle::new(Point::new(100, 100), Size::new(50, 50));
    for (o, p) in [
        (AxisOrientation::Horizontal, AxisPosition::Bottom),
        (AxisOrientation::Horizontal, AxisPosition::Top),
        (AxisOrientation::Vertical, AxisPosition::Left),
        (AxisOrientation::Vertical, AxisPosition::Right),
    ] {
        let axis = LinearAxis::<i32, Rgb565>::new(0, 10, o, p)
            .with_style(style)
            .show_grid(true);
        for size in [Size::new(0, 0), Size::new(0, 50), Size::new(50, 0)] {
            let empty = Rectangle::new(plot.top_left, size);
            let mut t = DisplayTarget::new();
            axis.draw(empty, &mut t).unwrap();
            axis.draw_axis_only(empty, &mut t).unwrap();
            axis.draw_grid_lines(empty, plot, &mut t).unwrap();
            axis.draw_grid_lines(plot, empty, &mut t).unwrap();
            assert_eq!(t.pixels, 0, "{o:?} {p:?} {size:?}");
        }
    }
}

/// Grid line positions (`start + spacing`, then `+= spacing`) and the far
/// end of each grid line (`origin + size`) were computed in `i32` and
/// overflowed for a huge spacing or a viewport at the `i32` limits.
#[test]
fn regression_grid_positions_saturate() {
    let vps = [
        Rectangle::new(Point::new(i32::MAX - 5, i32::MAX - 5), Size::new(100, 100)),
        Rectangle::new(
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
        ),
        Rectangle::new(Point::new(0, 0), Size::new(u32::MAX, u32::MAX)),
    ];
    for o in [GridOrientation::Horizontal, GridOrientation::Vertical] {
        for vp in vps {
            for spacing in [
                GridSpacing::Pixels(u32::MAX),
                GridSpacing::Pixels(i32::MAX as u32 + 1),
                GridSpacing::Pixels(1),
                GridSpacing::Auto,
            ] {
                let g = LinearGrid::<Rgb565>::new(o, spacing);
                let mut t = DisplayTarget::new();
                let _ = g.draw(vp, &mut t);
                assert!(g.calculate_positions(vp).len() <= 64);
            }
            let g = TickBasedGrid::<i32, Rgb565>::new(o);
            let mut t = DisplayTarget::new();
            let _ = g.draw(vp, &mut t);
            let _ = g.calculate_positions(vp);
            let g = CustomGrid::<Rgb565>::new(o).with_lines(&[i32::MIN, 0, i32::MAX]);
            let _ = g.draw(vp, &mut t);
            let axis = LinearAxis::<i32, Rgb565>::new(
                0,
                10,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            );
            let _ = TickBasedGrid::<i32, Rgb565>::new(o).draw_with_axis(vp, &axis, &mut t);
            let _ =
                GridSystem::<Rgb565>::new().draw_with_axes(vp, Some(&axis), Some(&axis), &mut t);
        }
    }
}

/// `CustomGridBuilder::evenly_spaced` computed `end - start` and
/// `start + i * step` in `i32` (overflow), divided by `(count - 1) as i32`
/// (zero for `count == 2^32 + 1` on 64-bit) and looped `count` times even
/// when only 64 lines fit.
#[test]
fn regression_evenly_spaced_grid() {
    for (start, end, count) in [
        (i32::MIN, i32::MAX, 3usize),
        (i32::MAX, i32::MIN, 64),
        (0, 100, usize::MAX),
        (0, 100, (u32::MAX as usize).wrapping_add(2)),
    ] {
        let g = CustomGridBuilder::<Rgb565>::vertical()
            .evenly_spaced(start, end, count)
            .build();
        let positions = g.calculate_positions(Rectangle::zero());
        assert!(positions.len() <= 64);
        for p in positions {
            assert!(p >= start.min(end) && p <= start.max(end));
        }
    }
}

/// `LogTickGenerator::generate_ticks` looped over every power from
/// `floor(log(min))` to `ceil(log(max))`: for `min = NaN, max = inf` that is
/// `0..=i32::MAX` with no tick ever pushed, so it all but hung.
#[test]
fn regression_log_ticks_bounded_loop() {
    use embedded_charts::axes::LogTickGenerator;
    for (min, max) in [
        (f32::NAN, f32::INFINITY),
        (f32::MIN_POSITIVE, f32::INFINITY),
        (1.0e-45, f32::MAX),
        (f32::INFINITY, f32::INFINITY),
    ] {
        for n in [0, 1, 32, usize::MAX] {
            let ticks = LogTickGenerator::new()
                .with_minor_ticks()
                .generate_ticks(min, max, n);
            assert!(ticks.len() <= n.min(32));
        }
    }
}

/// Axis labels were drawn wherever their tick landed; embedded-graphics
/// overflows laying out text next to the `i32` limits (debug panic).
/// Labels that cannot reach the target are now skipped.
#[test]
fn regression_labels_near_i32_limits() {
    for (o, p, vp) in [
        (
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
            Rectangle::new(Point::new(i32::MAX - 50, i32::MAX - 20), Size::new(40, 10)),
        ),
        (
            AxisOrientation::Vertical,
            AxisPosition::Left,
            Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(40, 40)),
        ),
    ] {
        let axis = LinearAxis::<i32, Rgb565>::new(0, 1_000_000, o, p).show_line(false);
        let mut t = DisplayTarget::new();
        let _ = axis.draw(vp, &mut t);
    }
}

/// Axis and grid lines were handed to embedded-graphics at full length.
/// The `Custom` grid pattern drew a thick `Line`, which overflows in
/// embedded-graphics' thick-line code for a huge width or coordinates near
/// the `i32` limits. Lines are now clipped to the target first (and
/// `Custom` uses the solid path).
#[test]
fn regression_lines_clipped_to_target() {
    let style = GridStyle::new().with_major(MajorGridStyle::new(
        LineStyle::solid(Rgb565::RED)
            .width(u32::MAX / 2)
            .pattern(LinePattern::Custom),
    ));
    for o in [GridOrientation::Horizontal, GridOrientation::Vertical] {
        for vp in [
            Rectangle::new(Point::new(i32::MAX - 5, i32::MAX - 5), Size::new(100, 100)),
            Rectangle::new(Point::new(0, 0), Size::new(100, 100)),
        ] {
            let g = CustomGrid::<Rgb565>::new(o)
                .with_lines(&[i32::MAX, 50])
                .with_style(style.clone());
            let mut t = DisplayTarget::new();
            let _ = g.draw(vp, &mut t);
        }
    }
}

/// Dotted and dash-dot grid lines drew a `Circle` per dot; embedded-graphics
/// doubles circle coordinates and overflowed for a dot beyond `±2^30` on a
/// large target. The pattern loops also stepped an `f32` position that stops
/// advancing past `2^27`, so a long enough line never ended.
#[test]
fn regression_patterned_lines_far_from_origin() {
    for pattern in [
        LinePattern::Dotted,
        LinePattern::DashDot,
        LinePattern::Dashed,
    ] {
        let style = GridStyle::new().with_major(MajorGridStyle::new(
            LineStyle::solid(Rgb565::RED).width(1).pattern(pattern),
        ));
        for o in [GridOrientation::Horizontal, GridOrientation::Vertical] {
            let g = CustomGrid::<Rgb565>::new(o)
                .with_lines(&[1 << 30, i32::MAX - 1])
                .with_style(style.clone());
            // A target large enough that clipping keeps the far coordinates.
            let mut t = RecordingTarget::<Rgb565>::new();
            let _ = g.draw(Rectangle::new(Point::new(0, 0), Size::new(20, 20)), &mut t);
        }
    }
}

/// `CustomGrid::spacing` summed `(b - a).abs()` in `i32`: the difference
/// of two far-apart positions, its absolute value and the sum overflowed.
#[test]
fn regression_custom_grid_spacing() {
    let g = CustomGrid::<Rgb565>::new(GridOrientation::Horizontal).with_lines(&[i32::MAX, -1]);
    assert_eq!(g.spacing(), 2_147_483_648.0);
    let g = CustomGrid::<Rgb565>::new(GridOrientation::Vertical).with_lines(&[
        i32::MIN,
        i32::MAX,
        i32::MIN,
        i32::MAX,
    ]);
    assert_eq!(g.spacing(), 4_294_967_295.0);
    let g = CustomGrid::<Rgb565>::new(GridOrientation::Vertical).with_lines(&[10, 30, 20]);
    assert_eq!(g.spacing(), 15.0);
}

/// The default axis and grid renderers handed a diagonal line to
/// embedded-graphics as it was; `Line` subtracts its end points in `i32`
/// and overflowed for points far apart (and a long line cost time for every
/// off-screen pixel). Diagonal lines are now clipped to the target as well.
#[test]
fn regression_diagonal_lines_clipped_to_target() {
    use embedded_charts::axes::{traits::AxisRenderer, DefaultAxisRenderer};
    use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};

    let a = Point::new(i32::MAX, i32::MIN);
    let b = Point::new(i32::MIN, i32::MAX);
    for pattern in [
        LinePattern::Solid,
        LinePattern::Dashed,
        LinePattern::Dotted,
        LinePattern::DashDot,
        LinePattern::Custom,
    ] {
        let style = LineStyle::solid(Rgb565::RED).width(1).pattern(pattern);
        let mut t = DisplayTarget::new();
        let r = DefaultAxisRenderer::<Rgb565>::new();
        r.draw_axis_line(a, b, &style, &mut t).unwrap();
        r.draw_grid_line(b, a, &style, &mut t).unwrap();
        DefaultGridRenderer
            .draw_grid_line(a, b, &style, &mut t)
            .unwrap();
        // The anti-diagonal of the i32 plane crosses the display near the
        // origin; only what is near the display is drawn.
        assert!(t.pixels > 0);
        assert!(t.pixels < 20_000, "{} pixels", t.pixels);
    }

    // A stroke wider than embedded-graphics' thick-line arithmetic can
    // hold (`(2 * width)^2 * length^2` in `i32`) is narrowed, not drawn raw.
    for width in [64, 4096, u32::MAX] {
        let style = LineStyle::solid(Rgb565::RED).width(width);
        let mut t = DisplayTarget::new();
        DefaultGridRenderer
            .draw_grid_line(Point::new(0, 0), Point::new(400, 300), &style, &mut t)
            .unwrap();
        DefaultAxisRenderer::<Rgb565>::new()
            .draw_axis_line(
                Point::new(i32::MIN, i32::MIN),
                Point::zero(),
                &style,
                &mut t,
            )
            .unwrap();
        assert!(t.pixels > 0);
    }

    // A line inside the target is drawn exactly as before.
    let style = LineStyle::solid(Rgb565::RED).width(1);
    let mut t =
        DisplayTarget::with_allowed(Rectangle::new(Point::new(10, 10), Size::new(21, 11)), 0);
    DefaultGridRenderer
        .draw_grid_line(Point::new(10, 10), Point::new(30, 20), &style, &mut t)
        .unwrap();
    assert_eq!(t.pixels, 21);
    t.assert_inside();
}

/// In-memory target with a bounding box of its own that keeps the pixels
/// drawn inside `keep`.
struct WindowTarget {
    bounds: Rectangle,
    keep: Rectangle,
    kept: std::collections::BTreeSet<(i32, i32)>,
}

impl WindowTarget {
    fn new(bounds: Rectangle, keep: Rectangle) -> Self {
        Self {
            bounds,
            keep,
            kept: Default::default(),
        }
    }
}

impl Dimensions for WindowTarget {
    fn bounding_box(&self) -> Rectangle {
        self.bounds
    }
}

impl DrawTarget for WindowTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            if self.keep.contains(p) {
                self.kept.insert((p.x, p.y));
            }
        }
        Ok(())
    }
}

/// Clipping a grid line to the target must not move its pattern: dashes and
/// dots are laid out from the line's own start, wherever the target begins.
/// A line that starts off the target shows the same pixels on a small target
/// as on one that holds the whole line.
#[test]
fn regression_pattern_phase_independent_of_target() {
    use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};

    let display = Rectangle::new(Point::zero(), Size::new(64, 64));
    let lines = [
        (Point::new(-7, 20), Point::new(200, 20)),
        (Point::new(200, 20), Point::new(-7, 20)),
        (Point::new(20, -5), Point::new(20, 300)),
        (Point::new(-13, -9), Point::new(150, 90)),
        (Point::new(90, -31), Point::new(-40, 77)),
        (Point::new(-100_003, 33), Point::new(70, 33)),
        (Point::new(41, 100_001), Point::new(41, -3)),
    ];
    for pattern in [
        LinePattern::Dashed,
        LinePattern::Dotted,
        LinePattern::DashDot,
    ] {
        for width in [1, 3] {
            let style = LineStyle::solid(Rgb565::RED).width(width).pattern(pattern);
            for (start, end) in lines {
                // A target that holds the whole line: nothing is clipped.
                let whole =
                    Rectangle::new(Point::new(-200_000, -200_000), Size::new(400_000, 400_000));
                let mut reference = WindowTarget::new(whole, display);
                DefaultGridRenderer
                    .draw_grid_line(start, end, &style, &mut reference)
                    .unwrap();
                let mut small = WindowTarget::new(display, display);
                DefaultGridRenderer
                    .draw_grid_line(start, end, &style, &mut small)
                    .unwrap();
                assert!(!reference.kept.is_empty());
                assert_eq!(
                    small.kept, reference.kept,
                    "{pattern:?} width {width} {start:?}..{end:?}"
                );
            }
        }
    }

    // Dashes are 8 px with 4 px gaps, counted from x = -7: the first dash
    // ends at x = 0 or 1 (the backend's rounding) and a gap follows. A
    // pattern restarted at the target's edge would cover x = 2 and 3.
    let style = LineStyle::solid(Rgb565::RED)
        .width(1)
        .pattern(LinePattern::Dashed);
    let mut t = WindowTarget::new(display, display);
    DefaultGridRenderer
        .draw_grid_line(Point::new(-7, 20), Point::new(200, 20), &style, &mut t)
        .unwrap();
    let row: Vec<i32> = t.kept.iter().map(|p| p.0).collect();
    assert!(row.contains(&0) && row.contains(&6), "{row:?}");
    assert!(!row.contains(&2) && !row.contains(&3), "{row:?}");
}

/// End points of a horizontal and a vertical line on the last `i32`
/// coordinate, just past the display of [`display_at_limit`].
const LIMIT_LINES: [(Point, Point); 2] = [
    (
        Point::new(i32::MAX - 100, i32::MAX),
        Point::new(i32::MAX, i32::MAX),
    ),
    (
        Point::new(i32::MAX, i32::MAX - 100),
        Point::new(i32::MAX, i32::MAX),
    ),
];

/// A display that ends at `i32::MAX`.
fn display_at_limit() -> ClippingTarget<Rgb565> {
    let corner = Point::new(i32::MAX - 240, i32::MAX - 240);
    ClippingTarget::new(Rectangle::new(corner, Size::new_equal(240)))
}

/// An axis line on the last `i32` coordinate was filled as a rectangle whose
/// bottom right corner does not fit `i32`.
#[test]
fn regression_axis_line_at_display_limit() {
    use embedded_charts::axes::{traits::AxisRenderer, DefaultAxisRenderer};
    for (start, end) in LIMIT_LINES {
        for width in [1, 2, 5] {
            let style = LineStyle::solid(Rgb565::RED).width(width);
            DefaultAxisRenderer::<Rgb565>::new()
                .draw_axis_line(start, end, &style, &mut display_at_limit())
                .unwrap();
        }
    }
}

/// The same for solid grid lines.
#[test]
fn regression_solid_grid_line_at_display_limit() {
    use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
    for (start, end) in LIMIT_LINES {
        for width in [1, 2, 5] {
            let style = LineStyle::solid(Rgb565::RED).width(width);
            DefaultGridRenderer
                .draw_grid_line(start, end, &style, &mut display_at_limit())
                .unwrap();
        }
    }
}

/// The same for the dashes of patterned grid lines; without a width they draw
/// nothing.
#[test]
fn regression_grid_dashes_at_display_limit() {
    use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
    for (start, end) in LIMIT_LINES {
        for width in [0, 1, 2, 5] {
            for pattern in [LinePattern::Dashed, LinePattern::DashDot] {
                let style = LineStyle::solid(Rgb565::RED).width(width).pattern(pattern);
                DefaultGridRenderer
                    .draw_grid_line(start, end, &style, &mut display_at_limit())
                    .unwrap();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Properties: every backend
// ---------------------------------------------------------------------------

proptest! {
    /// `i32` axes: any range (inverted, zero, the full `i32` span), any
    /// style and viewport.
    #[test]
    fn i32_axis_draw_never_panics(
        min in any_i32(),
        max in any_i32(),
        o in orientation(),
        p in position(),
        style in axis_style(),
        gen in tick_generator(),
        vp in viewport(),
        area in viewport(),
        probe in any_i32(),
        coord in any_i32(),
    ) {
        let axis = LinearAxis::<i32, Rgb565>::new(min, max, o, p)
            .with_style(style)
            .with_tick_generator(gen)
            .show_grid(true);
        exercise_axis(&axis, vp, area, probe, coord);
    }

    /// `f32` axes with ranges every backend can represent.
    #[test]
    fn f32_axis_moderate_range_never_panics(
        min in moderate_f32(),
        max in moderate_f32(),
        o in orientation(),
        p in position(),
        style in axis_style(),
        gen in tick_generator(),
        vp in viewport(),
        area in viewport(),
        probe in moderate_f32(),
        coord in any_i32(),
    ) {
        let axis = f32_axis(min, max, o, p, style, gen);
        exercise_axis(&axis, vp, area, probe, coord);
    }

    /// Linear ticks for any `i32` range and any tick count are bounded.
    #[test]
    fn i32_ticks_are_bounded(
        min in any_i32(),
        max in any_i32(),
        gen in tick_generator(),
        max_ticks in tick_count(),
    ) {
        let ticks = gen.generate_ticks(min, max, max_ticks);
        prop_assert!(ticks.len() <= max_ticks.min(32));
    }

    /// The axis builders reject or accept any range without panicking.
    #[test]
    fn axis_builders_never_panic(
        min in any_i32(),
        max in any_i32(),
        count in tick_count(),
        minor in tick_count(),
        o in orientation(),
        p in position(),
        vp in viewport(),
    ) {
        let built = LinearAxisBuilder::<i32, Rgb565>::new(o, p)
            .range(min, max)
            .tick_count(count)
            .with_minor_ticks(minor)
            .show_grid(true)
            .build();
        if let Ok(axis) = built {
            exercise_axis(&axis, vp, vp, min, 0);
        }
        let built = CustomAxisBuilder::<i32, Rgb565>::new(o, p)
            .range(min, max)
            .add_major_tick(min, "a")
            .add_minor_tick(max)
            .build();
        if let Ok(axis) = built {
            exercise_axis(&axis, vp, vp, max, 0);
        }
    }

    /// Linear, tick-based and custom grids, and the grid system, for any
    /// spacing, style and viewport.
    #[test]
    fn grids_never_panic(
        o in grid_orientation(),
        spacing in grid_spacing(),
        style in grid_style(),
        vp in viewport(),
        positions in proptest::collection::vec(any_i32(), 0..80),
        (es_start, es_end, es_count) in (any_i32(), any_i32(), tick_count()),
    ) {
        let mut t = DisplayTarget::new();

        let g = LinearGrid::<Rgb565>::new(o, spacing).with_style(style.clone());
        let _ = g.draw(vp, &mut t);
        prop_assert!(g.calculate_positions(vp).len() <= 64);

        let g = TickBasedGrid::<i32, Rgb565>::new(o).with_style(style.clone());
        let _ = g.draw(vp, &mut t);
        prop_assert!(g.calculate_positions(vp).len() <= 64);

        let g = CustomGrid::<Rgb565>::new(o)
            .with_lines(&positions)
            .with_style(style.clone());
        let _ = g.draw(vp, &mut t);
        prop_assert!(g.calculate_positions(vp).len() <= 64);

        let g = CustomGridBuilder::<Rgb565>::new(o)
            .evenly_spaced(es_start, es_end, es_count)
            .style(style.clone())
            .build();
        let _ = g.draw(vp, &mut t);
        prop_assert!(g.calculate_positions(vp).len() <= 64);

        let mut sys = GridSystem::<Rgb565>::builder()
            .horizontal_linear(spacing)
            .vertical_linear(spacing)
            .build();
        sys.set_style(style);
        let _ = sys.draw(vp, &mut t);
    }

    /// Tick-aligned grids follow any `i32` axis without panicking.
    #[test]
    fn tick_aligned_grids_never_panic(
        o in grid_orientation(),
        style in grid_style(),
        min in any_i32(),
        max in any_i32(),
        ao in orientation(),
        gen in tick_generator(),
        vp in viewport(),
    ) {
        let axis = LinearAxis::<i32, Rgb565>::new(min, max, ao, AxisPosition::Bottom)
            .with_tick_generator(gen);
        let mut t = DisplayTarget::new();
        let g = TickBasedGrid::<i32, Rgb565>::new(o).with_style(style.clone());
        let _ = g.draw_with_axis(vp, &axis, &mut t);
        prop_assert!(g.calculate_tick_positions(vp, &axis).len() <= 64);

        let mut sys = GridSystem::<Rgb565>::new();
        sys.set_style(style);
        let _ = sys.draw_with_axes(vp, Some(&axis), Some(&axis), &mut t);
    }

    /// All-equal ranges (`min == max`) for `i32` and `f32` axes.
    #[test]
    fn zero_range_axes_never_panic(
        v in any_i32(),
        f in moderate_f32(),
        o in orientation(),
        p in position(),
        gen in tick_generator(),
        vp in viewport(),
    ) {
        let axis = LinearAxis::<i32, Rgb565>::new(v, v, o, p)
            .with_tick_generator(gen.clone())
            .show_grid(true);
        exercise_axis(&axis, vp, vp, v, 0);
        let axis = LinearAxis::<f32, Rgb565>::new(f, f, o, p)
            .with_tick_generator(gen)
            .show_grid(true);
        exercise_axis(&axis, vp, vp, f, 0);
    }

    /// Linear grid lines stay inside the viewport (plus the line width).
    #[test]
    fn linear_grid_lines_stay_inside(
        o in grid_orientation(),
        spacing in 1u32..64,
        width in 1u32..4,
        vp in normal_viewport(),
    ) {
        let style = GridStyle::new()
            .with_major(MajorGridStyle::new(LineStyle::solid(Rgb565::RED).width(width)));
        let g = LinearGrid::<Rgb565>::new(o, GridSpacing::Pixels(spacing)).with_style(style);
        let mut t = DisplayTarget::with_allowed(vp, width as i64);
        g.draw(vp, &mut t).unwrap();
        t.assert_inside();
    }

    /// Solid grid lines of a finite axis stay inside the chart area (plus
    /// the line width).
    #[test]
    fn axis_grid_lines_stay_inside(
        min in -1000i32..1000,
        span in 1i32..1000,
        o in orientation(),
        width in 1u32..4,
        vp in normal_viewport(),
    ) {
        let style = AxisStyle::new().with_grid_lines(LineStyle::solid(Rgb565::RED).width(width));
        let axis = LinearAxis::<i32, Rgb565>::new(min, min + span, o, AxisPosition::Bottom)
            .with_style(style)
            .show_grid(true);
        let mut t = DisplayTarget::with_allowed(vp, width as i64);
        axis.draw_grid_lines(vp, vp, &mut t).unwrap();
        t.assert_inside();
    }
}

// ---------------------------------------------------------------------------
// Properties: float backends only (NaN, inf, f32::MAX as real values)
// ---------------------------------------------------------------------------

#[cfg(any(feature = "floating-point", feature = "libm-math"))]
mod float {
    use super::*;
    use embedded_charts::axes::{
        range::{calculate_nice_range, calculate_nice_ranges_from_bounds, RangeCalculationConfig},
        scale::{
            AxisScale, AxisScaleType, CustomScale, LinearScale, LogarithmicScale, ScaleConfig,
            ScaleTransform,
        },
        LogTickGenerator,
    };
    use embedded_charts::data::DataBounds;

    fn range_config() -> impl Strategy<Value = RangeCalculationConfig> {
        (
            tick_count(),
            adversarial_f32(),
            adversarial_f32(),
            adversarial_f32(),
        )
            .prop_map(|(n, z, neg, far)| {
                RangeCalculationConfig::new()
                    .with_target_tick_count(n)
                    .with_zero_threshold(z)
                    .with_negative_margin(neg)
                    .with_far_from_zero_margin(far)
            })
    }

    fn exercise_scale(s: &dyn ScaleTransform, v: f32, count: usize) {
        let _ = s.transform(v);
        let _ = s.inverse(v);
        let _ = s.inverse(0.0);
        let _ = s.inverse(1.0);
        let _ = s.get_ticks(count);
        let _ = s.format_value(v);
    }

    proptest! {
        /// `f32` axes: NaN, ±inf, `f32::MAX`/`MIN`, zero and inverted ranges.
        #[test]
        fn f32_axis_adversarial_never_panics(
            min in adversarial_f32(),
            max in adversarial_f32(),
            o in orientation(),
            p in position(),
            style in axis_style(),
            gen in tick_generator(),
            vp in viewport(),
            area in viewport(),
            probe in adversarial_f32(),
            coord in any_i32(),
        ) {
            let axis = f32_axis(min, max, o, p, style, gen);
            exercise_axis(&axis, vp, area, probe, coord);
        }

        /// Linear and log ticks are bounded for any range and count.
        #[test]
        fn f32_ticks_are_bounded(
            min in adversarial_f32(),
            max in adversarial_f32(),
            gen in tick_generator(),
            max_ticks in tick_count(),
            base in adversarial_f32(),
        ) {
            let ticks = gen.generate_ticks(min, max, max_ticks);
            prop_assert!(ticks.len() <= max_ticks.min(32));
            let ticks = LogTickGenerator::new().generate_ticks(min, max, max_ticks);
            prop_assert!(ticks.len() <= max_ticks.min(32));
            let ticks = LogTickGenerator::with_base(base)
                .with_minor_ticks()
                .generate_ticks(min, max, max_ticks);
            prop_assert!(ticks.len() <= max_ticks.min(32));
        }

        /// Linear and log scales: zero, negative and non-finite bounds,
        /// any value and tick count.
        #[test]
        fn scales_never_panic(
            min in adversarial_f32(),
            max in adversarial_f32(),
            base in adversarial_f32(),
            v in adversarial_f32(),
            count in tick_count(),
            zero in any::<bool>(),
            nice in any::<bool>(),
        ) {
            let cfg = ScaleConfig::new(min, max)
                .with_include_zero(zero)
                .with_nice_bounds(nice);
            if let Ok(s) = LinearScale::new(cfg) {
                exercise_scale(&s, v, count);
            }
            for s in [
                LogarithmicScale::new(cfg, base),
                LogarithmicScale::base10(cfg),
                LogarithmicScale::natural(cfg),
            ]
            .into_iter()
            .flatten()
            {
                exercise_scale(&s, v, count);
            }
            let custom = CustomScale::new(cfg, |_| Ok(f32::NAN), |_| Ok(f32::INFINITY));
            exercise_scale(&custom, v, count);
            for kind in [AxisScaleType::Linear, AxisScaleType::Log10, AxisScaleType::LogE] {
                if let Ok(s) = AxisScale::new(kind, cfg) {
                    let _ = s.transform(v);
                    let _ = s.inverse(v);
                    let _ = s.get_ticks(count);
                    let _ = s.format_value(v);
                }
            }
        }

        /// Nice ranges for any input.
        #[test]
        fn nice_ranges_never_panic(
            min in adversarial_f32(),
            max in adversarial_f32(),
            config in range_config(),
        ) {
            let _ = calculate_nice_range(min, max, config);
            let bounds = DataBounds { min_x: min, max_x: max, min_y: max, max_y: min };
            let _ = calculate_nice_ranges_from_bounds(&bounds, config);
        }

        /// `AxisValue` for `f32`: any value, also from a non-finite `f32`
        /// into `i32`.
        #[test]
        fn f32_axis_value_never_panics(v in adversarial_f32()) {
            use embedded_charts::axes::AxisValue;
            let _ = <f32 as AxisValue>::nice_step(v);
            let _ = AxisValue::format(&v);
            let _ = <i32 as AxisValue>::from_f32(v);
        }

        /// Separate nice-range configurations and the axis presets.
        #[test]
        fn presets_and_separate_ranges_never_panic(
            min in adversarial_f32(),
            max in adversarial_f32(),
            x_config in range_config(),
            y_config in range_config(),
            vp in viewport(),
        ) {
            use embedded_charts::axes::{presets, range::calculate_nice_ranges_separate_config};
            let bounds = DataBounds { min_x: min, max_x: max, min_y: min, max_y: max };
            let _ = calculate_nice_ranges_separate_config(&bounds, x_config, y_config);
            for b in [
                presets::x_axis_bottom(min, max),
                presets::y_axis_left(min, max),
                presets::minimal_x_axis(min, max),
                presets::minimal_y_axis(min, max),
                presets::professional_x_axis(min, max),
                presets::professional_y_axis(min, max),
                presets::time_axis(min, max),
            ] {
                if let Ok(axis) = b.show_grid(true).build() {
                    exercise_axis(&axis, vp, vp, max, 0);
                }
            }
        }

        /// Grid system aligned with adversarial `f32` axes.
        #[test]
        fn grids_with_f32_axes_never_panic(
            o in grid_orientation(),
            style in grid_style(),
            min in adversarial_f32(),
            max in adversarial_f32(),
            gen in tick_generator(),
            vp in viewport(),
        ) {
            let axis = LinearAxis::<f32, Rgb565>::new(
                min, max, AxisOrientation::Vertical, AxisPosition::Left,
            )
            .with_tick_generator(gen);
            let mut t = DisplayTarget::new();
            let g = TickBasedGrid::<f32, Rgb565>::new(o).with_style(style.clone());
            let _ = g.draw_with_axis(vp, &axis, &mut t);
            let _ = g.calculate_tick_positions(vp, &axis);
            let mut sys = GridSystem::<Rgb565>::new();
            sys.set_style(style);
            let _ = sys.draw_with_axes(vp, Some(&axis), Some(&axis), &mut t);
        }
    }
}

// ---------------------------------------------------------------------------
// Properties: renderers, value types and remaining queries
// ---------------------------------------------------------------------------

fn any_point() -> impl Strategy<Value = Point> {
    (any_i32(), any_i32()).prop_map(|(x, y)| Point::new(x, y))
}

proptest! {
    /// The default renderers take any pair of points (also diagonal ones),
    /// any length and any style.
    #[test]
    fn default_renderers_never_panic(
        a in any_point(),
        b in any_point(),
        style in line_style(),
        length in big_u32(),
        o in orientation(),
    ) {
        use embedded_charts::axes::{traits::AxisRenderer, DefaultAxisRenderer};
        use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};

        let mut t = DisplayTarget::new();
        let r = DefaultAxisRenderer::<Rgb565>::new();
        let _ = r.draw_axis_line(a, b, &style, &mut t);
        let _ = r.draw_grid_line(a, b, &style, &mut t);
        let _ = r.draw_tick(a, length, o, &style, &mut t);
        let _ = r.draw_label("-1234567.5", a, &mut t);
        let g = DefaultGridRenderer;
        let _ = g.draw_major_line(a, b, &style, &mut t);
        let _ = g.draw_minor_line(a, b, &style, &mut t);
        let _ = g.draw_grid_line(a, b, &style, &mut t);
        // Axis-aligned lines through the same points
        let _ = g.draw_grid_line(a, Point::new(b.x, a.y), &style, &mut t);
        let _ = g.draw_grid_line(a, Point::new(a.x, b.y), &style, &mut t);
    }

    /// `Grid::spacing`, `set_spacing` and the visibility switches of every
    /// grid type, for any positions.
    #[test]
    fn grid_queries_never_panic(
        o in grid_orientation(),
        spacing in grid_spacing(),
        positions in proptest::collection::vec(any_i32(), 0..80),
        vp in viewport(),
    ) {
        let mut t = DisplayTarget::new();

        let mut g = LinearGrid::<Rgb565>::new(o, spacing);
        let _ = g.spacing();
        g.set_spacing(g.spacing());
        let _ = g.draw(vp, &mut t);
        g.set_visible(false);
        let _ = g.draw(vp, &mut t);

        let mut g = CustomGrid::<Rgb565>::new(o).with_lines(&positions);
        let _ = g.spacing();
        g.set_spacing(1.0);
        let _ = g.draw(vp, &mut t);

        let mut g = TickBasedGrid::<i32, Rgb565>::new(o);
        let _ = g.spacing();
        g.set_major_ticks_only(false);
        let _ = g.draw(vp, &mut t);

        let sys = GridSystem::<Rgb565>::builder()
            .horizontal_custom(&positions)
            .vertical_tick_based_i32()
            .build();
        let _ = sys.draw(vp, &mut t);
        let sys = GridSystem::<Rgb565>::builder()
            .horizontal_tick_based_f32()
            .vertical_custom(&positions)
            .dashed()
            .build();
        let _ = sys.draw(vp, &mut t);
    }

    /// `AxisValue` for `i32`: any value formats and steps without panicking.
    #[test]
    fn i32_axis_value_never_panics(v in any_i32()) {
        use embedded_charts::axes::AxisValue;
        let _ = <i32 as AxisValue>::nice_step(v);
        let _ = AxisValue::format(&v);
        let _ = <i32 as AxisValue>::from_f32(AxisValue::to_f32(v));
    }

    /// Custom tick generators keep at most 32 ticks, whatever is added.
    #[test]
    fn custom_ticks_are_bounded(
        values in proptest::collection::vec(any_i32(), 0..80),
        min in any_i32(),
        max in any_i32(),
        max_ticks in tick_count(),
    ) {
        use embedded_charts::axes::CustomTickGenerator;
        let mut gen = CustomTickGenerator::new();
        for (i, v) in values.iter().enumerate() {
            gen = if i % 2 == 0 {
                gen.add_major_tick(*v, "a label that is longer than sixteen bytes")
            } else {
                gen.add_minor_tick(*v)
            };
        }
        prop_assert!(gen.generate_ticks(min, max, max_ticks).len() <= max_ticks.min(32));
    }
}

// ---------------------------------------------------------------------------
// Ordinary-sized viewports that reach past `i32::MAX`
// ---------------------------------------------------------------------------

/// 240 x 240 viewports whose far edge lies past `i32::MAX`, and one at
/// `i32::MIN`.
const AXES_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
    (i32::MIN, i32::MIN, 240, 240),
];

/// Calls `draw` for every past-limit viewport, into targets that clip fills to
/// their own area and into one that does not.
macro_rules! draw_past_limit {
    (|$vp:ident, $target:ident| $draw:expr) => {{
        assert_draws_clipped::<Rgb565>(AXES_LIMIT_VIEWPORTS, |$vp, $target| {
            $draw.unwrap();
        });
        for &(x, y, w, h) in AXES_LIMIT_VIEWPORTS {
            let $vp = Rectangle::new(Point::new(x, y), Size::new(w, h));
            let $target = &mut RecordingTarget::<Rgb565>::new();
            $draw.unwrap();
        }
    }};
}

const PATTERNS: [LinePattern; 4] = [
    LinePattern::Solid,
    LinePattern::Dashed,
    LinePattern::Dotted,
    LinePattern::DashDot,
];

/// A linear axis with line, ticks, labels and grid lines, in every orientation
/// and position.
fn past_limit_linear_axis<T: embedded_charts::axes::AxisValue>(min: T, max: T) {
    for o in [AxisOrientation::Horizontal, AxisOrientation::Vertical] {
        for p in [
            AxisPosition::Bottom,
            AxisPosition::Top,
            AxisPosition::Left,
            AxisPosition::Right,
        ] {
            for width in [1, 5] {
                let mut style = AxisStyle::<Rgb565>::default();
                style.axis_line.width = width;
                style.major_ticks.line.width = width;
                style.grid_lines = Some(LineStyle::solid(Rgb565::RED).width(width));
                let axis = LinearAxis::<T, Rgb565>::new(min, max, o, p)
                    .with_style(style)
                    .show_line(true)
                    .show_ticks(true)
                    .show_labels(true)
                    .show_grid(true);
                draw_past_limit!(|vp, t| axis.draw(vp, t));
                draw_past_limit!(|vp, t| axis.draw_axis_only(vp, t));
                draw_past_limit!(|vp, t| axis.draw_grid_lines(vp, vp, t));
            }
        }
    }
}

#[test]
fn past_limit_i32_axes() {
    past_limit_linear_axis::<i32>(0, 100);
}

#[test]
fn past_limit_f32_axes() {
    past_limit_linear_axis::<f32>(0.0, 100.0);
}

/// A grid style with wide enough lines to reach across the limit.
fn past_limit_grid_style(pattern: LinePattern) -> GridStyle<Rgb565> {
    let mut style = GridStyle::default();
    style.major.line.line_style = LineStyle::solid(Rgb565::RED).width(5).pattern(pattern);
    style
}

#[test]
fn past_limit_linear_and_tick_based_grids() {
    for o in [GridOrientation::Horizontal, GridOrientation::Vertical] {
        for pattern in PATTERNS {
            let style = past_limit_grid_style(pattern);
            for spacing in [
                GridSpacing::Auto,
                GridSpacing::Pixels(7),
                GridSpacing::DataUnits(10.0),
            ] {
                let grid = LinearGrid::<Rgb565>::new(o, spacing).with_style(style.clone());
                draw_past_limit!(|vp, t| grid.draw(vp, t));
            }
            let x = LinearAxis::<f32, Rgb565>::new(
                0.0,
                100.0,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            );
            let grid = TickBasedGrid::<f32, Rgb565>::new(o).with_style(style.clone());
            draw_past_limit!(|vp, t| grid.draw(vp, t));
            draw_past_limit!(|vp, t| grid.draw_with_axis(vp, &x, t));
            let x = LinearAxis::<i32, Rgb565>::new(
                0,
                100,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            );
            let grid = TickBasedGrid::<i32, Rgb565>::new(o).with_style(style);
            draw_past_limit!(|vp, t| grid.draw(vp, t));
            draw_past_limit!(|vp, t| grid.draw_with_axis(vp, &x, t));
        }
    }
}

#[test]
fn past_limit_custom_grids() {
    // Lines around each corner of the past-limit viewports.
    let positions = [
        i32::MIN,
        i32::MIN + 100,
        0,
        100,
        i32::MAX - 239,
        i32::MAX - 100,
        i32::MAX - 1,
        i32::MAX,
    ];
    for o in [GridOrientation::Horizontal, GridOrientation::Vertical] {
        for pattern in PATTERNS {
            let grid = CustomGrid::<Rgb565>::new(o)
                .with_lines(&positions)
                .with_style(past_limit_grid_style(pattern));
            draw_past_limit!(|vp, t| grid.draw(vp, t));
        }
    }
}

#[test]
fn past_limit_grid_systems() {
    let x = LinearAxis::<f32, Rgb565>::new(
        0.0,
        100.0,
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    let y =
        LinearAxis::<f32, Rgb565>::new(0.0, 100.0, AxisOrientation::Vertical, AxisPosition::Left);
    let positions = [100, i32::MAX - 100, i32::MAX];
    for pattern in PATTERNS {
        for mut system in [
            GridSystem::<Rgb565>::builder()
                .horizontal_linear(GridSpacing::Auto)
                .vertical_linear(GridSpacing::Pixels(7))
                .build(),
            GridSystem::<Rgb565>::builder()
                .horizontal_tick_based_f32()
                .vertical_tick_based_i32()
                .build(),
            GridSystem::<Rgb565>::builder()
                .horizontal_custom(&positions)
                .vertical_custom(&positions)
                .build(),
        ] {
            system.set_style(past_limit_grid_style(pattern));
            draw_past_limit!(|vp, t| system.draw(vp, t));
            draw_past_limit!(|vp, t| system.draw_with_axes(vp, Some(&x), Some(&y), t));
        }
    }
}

/// The past-limit tests above would pass if nothing were drawn at all.
#[test]
fn past_limit_lines_still_reach_the_target() {
    let viewport = Rectangle::new(Point::new(i32::MAX - 239, 0), Size::new(240, 240));
    let axis =
        LinearAxis::<i32, Rgb565>::new(0, 100, AxisOrientation::Vertical, AxisPosition::Left);
    let mut target = RecordingTarget::<Rgb565>::new();
    axis.draw(viewport, &mut target).unwrap();
    assert!(target.pixels() > 0, "axis");
    let grid = LinearGrid::<Rgb565>::new(GridOrientation::Horizontal, GridSpacing::Pixels(7));
    let mut target = RecordingTarget::<Rgb565>::new();
    grid.draw(viewport, &mut target).unwrap();
    assert!(target.pixels() > 0, "grid");
}
