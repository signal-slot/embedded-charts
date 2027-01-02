//! Rendering utilities for chart components.

use crate::chart::axis_line::{axis_line_rect, drawable_rect};
use crate::error::{RenderError, RenderResult};
use crate::style::{
    FillPattern, FillStyle, GradientDirection, LinePattern, LineStyle, LinearGradient, PatternFill,
    RadialGradient, StrokeStyle,
};
use embedded_graphics::{
    draw_target::DrawTarget,
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle},
};

// Needed on bare metal; unused when a std-linked build (tests, dev-deps) supplies
// the inherent `f32` methods, which is why the lint cannot be gated by cfg alone.
#[allow(unused_imports)]
#[cfg(not(feature = "std"))]
use crate::math::f32ops::F32Ops;

/// `n / d`, or 0 (the first stop) for a gradient that is only one pixel long.
fn gradient_position(n: u32, d: u32) -> f32 {
    if d == 0 {
        0.0
    } else {
        n as f32 / d as f32
    }
}

/// Offset of `area` in `bounds`, which contains it.
fn offset_in(area: &Rectangle, bounds: &Rectangle) -> (u32, u32) {
    let offset = |at: i32, from: i32| (i64::from(at) - i64::from(from)).max(0) as u32;
    (
        offset(area.top_left.x, bounds.top_left.x),
        offset(area.top_left.y, bounds.top_left.y),
    )
}

/// The part of `area` that `target` can show, `None` if there is none.
///
/// A gradient or pattern fill hands over every pixel of its area, so a shape
/// much larger than the display would keep it busy with pixels that are not
/// there. The last `i32` column and row are left out: embedded-graphics adds
/// the size of a rectangle to its corner in `i32`.
fn visible_part<D: DrawTarget>(area: &Rectangle, target: &D) -> Option<Rectangle> {
    let bounds = target.bounding_box();
    let clip = |start: i32, len: u32, low: i32, extent: u32| {
        let end = (i64::from(start) + i64::from(len))
            .min(i64::from(low) + i64::from(extent))
            .min(i64::from(i32::MAX));
        let start = start.max(low);
        (i64::from(start) < end).then(|| (start, (end - i64::from(start)) as u32))
    };
    let (at, size) = (area.top_left, area.size);
    let (x, width) = clip(at.x, size.width, bounds.top_left.x, bounds.size.width)?;
    let (y, height) = clip(at.y, size.height, bounds.top_left.y, bounds.size.height)?;
    Some(Rectangle::new(Point::new(x, y), Size::new(width, height)))
}

/// Fill `area` with one `fill_contiguous` call per row.
///
/// `color_at` gets coordinates relative to `bounds`, which contains `area`. It is
/// asked once per `step` pixels of a row, for the top-left pixel of each
/// `step` x `step` block, and must return `Some` for every pixel.
fn fill_rows<C, D>(
    area: &Rectangle,
    bounds: &Rectangle,
    step: u32,
    color_at: impl Fn(u32, u32) -> Option<C>,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let (left, top) = offset_in(area, bounds);
    for row in 0..area.size.height {
        let y = (top + row) / step * step;
        let mut color = None;
        let colors = (left..left + area.size.width).filter_map(|x| {
            let in_block = x % step;
            if in_block == 0 || x == left {
                color = color_at(x - in_block, y);
            }
            color
        });
        target.fill_contiguous(
            &Rectangle::new(
                area.top_left + Point::new(0, row as i32),
                Size::new(area.size.width, 1),
            ),
            colors,
        )?;
    }
    Ok(())
}

/// Geometry of a linear gradient that spans `bounds`.
struct LinearSpan {
    bounds: Rectangle,
    direction: GradientDirection,
    /// Block size of diagonal gradients
    step: u32,
}

impl LinearSpan {
    /// Fill the rectangle `area` inside the bounds: one call per column for a
    /// horizontal gradient, one per row for the others.
    fn fill_rect<C, D>(
        &self,
        area: &Rectangle,
        color_at: impl Fn(f32) -> Option<C>,
        target: &mut D,
    ) -> Result<(), D::Error>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if self.direction != GradientDirection::Horizontal {
            return self.fill_rows(area, color_at, target);
        }
        if area.is_zero_sized() {
            return Ok(());
        }
        let (left, _) = offset_in(area, &self.bounds);
        for column in 0..area.size.width {
            let t = gradient_position(left + column, self.bounds.size.width - 1);
            if let Some(color) = color_at(t) {
                target.fill_solid(
                    &Rectangle::new(
                        area.top_left + Point::new(column as i32, 0),
                        Size::new(1, area.size.height),
                    ),
                    color,
                )?;
            }
        }
        Ok(())
    }

    /// Fill `area` inside the bounds with one call per row.
    fn fill_rows<C, D>(
        &self,
        area: &Rectangle,
        color_at: impl Fn(f32) -> Option<C>,
        target: &mut D,
    ) -> Result<(), D::Error>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if area.is_zero_sized() {
            return Ok(());
        }
        // Not empty, because it contains `area`.
        let Size { width, height } = self.bounds.size;
        let diagonal = (width - 1).saturating_add(height - 1);
        match self.direction {
            GradientDirection::Horizontal => fill_rows(
                area,
                &self.bounds,
                1,
                |x, _| color_at(gradient_position(x, width - 1)),
                target,
            ),
            GradientDirection::Vertical => {
                let (_, top) = offset_in(area, &self.bounds);
                for row in 0..area.size.height {
                    if let Some(color) = color_at(gradient_position(top + row, height - 1)) {
                        target.fill_solid(
                            &Rectangle::new(
                                area.top_left + Point::new(0, row as i32),
                                Size::new(area.size.width, 1),
                            ),
                            color,
                        )?;
                    }
                }
                Ok(())
            }
            GradientDirection::Diagonal => fill_rows(
                area,
                &self.bounds,
                self.step,
                |x, y| color_at(gradient_position(x.saturating_add(y), diagonal)),
                target,
            ),
            GradientDirection::ReverseDiagonal => fill_rows(
                area,
                &self.bounds,
                self.step,
                |x, y| {
                    color_at(gradient_position(
                        (width - 1).saturating_sub(x).saturating_add(y),
                        diagonal,
                    ))
                },
                target,
            ),
        }
    }
}

/// Geometry of a radial gradient that spans `bounds`.
struct RadialSpan {
    bounds: Rectangle,
    /// Centre relative to the top-left corner of the bounds, `(x, y)`
    center: (i64, i64),
    /// Distance from the centre to the farthest corner
    max_dist: f32,
    /// Block size
    step: u32,
}

impl RadialSpan {
    /// `center` is in percent of the bounds, as in `RadialGradient`.
    fn new(bounds: Rectangle, center: Point, step: u32) -> Self {
        let (width, height) = (i64::from(bounds.size.width), i64::from(bounds.size.height));
        let center = if bounds.size == Size::new(1, 1) {
            // A single pixel has the first colour wherever the centre is.
            (0, 0)
        } else {
            (
                width * i64::from(center.x) / 100,
                height * i64::from(center.y) / 100,
            )
        };
        let max_dx = center.0.abs().max((width - center.0).abs()) as f32;
        let max_dy = center.1.abs().max((height - center.1).abs()) as f32;
        Self {
            bounds,
            center,
            max_dist: (max_dx * max_dx + max_dy * max_dy).sqrt(),
            step,
        }
    }

    /// Fill `area` inside the bounds with one call per row.
    fn fill_rows<C, D>(
        &self,
        area: &Rectangle,
        color_at: impl Fn(f32) -> Option<C>,
        target: &mut D,
    ) -> Result<(), D::Error>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if area.is_zero_sized() {
            return Ok(());
        }
        fill_rows(
            area,
            &self.bounds,
            self.step,
            |x, y| {
                let dx = (i64::from(x) - self.center.0) as f32;
                let dy = (i64::from(y) - self.center.1) as f32;
                let dist = (dx * dx + dy * dy).sqrt();
                color_at((dist / self.max_dist).clamp(0.0, 1.0))
            },
            target,
        )
    }
}

/// A gradient or pattern fill laid out over the bounding box of a shape.
enum ShapeFill<'a, C: PixelColor> {
    Linear(&'a LinearGradient<C>, LinearSpan),
    Radial(&'a RadialGradient<C>, RadialSpan),
    Pattern(&'a PatternFill<C>, Rectangle),
}

impl<'a, C: PixelColor> ShapeFill<'a, C> {
    /// `None` for a solid fill and for a gradient with fewer than two stops,
    /// which has no colours to draw.
    fn new(fill_style: &'a FillStyle<C>, bounds: Rectangle) -> Option<Self> {
        match &fill_style.pattern {
            FillPattern::Solid(_) => None,
            FillPattern::LinearGradient(gradient) => gradient.is_valid().then(|| {
                // Coarser blocks for large diagonal gradients
                let Size { width, height } = bounds.size;
                let step = if width.saturating_add(height) > 102 {
                    2
                } else {
                    1
                };
                Self::Linear(
                    gradient,
                    LinearSpan {
                        bounds,
                        direction: gradient.direction(),
                        step,
                    },
                )
            }),
            FillPattern::RadialGradient(gradient) => gradient
                .is_valid()
                .then(|| Self::Radial(gradient, RadialSpan::new(bounds, gradient.center(), 1))),
            FillPattern::Pattern(pattern) => Some(Self::Pattern(pattern, bounds)),
        }
    }

    /// Fill the part of a rectangle inside the bounds that is on the target.
    fn fill_rect<D>(&self, area: &Rectangle, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = C>,
    {
        match (self, visible_part(area, target)) {
            (_, None) => Ok(()),
            (Self::Linear(gradient, span), Some(area)) => {
                span.fill_rect(&area, |t| gradient.color_at(t), target)
            }
            (_, Some(area)) => self.fill_rows(&area, target),
        }
    }

    /// Fill the part of an area inside the bounds that is on the target, with
    /// one call per row.
    fn fill_rows<D>(&self, area: &Rectangle, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = C>,
    {
        let Some(area) = &visible_part(area, target) else {
            return Ok(());
        };
        match self {
            Self::Linear(gradient, span) => span.fill_rows(area, |t| gradient.color_at(t), target),
            Self::Radial(gradient, span) => {
                span.fill_rows(area, |t| gradient.color_at_distance(t), target)
            }
            Self::Pattern(pattern, bounds) => fill_rows(
                area,
                bounds,
                1,
                |x, y| Some(pattern.color_at(x as i32, y as i32)),
                target,
            ),
        }
    }
}

/// Turns the runs of a styled primitive into fill and stroke calls on `target`:
/// `On` runs go to `fill`, `Off` runs are drawn in the stroke colour. The filled
/// pixels are therefore the ones a solid fill of the same primitive has.
struct FillTarget<'a, D: DrawTarget, F> {
    target: &'a mut D,
    fill: F,
    stroke: Option<D::Color>,
}

impl<D: DrawTarget, F> Dimensions for FillTarget<'_, D, F> {
    fn bounding_box(&self) -> Rectangle {
        self.target.bounding_box()
    }
}

impl<D, F> DrawTarget for FillTarget<'_, D, F>
where
    D: DrawTarget,
    F: Fn(&Rectangle, &mut D) -> Result<(), D::Error>,
{
    type Color = BinaryColor;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(point, color) in pixels {
            self.fill_solid(&Rectangle::new(point, Size::new(1, 1)), color)?;
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: BinaryColor) -> Result<(), Self::Error> {
        match (color, self.stroke) {
            (BinaryColor::On, _) => (self.fill)(area, self.target),
            (BinaryColor::Off, Some(stroke)) => self.target.fill_solid(area, stroke),
            (BinaryColor::Off, None) => Ok(()),
        }
    }
}

/// Style that draws the fill `On` and the stroke `Off`, for [`FillTarget`].
fn fill_target_style<C: PixelColor>(
    stroke_style: Option<&StrokeStyle<C>>,
) -> PrimitiveStyle<BinaryColor> {
    let mut builder = PrimitiveStyleBuilder::new().fill_color(BinaryColor::On);
    if let Some(stroke) = stroke_style {
        builder = builder
            .stroke_color(BinaryColor::Off)
            .stroke_width(stroke.width);
    }
    builder.build()
}

/// The on and off lengths of a patterned line: on, off, on, off
///
/// Documented on [`LinePattern`].
#[derive(Clone, Copy)]
struct Dashes([u64; 4]);

impl Dashes {
    /// `None` for patterns that are drawn as a solid line.
    fn new(pattern: LinePattern, width: u32) -> Option<Self> {
        let w = u64::from(width);
        match pattern {
            LinePattern::Solid | LinePattern::Custom => None,
            LinePattern::Dashed => Some(Self([4 * w, 2 * w, 0, 0])),
            LinePattern::Dotted => Some(Self([w, w, 0, 0])),
            LinePattern::DashDot => Some(Self([4 * w, 2 * w, w, 2 * w])),
        }
    }

    fn period(&self) -> u64 {
        self.0.iter().sum()
    }

    fn is_on(&self, position: u64) -> bool {
        let [dash, gap, dot, _] = self.0;
        let at = position % self.period();
        at < dash || (at >= dash + gap && at < dash + gap + dot)
    }
}

/// Number of steps of a line along its major axis, one less than its pixels
fn major_length(start: Point, end: Point) -> u64 {
    let dx = i64::from(end.x) - i64::from(start.x);
    let dy = i64::from(end.y) - i64::from(start.y);
    dx.unsigned_abs().max(dy.unsigned_abs())
}

/// Draw a solid horizontal or vertical line anywhere in `i32`.
///
/// Not inlined, and without the line style: otherwise a program that only draws
/// solid grids gets the code for dashes too.
#[inline(never)]
fn draw_solid_straight_line<D: DrawTarget>(
    start: Point,
    end: Point,
    color: D::Color,
    width: u32,
    target: &mut D,
) -> Result<(), D::Error> {
    let near = |v: i32| i64::from(v).abs() <= SAFE_COORD;
    if near(start.x) && near(start.y) && near(end.x) && near(end.y) {
        return Line::new(start, end)
            .into_styled(PrimitiveStyle::with_stroke(color, width))
            .draw(target);
    }
    // embedded-graphics overflows when it strokes a line next to the `i32`
    // limits, so fill the same pixels there.
    match axis_line_rect(start, end, width)
        .and_then(|rect| drawable_rect(rect, target.bounding_box()))
    {
        Some(rect) => target.fill_solid(&rect, color),
        None => Ok(()),
    }
}

/// Draw a solid line with an end far from the origin, or outside of `i32`: the
/// pixels of the same line at the origin, moved.
///
/// embedded-graphics steps past the ends of a line in `i32`, which overflows
/// next to the limits. Pixels outside of `i32`, and the last column and row, are
/// left out, as in [`visible_part`].
///
/// Not inlined, so that other lines do not pay for its stack frame.
#[inline(never)]
fn draw_far_line<C, D>(
    start: (i64, i64),
    end: (i64, i64),
    style: &LineStyle<C>,
    target: &mut D,
) -> RenderResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let moved = |from: i64, by: i32| {
        i32::try_from(from + i64::from(by))
            .ok()
            .filter(|v| *v < i32::MAX)
    };
    let end = Point::new((end.0 - start.0) as i32, (end.1 - start.1) as i32);
    target
        .draw_iter(
            Line::new(Point::zero(), end)
                .into_styled(PrimitiveStyle::with_stroke(style.color, style.width))
                .pixels()
                .filter_map(|Pixel(point, color)| {
                    let (x, y) = (moved(start.0, point.x)?, moved(start.1, point.y)?);
                    Some(Pixel(Point::new(x, y), color))
                }),
        )
        .map_err(|_| RenderError::DrawingFailed)
}

/// Draw a line of `width > 0` whose pattern is already `phase` pixels along at
/// `start`.
///
/// Not inlined, so that solid lines do not pay for its stack frame.
#[inline(never)]
fn draw_patterned_line<C, D>(
    start: Point,
    end: Point,
    style: &LineStyle<C>,
    dashes: Dashes,
    phase: u64,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    if start == end {
        if dashes.is_on(phase) {
            draw_solid_straight_line(start, end, style.color, style.width, target)?;
        }
        return Ok(());
    }
    if start.y == end.y || start.x == end.x {
        return draw_straight_runs(start, end, style, dashes, phase, target);
    }

    // The pixels of the solid line, cut along the major axis
    let solid = PrimitiveStyle::with_stroke(style.color, style.width);
    let along_x = (i64::from(end.x) - i64::from(start.x)).unsigned_abs()
        > (i64::from(end.y) - i64::from(start.y)).unsigned_abs();
    let axis = |p: Point| i64::from(if along_x { p.x } else { p.y });
    let (from, direction) = (axis(start), (axis(end) - axis(start)).signum());
    let length = major_length(start, end) as i64;
    target.draw_iter(
        Line::new(start, end)
            .into_styled(solid)
            .pixels()
            .filter(|Pixel(point, _)| {
                // A thick line has pixels a little before and after its ends.
                let step = ((axis(*point) - from) * direction).clamp(0, length);
                dashes.is_on(phase + step as u64)
            }),
    )
}

/// The dashes of a horizontal or vertical line, one rectangle each
///
/// Only the part inside the target is visited, so any coordinates are fine.
fn draw_straight_runs<C, D>(
    start: Point,
    end: Point,
    style: &LineStyle<C>,
    dashes: Dashes,
    phase: u64,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let horizontal = start.y == end.y;
    // (along, across) coordinates
    let split = |p: Point| {
        if horizontal {
            (i64::from(p.x), i64::from(p.y))
        } else {
            (i64::from(p.y), i64::from(p.x))
        }
    };
    let join = |along: i64, across: i64| {
        if horizontal {
            Point::new(along as i32, across as i32)
        } else {
            Point::new(across as i32, along as i32)
        }
    };
    let ((from, across), (to, _)) = (split(start), split(end));
    let direction = (to - from).signum();

    // Which rows or columns the solid line covers, taken from a short line in the
    // same direction
    let unit = join(direction, 0);
    let stroke = Line::new(Point::zero(), unit)
        .into_styled(PrimitiveStyle::with_stroke(style.color, style.width))
        .bounding_box();
    let first_across = across + split(stroke.top_left).1;
    let across_size = if horizontal {
        stroke.size.height
    } else {
        stroke.size.width
    };

    let bounds = target.bounding_box();
    if bounds.is_zero_sized() {
        return Ok(());
    }
    let (bounds_along, bounds_across) = split(bounds.top_left);
    let (size_along, size_across) = if horizontal {
        (bounds.size.width, bounds.size.height)
    } else {
        (bounds.size.height, bounds.size.width)
    };

    let low = first_across.max(bounds_across);
    let high = (first_across + i64::from(across_size)).min(bounds_across + i64::from(size_across));
    if low >= high {
        return Ok(());
    }

    // Steps from `start` whose pixels are inside the target
    let near = (bounds_along - from) * direction;
    let far = (bounds_along + i64::from(size_along) - 1 - from) * direction;
    let first = near.min(far).max(0);
    let last = near.max(far).min((to - from).abs());
    if first > last {
        return Ok(());
    }

    let (first, last) = (phase + first as u64, phase + last as u64);
    let [dash, gap, dot, _] = dashes.0;
    let mut cycle = first - first % dashes.period();
    while cycle <= last {
        for (offset, length) in [(0, dash), (dash + gap, dot)] {
            let run_first = (cycle + offset).max(first);
            let run_end = (cycle + offset + length).min(last + 1);
            if run_first >= run_end {
                continue;
            }
            let a = from + direction * (run_first - phase) as i64;
            let b = from + direction * (run_end - 1 - phase) as i64;
            let along_size = (run_end - run_first) as u32;
            let across_size = (high - low) as u32;
            let size = if horizontal {
                Size::new(along_size, across_size)
            } else {
                Size::new(across_size, along_size)
            };
            target.fill_solid(&Rectangle::new(join(a.min(b), low), size), style.color)?;
        }
        cycle += dashes.period();
    }
    Ok(())
}

/// One direction of a grid: the area, and the part of it that can be seen
struct GridAxis {
    start: i64,
    /// First and last visible coordinate; `low > high` if nothing is visible
    low: i64,
    high: i64,
}

impl GridAxis {
    fn new(start: i32, size: u32, target: i32, target_size: u32, margin: i64) -> Self {
        let (start, target) = (i64::from(start), i64::from(target));
        let target_end = target + i64::from(target_size) - 1;
        Self {
            start,
            low: start.max(target - margin).max(i64::from(i32::MIN)),
            high: (start + i64::from(size) - 1)
                .min(target_end + margin)
                .min(i64::from(i32::MAX)),
        }
    }

    fn visible(&self) -> Option<(i32, i32)> {
        (self.low <= self.high).then_some((self.low as i32, self.high as i32))
    }

    /// Pixels of the area before the first visible one
    fn skipped(&self) -> u64 {
        (self.low - self.start).unsigned_abs()
    }

    /// The visible grid lines that are `spacing` apart, none for a spacing of 0
    fn lines(&self, spacing: u32) -> impl Iterator<Item = i32> {
        let spacing = i64::from(spacing);
        // `low` is not before `start`, so this rounds up to the next line.
        let first = (spacing > 0)
            .then(|| self.start + (self.low - self.start + spacing - 1) / spacing * spacing);
        let high = self.high;
        core::iter::successors(first, move |line| Some(line + spacing))
            .take_while(move |line| *line <= high)
            .map(|line| line as i32)
    }
}

/// Coordinates up to this size can be handed to the shape code as they are: no
/// sum of two of them, or of one and a shape size, overflows.
const SAFE_COORD: i64 = 1 << 29;

/// The largest width or height of a shape that is filled with a gradient or
/// pattern
const MAX_PATTERN_EXTENT: i64 = 1 << 20;

/// First and last column and row that a shape may draw to
#[derive(Clone, Copy)]
struct Window {
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
}

impl Window {
    /// The window of a shape with the corners `min` and `max`.
    ///
    /// A shape that is not wider or higher than the target is not clipped, so it
    /// is drawn with the same calls wherever it is. A larger one, or one far
    /// away, is cut to the target, so that no loop is longer than the target.
    fn new(min: (i64, i64), max: (i64, i64), bounds: Rectangle) -> Self {
        let width = i64::from(bounds.size.width);
        let height = i64::from(bounds.size.height);
        let near = |v: i64| (-SAFE_COORD..=SAFE_COORD).contains(&v);
        if max.0 - min.0 < width
            && max.1 - min.1 < height
            && near(min.0)
            && near(min.1)
            && near(max.0)
            && near(max.1)
        {
            Self {
                left: i64::MIN,
                top: i64::MIN,
                right: i64::MAX,
                bottom: i64::MAX,
            }
        } else {
            Self::of(bounds)
        }
    }

    /// The part of `bounds` with `i32` coordinates, empty if there is none
    ///
    /// Without the last `i32` column and row, as in [`visible_part`].
    fn of(bounds: Rectangle) -> Self {
        let left = i64::from(bounds.top_left.x);
        let top = i64::from(bounds.top_left.y);
        let last = i64::from(i32::MAX) - 1;
        Self {
            left,
            top,
            right: (left + i64::from(bounds.size.width) - 1).min(last),
            bottom: (top + i64::from(bounds.size.height) - 1).min(last),
        }
    }

    /// The part of the pixels `first..=last` of row `y` inside the window. Only
    /// for rows inside it.
    fn run(&self, first: i64, last: i64, y: i64) -> Option<Rectangle> {
        let (first, last) = (first.max(self.left), last.min(self.right));
        (first <= last).then(|| {
            Rectangle::new(
                Point::new(first as i32, y as i32),
                Size::new((last - first) as u32 + 1, 1),
            )
        })
    }

    /// The part of the pixels from (`left`, `top`) to (`right`, `bottom`) inside
    /// the window, which must be one of [`of`](Self::of).
    fn area(&self, [left, top, right, bottom]: [i64; 4]) -> Option<Rectangle> {
        let (left, right) = (left.max(self.left), right.min(self.right));
        let (top, bottom) = (top.max(self.top), bottom.min(self.bottom));
        (left <= right && top <= bottom).then(|| {
            Rectangle::new(
                Point::new(left as i32, top as i32),
                Size::new((right - left) as u32 + 1, (bottom - top) as u32 + 1),
            )
        })
    }
}

/// Whether `embedded-graphics` can draw `rect` with a centred stroke of `width`:
/// it computes the outline in `i32`.
fn fits_with_stroke(rect: Rectangle, width: u32) -> bool {
    const MAX: i64 = i32::MAX as i64;
    let outside = i64::from(width / 2);
    let fits = |start: i32, len: u32| {
        let start = i64::from(start) - outside;
        // The stroke of a side without pixels is moved by one.
        let len = i64::from(len.max(1)) + 2 * outside;
        start >= i64::from(i32::MIN) && len <= MAX && start + len <= MAX
    };
    fits(rect.top_left.x, rect.size.width) && fits(rect.top_left.y, rect.size.height)
}

/// First and last column and row (left, top, right, bottom) of a rectangle with
/// a centred stroke, and of the part inside the stroke.
///
/// If the stroke covers everything, the part inside is empty and below it.
fn stroked_edges(rect: Rectangle, width: u32) -> ([i64; 4], [i64; 4]) {
    let width = i64::from(width);
    // A centred stroke has its odd pixel inside, as in `embedded-graphics`.
    let (outside, inside) = (width / 2, width - width / 2);
    // It puts the stroke of a side without pixels one further right or down.
    let x = i64::from(rect.top_left.x) + i64::from(rect.size.width == 0);
    let y = i64::from(rect.top_left.y) + i64::from(rect.size.height == 0);
    let right = i64::from(rect.top_left.x) + i64::from(rect.size.width.max(1)) - 1;
    let bottom = i64::from(rect.top_left.y) + i64::from(rect.size.height.max(1)) - 1;
    let outer = [x - outside, y - outside, right + outside, bottom + outside];
    let inner = [x + inside, y + inside, right - inside, bottom - inside];
    if inner[0] > inner[2] || inner[1] > inner[3] {
        return (outer, [outer[0], outer[3] + 1, outer[2], outer[3]]);
    }
    (outer, inner)
}

/// The largest length of an outline edge that is drawn without clipping it
fn line_limit(bounds: Rectangle) -> u64 {
    (u64::from(bounds.size.width) * u64::from(bounds.size.height)).min(4096)
}

/// Main renderer for chart components
pub struct ChartRenderer;

impl ChartRenderer {
    /// Draw a line with the specified style
    ///
    /// The [`LinePattern`] starts at `start`; its dash lengths are documented
    /// there.
    pub fn draw_line<C, D>(
        start: Point,
        end: Point,
        style: &LineStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if let Some(dashes) = Dashes::new(style.pattern, style.width) {
            if style.width == 0 {
                return Ok(());
            }
            return draw_patterned_line(start, end, style, dashes, 0, target)
                .map_err(|_| RenderError::DrawingFailed);
        }

        let primitive_style = PrimitiveStyleBuilder::new()
            .stroke_color(style.color)
            .stroke_width(style.width)
            .build();

        Line::new(start, end)
            .into_styled(primitive_style)
            .draw(target)
            .map_err(|_| RenderError::DrawingFailed)?;

        Ok(())
    }

    /// Draw a series of connected lines (polyline)
    ///
    /// A [`LinePattern`] runs on from one segment to the next.
    pub fn draw_polyline<C, D>(
        points: &[Point],
        style: &LineStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if points.len() < 2 {
            return Ok(());
        }

        let dashes = Dashes::new(style.pattern, style.width).filter(|_| style.width > 0);
        let mut phase = 0;
        for window in points.windows(2) {
            if let [p1, p2] = window {
                if let Some(dashes) = dashes {
                    draw_patterned_line(*p1, *p2, style, dashes, phase, target)
                        .map_err(|_| RenderError::DrawingFailed)?;
                    // The next segment starts on the last pixel of this one.
                    phase = (phase + major_length(*p1, *p2)) % dashes.period();
                } else {
                    Self::draw_line(*p1, *p2, style, target)?;
                }
            }
        }

        Ok(())
    }

    /// Draw a filled rectangle
    ///
    /// A gradient or pattern spans the whole rectangle, but only the part inside
    /// the bounding box of the target is handed over, whatever the size.
    ///
    /// A solid rectangle is handed over whole, unless it is wider or higher than
    /// `i32::MAX` or touches the last `i32` column or row: then it is cut to the
    /// bounding box of the target too.
    pub fn draw_filled_rectangle<C, D>(
        rect: Rectangle,
        fill_style: &FillStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if let Some(color) = fill_style.solid_color() {
            let Some(rect) = drawable_rect(rect, target.bounding_box()) else {
                return Ok(());
            };
            rect.into_styled(PrimitiveStyle::with_fill(color))
                .draw(target)
                .map_err(|_| RenderError::DrawingFailed)?;
        } else if let Some(fill) = ShapeFill::new(fill_style, rect) {
            fill.fill_rect(&rect, target)
                .map_err(|_| RenderError::DrawingFailed)?;
        }
        Ok(())
    }

    /// Draw a rectangle with stroke and optional fill
    ///
    /// A gradient or pattern spans the whole rectangle and covers the pixels a
    /// solid fill covers; the stroke is on top.
    ///
    /// Any rectangle and stroke width can be given. Of a rectangle that does not
    /// fit `i32` with its stroke, only the part inside the bounding box of the
    /// target is handed over, without the last `i32` column and row; an edge that
    /// is not there is not drawn.
    pub fn draw_rectangle<C, D>(
        rect: Rectangle,
        stroke_style: Option<&StrokeStyle<C>>,
        fill_style: Option<&FillStyle<C>>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if let Some(fill) = fill_style.filter(|fill| fill.solid_color().is_none()) {
            return Self::draw_rectangle_pattern(rect, stroke_style, fill, target);
        }

        if !fits_with_stroke(rect, stroke_style.map_or(0, |stroke| stroke.width)) {
            // The colour and not the style, which would link the gradient and
            // pattern code into programs that only draw solid rectangles.
            let color = fill_style.and_then(|fill| fill.solid_color());
            return Self::draw_large_rectangle(rect, stroke_style, color, target);
        }

        let mut style_builder = PrimitiveStyleBuilder::new();

        if let Some(fill) = fill_style {
            if let Some(color) = fill.solid_color() {
                style_builder = style_builder.fill_color(color);
            }
        }

        if let Some(stroke) = stroke_style {
            style_builder = style_builder
                .stroke_color(stroke.color)
                .stroke_width(stroke.width);
        }

        rect.into_styled(style_builder.build())
            .draw(target)
            .map_err(|_| RenderError::DrawingFailed)?;

        Ok(())
    }

    /// Draw a rectangle with a gradient or pattern fill
    ///
    /// Not inlined, so that solid fills do not pay for its stack frame.
    #[inline(never)]
    fn draw_rectangle_pattern<C, D>(
        rect: Rectangle,
        stroke_style: Option<&StrokeStyle<C>>,
        fill_style: &FillStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let fill = ShapeFill::new(fill_style, rect);
        let Some(stroke) = stroke_style else {
            // The same calls as below, without the corner sums of a styled
            // rectangle, which overflow next to the `i32` limits.
            return fill
                .map_or(Ok(()), |fill| fill.fill_rect(&rect, target))
                .map_err(|_| RenderError::DrawingFailed);
        };
        if !fits_with_stroke(rect, stroke.width) {
            let (_, inner) = stroked_edges(rect, stroke.width);
            let area = Window::of(target.bounding_box()).area(inner);
            if let (Some(fill), Some(area)) = (fill, area) {
                fill.fill_rect(&area, target)
                    .map_err(|_| RenderError::DrawingFailed)?;
            }
            return Self::draw_large_rectangle(rect, stroke_style, None, target);
        }
        rect.into_styled(fill_target_style(stroke_style))
            .draw(&mut FillTarget {
                target,
                fill: |area: &Rectangle, target: &mut D| match &fill {
                    Some(fill) => fill.fill_rect(area, target),
                    None => Ok(()),
                },
                stroke: stroke_style.map(|stroke| stroke.color),
            })
            .map_err(|_| RenderError::DrawingFailed)
    }

    /// [`draw_rectangle`](Self::draw_rectangle) for a solid fill and a stroke that
    /// do not fit `i32`: the same pixels, limited to the target.
    ///
    /// Not inlined, so that other rectangles do not pay for its stack frame.
    #[inline(never)]
    fn draw_large_rectangle<C, D>(
        rect: Rectangle,
        stroke_style: Option<&StrokeStyle<C>>,
        fill_color: Option<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let (outer, inner) = stroked_edges(rect, stroke_style.map_or(0, |stroke| stroke.width));
        let [left, top, right, bottom] = inner;
        // Empty for a stroke of width 0
        let stroke_color = stroke_style.map(|stroke| stroke.color);
        let window = Window::of(target.bounding_box());

        for (color, edges) in [
            (fill_color, inner),
            (stroke_color, [outer[0], outer[1], outer[2], top - 1]),
            (stroke_color, [outer[0], bottom + 1, outer[2], outer[3]]),
            (stroke_color, [outer[0], top, left - 1, bottom]),
            (stroke_color, [right + 1, top, outer[2], bottom]),
        ] {
            if let (Some(color), Some(area)) = (color, window.area(edges)) {
                target
                    .fill_solid(&area, color)
                    .map_err(|_| RenderError::DrawingFailed)?;
            }
        }
        Ok(())
    }

    /// Draw a circle
    ///
    /// A gradient or pattern spans the bounding box of the circle and covers the
    /// pixels a solid fill covers; the stroke is on top.
    ///
    /// Any center, radius and stroke width can be given: of a circle that is
    /// larger than the target only the rows on the target are visited. A
    /// gradient or pattern on a circle with a radius above 2^19, or a center
    /// farther than 2^29 from the origin, draws nothing and returns
    /// [`RenderError::DrawingFailed`].
    pub fn draw_circle<C, D>(
        center: Point,
        radius: u32,
        stroke_style: Option<&StrokeStyle<C>>,
        fill_style: Option<&FillStyle<C>>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        // With the outer half of the stroke
        let extent = i64::from(radius) + i64::from(stroke_style.map_or(0, |s| s.width) / 2);
        let (x, y) = (i64::from(center.x), i64::from(center.y));
        let window = Window::new(
            (x - extent, y - extent),
            (x + extent - 1, y + extent - 1),
            target.bounding_box(),
        );
        // `embedded-graphics` visits the whole bounding box and computes squared
        // distances in `i32`, which limits the diameter it can draw.
        if window.left != i64::MIN || extent > i64::from(i16::MAX / 2) {
            return Self::draw_large_circle(center, radius, stroke_style, fill_style, target);
        }

        let circle = Circle::new(
            Point::new(center.x - radius as i32, center.y - radius as i32),
            radius * 2,
        );

        if let Some(fill) = fill_style.filter(|fill| fill.solid_color().is_none()) {
            return Self::draw_circle_pattern(circle, stroke_style, fill, target);
        }

        let mut style_builder = PrimitiveStyleBuilder::new();

        if let Some(fill) = fill_style {
            if let Some(color) = fill.solid_color() {
                style_builder = style_builder.fill_color(color);
            }
        }

        if let Some(stroke) = stroke_style {
            style_builder = style_builder
                .stroke_color(stroke.color)
                .stroke_width(stroke.width);
        }

        circle
            .into_styled(style_builder.build())
            .draw(target)
            .map_err(|_| RenderError::DrawingFailed)?;

        Ok(())
    }

    /// Draw a circle with a gradient or pattern fill
    ///
    /// Not inlined, so that solid fills do not pay for its stack frame.
    #[inline(never)]
    fn draw_circle_pattern<C, D>(
        circle: Circle,
        stroke_style: Option<&StrokeStyle<C>>,
        fill_style: &FillStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let fill = ShapeFill::new(fill_style, circle.bounding_box());
        circle
            .into_styled(fill_target_style(stroke_style))
            .draw(&mut FillTarget {
                target,
                fill: |area: &Rectangle, target: &mut D| match &fill {
                    Some(fill) => fill.fill_rows(area, target),
                    None => Ok(()),
                },
                stroke: stroke_style.map(|stroke| stroke.color),
            })
            .map_err(|_| RenderError::DrawingFailed)
    }

    /// [`draw_circle`](Self::draw_circle) for circles that are large or far away:
    /// the same pixels, computed for the rows on the target only.
    ///
    /// Not inlined, so that other circles do not pay for its stack frame.
    #[inline(never)]
    fn draw_large_circle<C, D>(
        center: Point,
        radius: u32,
        stroke_style: Option<&StrokeStyle<C>>,
        fill_style: Option<&FillStyle<C>>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let (cx, cy) = (i64::from(center.x), i64::from(center.y));
        let r = i64::from(radius);

        let solid = fill_style.and_then(|fill| fill.solid_color());
        let mut shape_fill = None;
        if let Some(fill) = fill_style.filter(|_| solid.is_none()) {
            let representable =
                2 * r <= MAX_PATTERN_EXTENT && cx.abs() <= SAFE_COORD && cy.abs() <= SAFE_COORD;
            let bounds = if representable {
                Rectangle::new(
                    Point::new((cx - r) as i32, (cy - r) as i32),
                    Size::new_equal(2 * radius),
                )
            } else {
                Rectangle::zero()
            };
            // A gradient without colours draws nothing, whatever the size.
            shape_fill = ShapeFill::new(fill, bounds);
            if shape_fill.is_some() && !representable {
                return Err(RenderError::DrawingFailed);
            }
        }

        // Diameters as `embedded-graphics` has them for a centred stroke
        let width = stroke_style.map_or(0, |stroke| stroke.width);
        let stroke = stroke_style.filter(|_| width > 0).map(|s| s.color);
        let diameter = 2 * u64::from(radius);
        let outer = diameter + 2 * u64::from(width / 2);
        let inner = diameter.saturating_sub(2 * u64::from(width / 2 + width % 2));

        // The first and last pixel of a circle of diameter `d` in row `y`
        let span = |d: u64, y: i64| {
            let d = u128::from(d);
            let threshold = if d <= 4 { d * d - d / 2 } else { d * d };
            // Twice the distances from the center, which is between pixels
            let v = u128::from((2 * (y - cy) + 1).unsigned_abs());
            let max_square = threshold.checked_sub(v * v)?.checked_sub(1)?;
            // The largest odd number whose square is not above `max_square`
            let u = max_square.isqrt().div_ceil(2);
            (u > 0).then(|| (cx - u as i64, cx + u as i64 - 1))
        };

        let window = Window::of(target.bounding_box());
        let half = (outer / 2) as i64;
        for y in (cy - half).max(window.top)..=(cy + half - 1).min(window.bottom) {
            let Some((first, last)) = span(outer, y) else {
                continue;
            };
            let (fill_first, fill_last) = span(inner, y).unwrap_or((last + 1, last));
            if let (Some(color), Some(area)) = (stroke, window.run(first, fill_first - 1, y)) {
                target
                    .fill_solid(&area, color)
                    .map_err(|_| RenderError::DrawingFailed)?;
            }
            if let Some(area) = window.run(fill_first, fill_last, y) {
                if let Some(color) = solid {
                    target
                        .fill_solid(&area, color)
                        .map_err(|_| RenderError::DrawingFailed)?;
                } else if let Some(fill) = &shape_fill {
                    fill.fill_rows(&area, target)
                        .map_err(|_| RenderError::DrawingFailed)?;
                }
            }
            if let (Some(color), Some(area)) = (stroke, window.run(fill_last + 1, last, y)) {
                target
                    .fill_solid(&area, color)
                    .map_err(|_| RenderError::DrawingFailed)?;
            }
        }
        Ok(())
    }

    /// Draw a grid
    ///
    /// Vertical lines are `grid_spacing.width` apart, starting at the left edge
    /// of `area`, and horizontal lines `grid_spacing.height` apart, starting at
    /// the top. A spacing of 0 draws no lines in that direction. Lines and parts
    /// of lines that are off the target are skipped, so any `area` and spacing
    /// can be given.
    ///
    /// Lines 1 pixel wide stay inside `area`; wider lines are centred on the same
    /// positions and can reach over its edge. The last column has a line only if
    /// `area.size.width - 1` is a multiple of `grid_spacing.width`, and the last
    /// row likewise: for a closed grid of `n` cells, `s` pixels apart, make the
    /// area `n * s + 1` pixels long. An area without pixels has no grid.
    pub fn draw_grid<C, D>(
        area: Rectangle,
        grid_spacing: Size,
        style: &LineStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let bounds = target.bounding_box();
        if bounds.is_zero_sized() {
            return Ok(());
        }
        let dashes = Dashes::new(style.pattern, style.width).filter(|_| style.width > 0);
        // A line this far outside of the target does not reach into it.
        let margin = i64::from(style.width) + 1;
        let x = GridAxis::new(
            area.top_left.x,
            area.size.width,
            bounds.top_left.x,
            bounds.size.width,
            margin,
        );
        let y = GridAxis::new(
            area.top_left.y,
            area.size.height,
            bounds.top_left.y,
            bounds.size.height,
            margin,
        );
        let mut draw = |start: Point, end: Point, skipped: u64| match dashes {
            // The pattern starts at the edge of `area`, seen or not.
            Some(dashes) => draw_patterned_line(start, end, style, dashes, skipped, target)
                .map_err(|_| RenderError::DrawingFailed),
            None => draw_solid_straight_line(start, end, style.color, style.width, target)
                .map_err(|_| RenderError::DrawingFailed),
        };

        // Draw vertical lines
        if let Some((top, bottom)) = y.visible() {
            for line_x in x.lines(grid_spacing.width) {
                draw(
                    Point::new(line_x, top),
                    Point::new(line_x, bottom),
                    y.skipped(),
                )?;
            }
        }

        // Draw horizontal lines
        if let Some((left, right)) = x.visible() {
            for line_y in y.lines(grid_spacing.height) {
                draw(
                    Point::new(left, line_y),
                    Point::new(right, line_y),
                    x.skipped(),
                )?;
            }
        }

        Ok(())
    }

    /// Clear an area with a background color
    ///
    /// Any area can be given, see
    /// [`draw_filled_rectangle`](Self::draw_filled_rectangle).
    pub fn clear_area<C, D>(area: Rectangle, color: C, target: &mut D) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let fill_style = FillStyle::solid(color);
        Self::draw_filled_rectangle(area, &fill_style, target)
    }

    /// Draw a rectangle filled with a linear gradient (Rgb565 optimized version)
    #[cfg(feature = "color-support")]
    pub fn draw_linear_gradient_rect_rgb565<D, const N: usize>(
        rect: Rectangle,
        gradient: &crate::style::LinearGradient<embedded_graphics::pixelcolor::Rgb565, N>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        D: DrawTarget<Color = embedded_graphics::pixelcolor::Rgb565>,
    {
        use crate::style::GradientInterpolation;

        if !gradient.is_valid() {
            return Ok(());
        }
        let Some(area) = visible_part(&rect, target) else {
            return Ok(());
        };

        LinearSpan {
            bounds: rect,
            direction: gradient.direction(),
            step: 3,
        }
        .fill_rect(&area, |t| gradient.interpolated_color_at(t), target)
        .map_err(|_| RenderError::DrawingFailed)
    }

    /// Draw a rectangle filled with a radial gradient (Rgb565 optimized version)
    #[cfg(feature = "color-support")]
    pub fn draw_radial_gradient_rect_rgb565<D, const N: usize>(
        rect: Rectangle,
        gradient: &crate::style::RadialGradient<embedded_graphics::pixelcolor::Rgb565, N>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        D: DrawTarget<Color = embedded_graphics::pixelcolor::Rgb565>,
    {
        use crate::style::RadialGradientInterpolation;

        if !gradient.is_valid() {
            return Ok(());
        }

        let Some(area) = visible_part(&rect, target) else {
            return Ok(());
        };

        // 3x3 blocks of one colour for speed
        RadialSpan::new(rect, gradient.center(), 3)
            .fill_rows(
                &area,
                |t| gradient.interpolated_color_at_distance(t),
                target,
            )
            .map_err(|_| RenderError::DrawingFailed)
    }
}

/// Clipping utilities for efficient rendering
pub struct ClippingRenderer;

impl ClippingRenderer {
    /// Check if a point is within the clipping bounds
    pub fn is_point_visible(point: Point, bounds: Rectangle) -> bool {
        let (x, y) = (i64::from(point.x), i64::from(point.y));
        let (left, top) = (i64::from(bounds.top_left.x), i64::from(bounds.top_left.y));
        x >= left
            && x < left + i64::from(bounds.size.width)
            && y >= top
            && y < top + i64::from(bounds.size.height)
    }

    /// Check if a rectangle intersects with the clipping bounds
    pub fn is_rectangle_visible(rect: Rectangle, bounds: Rectangle) -> bool {
        // Left, top, and the first column and row after the rectangle
        let edges = |r: Rectangle| {
            let (x, y) = (i64::from(r.top_left.x), i64::from(r.top_left.y));
            let size = r.size;
            (x, y, x + i64::from(size.width), y + i64::from(size.height))
        };
        let (left, top, right, bottom) = edges(rect);
        let (min_x, min_y, max_x, max_y) = edges(bounds);
        !(left >= max_x || right <= min_x || top >= max_y || bottom <= min_y)
    }

    /// Clip a line to the bounds (simplified Cohen-Sutherland algorithm)
    ///
    /// Both returned points are inside the bounds, so the largest coordinates are
    /// those of the last column and row. Returns `None` if no part of the line is
    /// visible, which is always the case for bounds without any pixels. All `i32`
    /// coordinates are supported.
    pub fn clip_line(start: Point, end: Point, bounds: Rectangle) -> Option<(Point, Point)> {
        if bounds.is_zero_sized() {
            return None;
        }

        let (mut x1, mut y1) = (i64::from(start.x), i64::from(start.y));
        let (mut x2, mut y2) = (i64::from(end.x), i64::from(end.y));

        let xmin = i64::from(bounds.top_left.x);
        let ymin = i64::from(bounds.top_left.y);
        let xmax = xmin + i64::from(bounds.size.width) - 1;
        let ymax = ymin + i64::from(bounds.size.height) - 1;

        // Outcodes for the endpoints
        let mut outcode1 = Self::compute_outcode(x1, y1, xmin, ymin, xmax, ymax);
        let mut outcode2 = Self::compute_outcode(x2, y2, xmin, ymin, xmax, ymax);

        loop {
            if (outcode1 | outcode2) == 0 {
                // Both points inside. They lie between the given end points, so they
                // fit in `i32`.
                return Some((
                    Point::new(x1 as i32, y1 as i32),
                    Point::new(x2 as i32, y2 as i32),
                ));
            } else if (outcode1 & outcode2) != 0 {
                // Both points outside same region
                return None;
            } else {
                // Line needs clipping
                let outcode_out = if outcode1 != 0 { outcode1 } else { outcode2 };

                let (x, y) = if (outcode_out & 8) != 0 {
                    // Point is below the last row
                    (x1 + Self::scale(x2 - x1, ymax - y1, y2 - y1), ymax)
                } else if (outcode_out & 4) != 0 {
                    // Point is above the first row
                    (x1 + Self::scale(x2 - x1, ymin - y1, y2 - y1), ymin)
                } else if (outcode_out & 2) != 0 {
                    // Point is to the right
                    (xmax, y1 + Self::scale(y2 - y1, xmax - x1, x2 - x1))
                } else {
                    // Point is to the left
                    (xmin, y1 + Self::scale(y2 - y1, xmin - x1, x2 - x1))
                };

                if outcode_out == outcode1 {
                    x1 = x;
                    y1 = y;
                    outcode1 = Self::compute_outcode(x1, y1, xmin, ymin, xmax, ymax);
                } else {
                    x2 = x;
                    y2 = y;
                    outcode2 = Self::compute_outcode(x2, y2, xmin, ymin, xmax, ymax);
                }
            }
        }
    }

    /// `length * part / whole`, rounded towards zero
    ///
    /// `part` is a section of `whole`: it has the same sign and is not longer. The
    /// product of two `i32` distances can need all 64 bits, so it is unsigned.
    fn scale(length: i64, part: i64, whole: i64) -> i64 {
        let scaled = length.unsigned_abs() * part.unsigned_abs() / whole.unsigned_abs();
        if length < 0 {
            -(scaled as i64)
        } else {
            scaled as i64
        }
    }

    /// Compute outcode for Cohen-Sutherland clipping
    fn compute_outcode(x: i64, y: i64, xmin: i64, ymin: i64, xmax: i64, ymax: i64) -> u8 {
        let mut code = 0;

        if x < xmin {
            code |= 1; // Left
        } else if x > xmax {
            code |= 2; // Right
        }

        if y < ymin {
            code |= 4; // Above
        } else if y > ymax {
            code |= 8; // Below
        }

        code
    }
}

/// Text rendering utilities (when fonts feature is enabled)
pub mod text {
    use super::*;
    use embedded_graphics::mono_font::{MonoFont, MonoTextStyle};
    use embedded_graphics::text::{Baseline, Text};

    /// Text renderer for chart labels and titles
    pub struct TextRenderer;

    impl TextRenderer {
        /// Draw text at the specified position
        ///
        /// Text that would pass the largest `i32` coordinate is not drawn.
        pub fn draw_text<C, D>(
            text: &str,
            position: Point,
            style: &MonoTextStyle<C>,
            target: &mut D,
        ) -> RenderResult<()>
        where
            C: PixelColor,
            D: DrawTarget<Color = C>,
        {
            // embedded-graphics adds up the characters and lines in `i32`. For text
            // without a colour it also adds the spacing after the last character.
            let font = style.font;
            let size = Self::text_size::<C>(text, font);
            let width = size.width.saturating_add(font.character_spacing);
            let below = if style.underline_color.is_none() {
                0
            } else {
                // An underline can be below the characters.
                (font.underline.offset + font.underline.height)
                    .saturating_sub(font.character_size.height)
            };
            let height = size.height.saturating_add(below);
            if position.x.checked_add_unsigned(width).is_none()
                || position.y.checked_add_unsigned(height).is_none()
            {
                return Ok(());
            }

            Text::with_baseline(text, position, *style, Baseline::Top)
                .draw(target)
                .map_err(|_| RenderError::TextRenderingFailed)?;

            Ok(())
        }

        /// Calculate the size of text when rendered
        ///
        /// The width is that of the widest line, with the font's spacing between the
        /// characters. Lines end with `\n` or `\r\n`; every line adds the height of
        /// a character, also an empty one.
        pub fn text_size<C>(text: &str, font: &MonoFont) -> Size {
            let mut size = Size::zero();
            for line in text.split('\n') {
                let line = line.strip_suffix('\r').unwrap_or(line);
                let width = (line.chars().count() as u32
                    * (font.character_size.width + font.character_spacing))
                    .saturating_sub(font.character_spacing);
                size.width = size.width.max(width);
                size.height += font.character_size.height;
            }
            size
        }

        /// Draw centered text within a rectangle
        ///
        /// Text with several lines is centered as one block: the widest line is in
        /// the middle and the other lines start at the same left edge.
        ///
        /// Any container can be given. Text that would pass an `i32` limit is not
        /// drawn.
        pub fn draw_centered_text<C, D>(
            text: &str,
            container: Rectangle,
            style: &MonoTextStyle<C>,
            font: &MonoFont,
            target: &mut D,
        ) -> RenderResult<()>
        where
            C: PixelColor,
            D: DrawTarget<Color = C>,
        {
            let text_size = Self::text_size::<C>(text, font);
            // Rounds towards zero, like a division in `i32`.
            let middle = |start: i32, outer: u32, inner: u32| {
                let start = i64::from(start) + (i64::from(outer) - i64::from(inner)) / 2;
                i32::try_from(start).ok()
            };
            let (Some(x), Some(y)) = (
                middle(container.top_left.x, container.size.width, text_size.width),
                middle(
                    container.top_left.y,
                    container.size.height,
                    text_size.height,
                ),
            ) else {
                return Ok(());
            };

            Self::draw_text(text, Point::new(x, y), style, target)
        }
    }
}

/// Primitive drawing utilities for custom shapes
pub struct PrimitiveRenderer;

impl PrimitiveRenderer {
    /// Draw a triangle
    ///
    /// A gradient or pattern spans the bounding box of the three points and
    /// covers the pixels a solid fill covers. The stroke is on top of every fill.
    ///
    /// Any points can be given: of a triangle that is larger than the target only
    /// the part on the target is filled. An outline edge that is very long (more
    /// pixels than the target's area, or than 4096) is cut to the target first,
    /// which can move its pixels by one. A gradient or pattern on a triangle that
    /// is wider or higher than 2^20 pixels draws nothing and returns
    /// [`RenderError::DrawingFailed`]. Of a triangle next to the `i32` limits the
    /// last `i32` column and row are not drawn.
    // Inlined so that a caller with a solid fill drops the gradient code; otherwise
    // the style stays in the caller's stack frame.
    #[inline(always)]
    pub fn draw_triangle<C, D>(
        p1: Point,
        p2: Point,
        p3: Point,
        stroke_style: Option<&StrokeStyle<C>>,
        fill_style: Option<&FillStyle<C>>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let fill_color = fill_style.and_then(FillStyle::solid_color);
        if let (Some(fill), None) = (fill_style, fill_color) {
            Self::fill_triangle_pattern(p1, p2, p3, fill, target)?;
        }
        Self::draw_solid_triangle(p1, p2, p3, stroke_style, fill_color, target)
    }

    /// Draw a triangle with a solid fill colour or none
    fn draw_solid_triangle<C, D>(
        p1: Point,
        p2: Point,
        p3: Point,
        stroke_style: Option<&StrokeStyle<C>>,
        fill_color: Option<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        // Fill triangle using scanline algorithm
        if let Some(color) = fill_color {
            Self::fill_triangle(p1, p2, p3, color, target)?;
        }

        // For simplicity, draw triangle as three lines
        // A full implementation would use a proper triangle primitive
        if let Some(stroke) = stroke_style {
            let line_style = LineStyle::solid(stroke.color).width(stroke.width);
            Self::draw_edge(p1, p2, &line_style, target)?;
            Self::draw_edge(p2, p3, &line_style, target)?;
            Self::draw_edge(p3, p1, &line_style, target)?;
        }

        Ok(())
    }

    /// Draw an outline edge of a triangle, of any length
    fn draw_edge<C, D>(
        start: Point,
        end: Point,
        style: &LineStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let bounds = target.bounding_box();
        let wide = |p: Point| (i64::from(p.x), i64::from(p.y));
        if major_length(start, end) <= line_limit(bounds) {
            return Self::draw_outline_part(wide(start), wide(end), style, target);
        }
        // Keep what a wide line has beside the target.
        let margin = style.width.min(1 << 16) + 1;
        let around = Rectangle::new(
            Point::new(
                bounds.top_left.x.saturating_sub(margin as i32),
                bounds.top_left.y.saturating_sub(margin as i32),
            ),
            Size::new(
                bounds.size.width.saturating_add(2 * margin),
                bounds.size.height.saturating_add(2 * margin),
            ),
        );
        match ClippingRenderer::clip_line(start, end, around) {
            Some((start, end)) => Self::draw_outline_part(wide(start), wide(end), style, target),
            None => Ok(()),
        }
    }

    /// Draw a solid line that is not much longer than the target, at any position
    fn draw_outline_part<C, D>(
        start: (i64, i64),
        end: (i64, i64),
        style: &LineStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let near = |(x, y): (i64, i64)| x.abs() <= SAFE_COORD && y.abs() <= SAFE_COORD;
        if near(start) && near(end) {
            let point = |(x, y): (i64, i64)| Point::new(x as i32, y as i32);
            ChartRenderer::draw_line(point(start), point(end), style, target)
        } else {
            draw_far_line(start, end, style, target)
        }
    }

    /// The window of the triangle with these corners
    fn triangle_window([p1, p2, p3]: [Point; 3], bounds: Rectangle) -> Window {
        let min = p1.component_min(p2).component_min(p3);
        let max = p1.component_max(p2).component_max(p3);
        Window::new(
            (i64::from(min.x), i64::from(min.y)),
            (i64::from(max.x), i64::from(max.y)),
            bounds,
        )
    }

    /// Fill a triangle with a solid colour using scanline algorithm
    fn fill_triangle<C, D>(
        p1: Point,
        p2: Point,
        p3: Point,
        color: C,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let points = Self::sort_by_y([p1, p2, p3]);
        let window = Self::triangle_window(points, target.bounding_box());
        for y in Self::rows_in(Self::triangle_rows(points), window) {
            let (min_x, max_x) = Self::triangle_span(points, y);
            if let Some(row) = window.run(min_x.into(), max_x.into(), y.into()) {
                target
                    .fill_solid(&row, color)
                    .map_err(|_| RenderError::DrawingFailed)?;
            }
        }
        Ok(())
    }

    /// Fill a triangle with a gradient or pattern
    ///
    /// Not inlined, so that solid fills do not pay for its stack frame.
    #[inline(never)]
    fn fill_triangle_pattern<C, D>(
        p1: Point,
        p2: Point,
        p3: Point,
        fill_style: &FillStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let min = p1.component_min(p2).component_min(p3);
        let max = p1.component_max(p2).component_max(p3);
        let too_large = i64::from(max.x) - i64::from(min.x) >= MAX_PATTERN_EXTENT
            || i64::from(max.y) - i64::from(min.y) >= MAX_PATTERN_EXTENT;
        let bounds = if too_large {
            Rectangle::zero()
        } else {
            Rectangle::with_corners(min, max)
        };
        let Some(fill) = ShapeFill::new(fill_style, bounds) else {
            return Ok(());
        };
        if too_large {
            return Err(RenderError::DrawingFailed);
        }
        let points = Self::sort_by_y([p1, p2, p3]);
        let window = Self::triangle_window(points, target.bounding_box());
        for y in Self::rows_in(Self::triangle_rows(points), window) {
            let (min_x, max_x) = Self::triangle_span(points, y);
            Self::fill_span(min_x, max_x, y, window, &fill, target)?;
        }
        Ok(())
    }

    /// Draw a diamond with one gradient or pattern across both halves
    ///
    /// Not inlined, so that solid fills do not pay for its stack frame.
    #[inline(never)]
    fn draw_diamond_pattern<C, D>(
        [top, right, bottom, left]: [Point; 4],
        stroke_style: Option<&StrokeStyle<C>>,
        fill_style: &FillStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let bounds =
            Rectangle::with_corners(Point::new(left.x, top.y), Point::new(right.x, bottom.y));
        if let Some(fill) = ShapeFill::new(fill_style, bounds) {
            // The halves share the centre column, so each row is a single run.
            let window = Window::new(
                (left.x.into(), top.y.into()),
                (right.x.into(), bottom.y.into()),
                target.bounding_box(),
            );
            for y in Self::rows_in(top.y..=bottom.y, window) {
                let (min_x, _) = Self::triangle_span([top, left, bottom], y);
                let (_, max_x) = Self::triangle_span([top, right, bottom], y);
                Self::fill_span(min_x, max_x, y, window, &fill, target)?;
            }
        }
        Self::draw_solid_diamond([top, right, bottom, left], stroke_style, None, target)
    }

    /// Draw a diamond with a solid fill colour or none
    fn draw_solid_diamond<C, D>(
        [top, right, bottom, left]: [Point; 4],
        stroke_style: Option<&StrokeStyle<C>>,
        fill_color: Option<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if let Some(color) = fill_color {
            Self::fill_triangle(top, right, bottom, color, target)?;
            Self::fill_triangle(top, bottom, left, color, target)?;
        }
        if let Some(stroke) = stroke_style {
            let line_style = LineStyle::solid(stroke.color).width(stroke.width);
            let half = i64::from(right.x) - i64::from(top.x);
            if half.unsigned_abs() > line_limit(target.bounding_box()) {
                let center = Point::new(top.x, right.y);
                Self::draw_diamond_edges(center, half, &line_style, target)?;
            } else {
                let wide = |p: Point| (i64::from(p.x), i64::from(p.y));
                for (start, end) in [(top, right), (right, bottom), (bottom, left), (left, top)] {
                    Self::draw_outline_part(wide(start), wide(end), &line_style, target)?;
                }
            }
        }

        Ok(())
    }

    /// Sort the corners of a triangle by Y coordinate
    fn sort_by_y(mut points: [Point; 3]) -> [Point; 3] {
        // Manual sorting for no_std compatibility
        if points[0].y > points[1].y {
            points.swap(0, 1);
        }
        if points[1].y > points[2].y {
            points.swap(1, 2);
        }
        if points[0].y > points[1].y {
            points.swap(0, 1);
        }
        points
    }

    /// Rows a filled triangle covers. The bottom row of a triangle with a flat
    /// bottom edge is not filled.
    fn triangle_rows([top, mid, bottom]: [Point; 3]) -> core::ops::RangeInclusive<i32> {
        if mid.y == bottom.y && top.y != bottom.y {
            top.y..=bottom.y - 1
        } else {
            top.y..=bottom.y
        }
    }

    /// The rows of `rows` inside the window
    fn rows_in(
        rows: core::ops::RangeInclusive<i32>,
        window: Window,
    ) -> core::ops::RangeInclusive<i32> {
        let first = i64::from(*rows.start()).max(window.top);
        let last = i64::from(*rows.end()).min(window.bottom);
        if first <= last {
            first as i32..=last as i32
        } else {
            #[allow(clippy::reversed_empty_ranges)]
            {
                1..=0
            }
        }
    }

    /// `from` moved `part / whole` of the way to `to`, rounded towards `from`
    ///
    /// `part` is not above `whole`, which is not 0.
    fn along(from: i32, to: i32, part: i64, whole: i64) -> i32 {
        /// `f32` holds every integer up to this one.
        const EXACT: i64 = 1 << 24;
        let length = i64::from(to) - i64::from(from);
        // Most long triangle and diamond edges are vertical: no division.
        if length == 0 {
            return from;
        }
        let offset = if length.abs() <= EXACT && whole <= EXACT {
            // `length`, `whole` and `part` (0..=whole) fit `i32`, whose
            // conversions to and from `f32` are much cheaper than those of
            // `i64` on a processor without an FPU.
            i64::from((length as i32 as f32 * (part as i32 as f32 / whole as i32 as f32)) as i32)
        } else {
            // `length * part / whole` bit by bit, which needs no 64-bit division:
            // that would add about 1 KB to firmware for a Cortex-M.
            let (mut quotient, mut remainder) = (0, 0);
            for bit in (0..32).rev() {
                quotient <<= 1;
                remainder <<= 1;
                if length.unsigned_abs() >> bit & 1 != 0 {
                    remainder += part;
                }
                while remainder >= whole {
                    remainder -= whole;
                    quotient += 1;
                }
            }
            quotient * length.signum()
        };
        (i64::from(from) + offset) as i32
    }

    /// First and last pixel of a filled triangle in row `y`, which must be one of
    /// its [`triangle_rows`](Self::triangle_rows)
    fn triangle_span([top, mid, bottom]: [Point; 3], y: i32) -> (i32, i32) {
        if top.y == bottom.y {
            // All points on same horizontal line
            return (
                top.x.min(mid.x).min(bottom.x),
                top.x.max(mid.x).max(bottom.x),
            );
        }

        let rows = |from: i32, to: i32| i64::from(to) - i64::from(from);
        let x1 = Self::along(top.x, bottom.x, rows(top.y, y), rows(top.y, bottom.y));
        let x2 = if y < mid.y {
            // Upper part (from top to mid)
            Self::along(top.x, mid.x, rows(top.y, y), rows(top.y, mid.y))
        } else {
            // Lower part (from mid to bottom)
            Self::along(mid.x, bottom.x, rows(mid.y, y), rows(mid.y, bottom.y))
        };
        (x1.min(x2), x1.max(x2))
    }

    /// Fill the pixels `min_x..=max_x` of row `y` that are inside the window
    fn fill_span<C, D>(
        min_x: i32,
        max_x: i32,
        y: i32,
        window: Window,
        fill: &ShapeFill<'_, C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let Some(row) = window.run(min_x.into(), max_x.into(), y.into()) else {
            return Ok(());
        };
        fill.fill_rows(&row, target)
            .map_err(|_| RenderError::DrawingFailed)
    }

    /// Draw a diamond shape
    ///
    /// A gradient or pattern spans the bounding box of the whole diamond and covers
    /// the pixels a solid fill covers. The stroke follows the four outer edges and
    /// is on top of every fill.
    ///
    /// Any center and size can be given: of a diamond that is larger than the
    /// target only the part on the target is filled and outlined. A gradient or
    /// pattern on a diamond with a size above 2^20, or with a corner outside of
    /// the `i32` range, draws nothing and returns
    /// [`RenderError::DrawingFailed`]. Of a diamond next to the `i32` limits the
    /// last `i32` column and row are not drawn.
    // Inlined for the same reason as `draw_triangle`.
    #[inline(always)]
    pub fn draw_diamond<C, D>(
        center: Point,
        size: u32,
        stroke_style: Option<&StrokeStyle<C>>,
        fill_style: Option<&FillStyle<C>>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let half = i64::from(size / 2);
        let (x, y) = (i64::from(center.x), i64::from(center.y));
        let fits = |v: i64| i32::try_from(v).is_ok();
        let fill_color = fill_style.and_then(FillStyle::solid_color);
        // The corners below need `i32` and the triangle code rounds in `f32`.
        if 2 * half > MAX_PATTERN_EXTENT
            || !(fits(x - half) && fits(x + half) && fits(y - half) && fits(y + half))
        {
            // `fill_style` itself is not passed on with a solid fill: the style
            // would then stay in the caller's stack frame.
            if let (Some(fill), None) = (fill_style, fill_color) {
                return Self::refuse_large_pattern(fill);
            }
            return Self::draw_large_diamond(center, half, stroke_style, fill_color, target);
        }

        let half_size = half as i32;
        let top = Point::new(center.x, center.y - half_size);
        let right = Point::new(center.x + half_size, center.y);
        let bottom = Point::new(center.x, center.y + half_size);
        let left = Point::new(center.x - half_size, center.y);

        let corners = [top, right, bottom, left];
        if let (Some(fill), None) = (fill_style, fill_color) {
            return Self::draw_diamond_pattern(corners, stroke_style, fill, target);
        }

        Self::draw_solid_diamond(corners, stroke_style, fill_color, target)
    }

    /// The result for a gradient or pattern on a shape too large to fill with
    /// one: a gradient without colours draws nothing, whatever the size.
    #[inline(never)]
    fn refuse_large_pattern<C: PixelColor>(fill_style: &FillStyle<C>) -> RenderResult<()> {
        if ShapeFill::new(fill_style, Rectangle::zero()).is_some() {
            return Err(RenderError::DrawingFailed);
        }
        Ok(())
    }

    /// [`draw_diamond`](Self::draw_diamond) for diamonds whose corners or rows
    /// cannot be handled as usual: exact, and for the rows on the target only.
    #[inline(never)]
    fn draw_large_diamond<C, D>(
        center: Point,
        half: i64,
        stroke_style: Option<&StrokeStyle<C>>,
        fill_color: Option<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if let Some(color) = fill_color {
            let (cx, cy) = (i64::from(center.x), i64::from(center.y));
            let window = Window::of(target.bounding_box());
            for y in (cy - half).max(window.top)..=(cy + half).min(window.bottom) {
                let reach = half - (y - cy).abs();
                if let Some(row) = window.run(cx - reach, cx + reach, y) {
                    target
                        .fill_solid(&row, color)
                        .map_err(|_| RenderError::DrawingFailed)?;
                }
            }
        }

        if let Some(stroke) = stroke_style {
            let line_style = LineStyle::solid(stroke.color).width(stroke.width);
            Self::draw_diamond_edges(center, half, &line_style, target)?;
        }

        Ok(())
    }

    /// The four edges of a diamond, each cut to the target. They are at 45
    /// degrees, so cutting them does not move a pixel.
    fn draw_diamond_edges<C, D>(
        center: Point,
        half: i64,
        style: &LineStyle<C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let (cx, cy) = (i64::from(center.x), i64::from(center.y));
        // Keep what a wide line has beside the target.
        let margin = i64::from(style.width.min(1 << 16)) + 1;
        let mut window = Window::of(target.bounding_box());
        window.left -= margin;
        window.top -= margin;
        window.right += margin;
        window.bottom += margin;

        // First corner and direction of each edge, clockwise from the top
        for (x, y, dx, dy) in [
            (cx, cy - half, 1, 1),
            (cx + half, cy, -1, 1),
            (cx, cy + half, -1, -1),
            (cx - half, cy, 1, -1),
        ] {
            // Steps from the first corner that stay between `low` and `high`
            let steps = |from: i64, direction: i64, low: i64, high: i64| {
                if direction > 0 {
                    (low - from, high - from)
                } else {
                    (from - high, from - low)
                }
            };
            let (first_x, last_x) = steps(x, dx, window.left, window.right);
            let (first_y, last_y) = steps(y, dy, window.top, window.bottom);
            let first = first_x.max(first_y).max(0);
            let last = last_x.min(last_y).min(half);
            if first <= last {
                let at = |n: i64| (x + dx * n, y + dy * n);
                Self::draw_outline_part(at(first), at(last), style, target)?;
            }
        }
        Ok(())
    }
}

/// Animation frame renderer for coordinating animated chart rendering
///
/// [`update`](Self::update) says when a frame is due. The average rate is the
/// frame rate also when it does not divide 1000 ms evenly (60 fps gives frames
/// 16 or 17 ms apart), as long as `update` is called at least that often.
///
/// At most one frame is kept pending: a call that comes late is made up for,
/// but after a long stall only two calls in a row return `true`, and the frames
/// that were missed before are dropped.
///
/// The millisecond clock may wrap (a `u32` does after about 49.7 days). The
/// time between two calls is the wrapping difference of their times when that
/// is at most half the `u32` range (`u32::MAX / 2` ms, about 24.8 days), so a
/// step across the wrap counts in full. A larger difference is read as a clock
/// that went backwards: it counts as no time, and timing goes on from the new
/// value. Calls further apart than half the range cannot be told apart from
/// that.
#[cfg(feature = "animations")]
pub struct AnimationFrameRenderer {
    /// Target frame rate
    frame_rate: u32,
    /// Frames that are due, in thousandths of a frame: elapsed milliseconds
    /// times the frame rate
    time_accumulator: u32,
    /// Last frame timestamp
    last_frame_time: Option<crate::time::Milliseconds>,
}

#[cfg(feature = "animations")]
impl AnimationFrameRenderer {
    /// Create a new animation frame renderer
    ///
    /// The frame rate is limited to 1 to 120 frames per second.
    pub fn new(frame_rate: u32) -> Self {
        Self {
            frame_rate: frame_rate.clamp(1, 120),
            time_accumulator: 0,
            last_frame_time: None,
        }
    }

    /// Update the frame renderer with the current time
    ///
    /// Returns `true` if a frame should be rendered now. The first call only
    /// starts the timing and returns `false`.
    pub fn update(&mut self, current_time: crate::time::Milliseconds) -> bool {
        /// One frame in the units of the accumulator
        const FRAME: u32 = 1000;

        if let Some(last_time) = self.last_frame_time {
            let mut delta = current_time.wrapping_sub(last_time);
            if delta > crate::time::Milliseconds::MAX / 2 {
                delta = 0; // The clock went backwards
            }
            self.time_accumulator = self
                .time_accumulator
                .saturating_add(delta.saturating_mul(self.frame_rate));
            // Keep the frame that is due now, one pending frame and the part
            // of the next one that has passed
            if self.time_accumulator >= 3 * FRAME {
                self.time_accumulator = 2 * FRAME + self.time_accumulator % FRAME;
            }
        }

        self.last_frame_time = Some(current_time);

        if self.time_accumulator >= FRAME {
            self.time_accumulator -= FRAME;
            true // Frame should be rendered
        } else {
            false
        }
    }

    /// Get the current frame rate
    pub fn frame_rate(&self) -> u32 {
        self.frame_rate
    }

    /// Set the target frame rate, limited to 1 to 120 frames per second
    ///
    /// The part of the next frame that has already passed is kept, so a change
    /// neither causes a burst of frames nor a pause longer than one new frame.
    /// The time since the last [`update`](Self::update) counts at the new rate.
    pub fn set_frame_rate(&mut self, fps: u32) {
        self.frame_rate = fps.clamp(1, 120);
    }

    /// Reset the frame timing
    pub fn reset(&mut self) {
        self.time_accumulator = 0;
        self.last_frame_time = None;
    }

    /// Render an animated chart frame
    pub fn render_animated_chart<C, D, T>(
        &self,
        chart: &T,
        data: &T::Data,
        config: &T::Config,
        viewport: embedded_graphics::primitives::Rectangle,
        target: &mut D,
    ) -> crate::error::RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
        T: crate::chart::traits::AnimatedChart<C> + crate::chart::traits::AnimationRenderer<C>,
    {
        if chart.needs_frame_update() {
            chart
                .draw_animated(data, config, viewport, target, 0)
                .map_err(|_| crate::error::RenderError::DrawingFailed)?;
        }
        Ok(())
    }

    /// Check if any charts need frame updates
    pub fn charts_need_update<C>(
        &self,
        charts: &[&dyn crate::chart::traits::AnimationRenderer<C>],
    ) -> bool
    where
        C: PixelColor,
    {
        charts.iter().any(|chart| chart.needs_frame_update())
    }
}

#[cfg(feature = "animations")]
impl Default for AnimationFrameRenderer {
    fn default() -> Self {
        Self::new(60) // Default 60 FPS
    }
}

/// Enhanced chart renderer with animation support
pub struct EnhancedChartRenderer;

impl EnhancedChartRenderer {
    /// Render a chart with optional animation support
    pub fn render_chart<C, D, T>(
        chart: &T,
        data: &T::Data,
        config: &T::Config,
        viewport: embedded_graphics::primitives::Rectangle,
        target: &mut D,
    ) -> crate::error::RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
        T: crate::chart::traits::Chart<C>,
        T::Data: crate::data::DataSeries,
        <T::Data as crate::data::DataSeries>::Item: crate::data::DataPoint,
        <<T::Data as crate::data::DataSeries>::Item as crate::data::DataPoint>::X:
            Into<f32> + Copy + PartialOrd,
        <<T::Data as crate::data::DataSeries>::Item as crate::data::DataPoint>::Y:
            Into<f32> + Copy + PartialOrd,
    {
        chart
            .draw(data, config, viewport, target)
            .map_err(|_| crate::error::RenderError::DrawingFailed)
    }

    /// Render an animated chart
    #[cfg(feature = "animations")]
    pub fn render_animated_chart<C, D, T>(
        chart: &T,
        data: &T::Data,
        config: &T::Config,
        viewport: embedded_graphics::primitives::Rectangle,
        target: &mut D,
    ) -> crate::error::RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
        T: crate::chart::traits::AnimatedChart<C>,
    {
        chart
            .draw_animated(data, config, viewport, target, 0)
            .map_err(|_| crate::error::RenderError::DrawingFailed)
    }

    /// Update and render an animated chart with timing
    #[cfg(feature = "animations")]
    pub fn update_and_render<C, D, T>(
        chart: &mut T,
        data: &T::Data,
        _delta_time: crate::time::Milliseconds,
        config: &T::Config,
        viewport: embedded_graphics::primitives::Rectangle,
        target: &mut D,
    ) -> crate::error::RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
        T: crate::chart::traits::AnimatedChart<C>,
    {
        // Render the animated frame (animation state is controlled externally)
        Self::render_animated_chart(chart, data, config, viewport, target)
    }

    /// Clear a rectangular area with a background color
    pub fn clear_viewport<C, D>(
        viewport: embedded_graphics::primitives::Rectangle,
        color: C,
        target: &mut D,
    ) -> crate::error::RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        ChartRenderer::clear_area(viewport, color, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::mock_display::MockDisplay;
    use embedded_graphics::pixelcolor::Rgb565;

    #[test]
    fn test_clipping_point_visibility() {
        let bounds = Rectangle::new(Point::new(10, 10), Size::new(100, 80));

        assert!(ClippingRenderer::is_point_visible(
            Point::new(50, 50),
            bounds
        ));
        assert!(!ClippingRenderer::is_point_visible(
            Point::new(5, 50),
            bounds
        ));
        assert!(!ClippingRenderer::is_point_visible(
            Point::new(150, 50),
            bounds
        ));
    }

    #[test]
    fn test_clipping_rectangle_visibility() {
        let bounds = Rectangle::new(Point::new(0, 0), Size::new(100, 100));

        // Completely inside
        let inside = Rectangle::new(Point::new(10, 10), Size::new(20, 20));
        assert!(ClippingRenderer::is_rectangle_visible(inside, bounds));

        // Completely outside
        let outside = Rectangle::new(Point::new(150, 150), Size::new(20, 20));
        assert!(!ClippingRenderer::is_rectangle_visible(outside, bounds));

        // Partially overlapping
        let overlapping = Rectangle::new(Point::new(90, 90), Size::new(20, 20));
        assert!(ClippingRenderer::is_rectangle_visible(overlapping, bounds));
    }

    #[test]
    fn test_line_clipping() {
        let bounds = Rectangle::new(Point::new(0, 0), Size::new(100, 100));

        // Line completely inside
        let inside_line =
            ClippingRenderer::clip_line(Point::new(10, 10), Point::new(50, 50), bounds);
        assert!(inside_line.is_some());

        // Line completely outside
        let outside_line =
            ClippingRenderer::clip_line(Point::new(150, 150), Point::new(200, 200), bounds);
        assert!(outside_line.is_none());
    }

    #[test]
    fn test_chart_renderer_line() {
        let mut display = MockDisplay::<Rgb565>::new();
        let style = LineStyle::solid(Rgb565::RED).width(1);

        let result =
            ChartRenderer::draw_line(Point::new(0, 0), Point::new(10, 10), &style, &mut display);

        assert!(result.is_ok());
    }

    #[test]
    fn test_chart_renderer_rectangle() {
        let mut display = MockDisplay::<Rgb565>::new();
        let stroke = StrokeStyle::new(Rgb565::BLUE, 1);
        let fill = FillStyle::solid(Rgb565::GREEN);

        let rect = Rectangle::new(Point::new(5, 5), Size::new(20, 15));
        let result = ChartRenderer::draw_rectangle(rect, Some(&stroke), Some(&fill), &mut display);

        assert!(result.is_ok());
    }
}
