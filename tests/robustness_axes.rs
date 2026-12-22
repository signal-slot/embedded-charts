//! Robustness properties for axes, scales (incl. log), ticks, ranges and
//! grids (`src/axes/**`, `src/grid/**`): no panic, no overflow and no hang
//! for adversarial ranges, tick counts, styles and viewports.
//!
//! Drawing goes into [`DisplayTarget`], an in-memory target whose bounding
//! box is a small "display"; it clips `fill_solid` to that box so that a
//! viewport billions of pixels wide stays cheap to draw.
//!
//! Intended exceptions to the "nothing outside the viewport" check: axis tick
//! marks and labels are drawn outside the plot viewport by design (below a
//! bottom axis, left of a left axis), so only grid lines are checked, with a
//! slack of the line width.
#![allow(clippy::field_reassign_with_default)]

mod robustness_support;

use embedded_charts::axes::{
    range::{calculate_nice_range, RangeCalculationConfig},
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

    /// Clip to the display in `i64`, so a huge (or overflowing) area costs
    /// nothing and never panics here.
    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        let x0 = (area.top_left.x as i64).max(0);
        let y0 = (area.top_left.y as i64).max(0);
        let x1 = (area.top_left.x as i64 + area.size.width as i64).min(DISPLAY as i64);
        let y1 = (area.top_left.y as i64 + area.size.height as i64).min(DISPLAY as i64);
        for y in y0..y1 {
            for x in x0..x1 {
                self.record(Point::new(x as i32, y as i32));
            }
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
            .with_style(style.clone())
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
