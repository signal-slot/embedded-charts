//! Rendering utilities for chart components.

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
    let offset = area.top_left - bounds.top_left;
    let (left, top) = (offset.x.max(0) as u32, offset.y.max(0) as u32);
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
        let left = (area.top_left.x - self.bounds.top_left.x).max(0) as u32;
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
        let diagonal = width - 1 + (height - 1);
        match self.direction {
            GradientDirection::Horizontal => fill_rows(
                area,
                &self.bounds,
                1,
                |x, _| color_at(gradient_position(x, width - 1)),
                target,
            ),
            GradientDirection::Vertical => {
                let top = (area.top_left.y - self.bounds.top_left.y).max(0) as u32;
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
                |x, y| color_at(gradient_position(x + y, diagonal)),
                target,
            ),
            GradientDirection::ReverseDiagonal => fill_rows(
                area,
                &self.bounds,
                self.step,
                |x, y| {
                    color_at(gradient_position(
                        (width - 1).saturating_sub(x) + y,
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
    /// Centre relative to the top-left corner of the bounds
    center: Point,
    /// Distance from the centre to the farthest corner
    max_dist: f32,
    /// Block size
    step: u32,
}

impl RadialSpan {
    /// `center` is in percent of the bounds, as in `RadialGradient`.
    fn new(bounds: Rectangle, center: Point, step: u32) -> Self {
        let (width, height) = (bounds.size.width as i32, bounds.size.height as i32);
        let center = if bounds.size == Size::new(1, 1) {
            // A single pixel has the first colour wherever the centre is.
            Point::zero()
        } else {
            Point::new(width * center.x / 100, height * center.y / 100)
        };
        let max_dx = center.x.abs().max((width - center.x).abs()) as f32;
        let max_dy = center.y.abs().max((height - center.y).abs()) as f32;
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
                let dx = (x as i32 - self.center.x) as f32;
                let dy = (y as i32 - self.center.y) as f32;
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

    /// Fill a rectangle inside the bounds.
    fn fill_rect<D>(&self, area: &Rectangle, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = C>,
    {
        match self {
            Self::Linear(gradient, span) => span.fill_rect(area, |t| gradient.color_at(t), target),
            _ => self.fill_rows(area, target),
        }
    }

    /// Fill an area inside the bounds with one call per row.
    fn fill_rows<D>(&self, area: &Rectangle, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = C>,
    {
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
    let solid = PrimitiveStyle::with_stroke(style.color, style.width);
    if start == end {
        if dashes.is_on(phase) {
            Line::new(start, end).into_styled(solid).draw(target)?;
        }
        return Ok(());
    }
    if start.y == end.y || start.x == end.x {
        return draw_straight_runs(start, end, style, dashes, phase, target);
    }

    // The pixels of the solid line, cut along the major axis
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

    /// Draw a circle
    ///
    /// A gradient or pattern spans the bounding box of the circle and covers the
    /// pixels a solid fill covers; the stroke is on top.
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
            None => Self::draw_line(start, end, style, target),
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

        LinearSpan {
            bounds: rect,
            direction: gradient.direction(),
            step: 3,
        }
        .fill_rect(&rect, |t| gradient.interpolated_color_at(t), target)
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

        // 3x3 blocks of one colour for speed
        RadialSpan::new(rect, gradient.center(), 3)
            .fill_rows(
                &rect,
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
        point.x >= bounds.top_left.x
            && point.x < bounds.top_left.x + bounds.size.width as i32
            && point.y >= bounds.top_left.y
            && point.y < bounds.top_left.y + bounds.size.height as i32
    }

    /// Check if a rectangle intersects with the clipping bounds
    pub fn is_rectangle_visible(rect: Rectangle, bounds: Rectangle) -> bool {
        !(rect.top_left.x >= bounds.top_left.x + bounds.size.width as i32
            || rect.top_left.x + rect.size.width as i32 <= bounds.top_left.x
            || rect.top_left.y >= bounds.top_left.y + bounds.size.height as i32
            || rect.top_left.y + rect.size.height as i32 <= bounds.top_left.y)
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
            let x =
                container.top_left.x + (container.size.width as i32 - text_size.width as i32) / 2;
            let y =
                container.top_left.y + (container.size.height as i32 - text_size.height as i32) / 2;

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
            ChartRenderer::draw_line(p1, p2, &line_style, target)?;
            ChartRenderer::draw_line(p2, p3, &line_style, target)?;
            ChartRenderer::draw_line(p3, p1, &line_style, target)?;
        }

        Ok(())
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
        for y in Self::triangle_rows(points) {
            let (min_x, max_x) = Self::triangle_span(points, y);
            Self::draw_horizontal_line(min_x, max_x, y, color, target)?;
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
        let bounds = Rectangle::with_corners(
            p1.component_min(p2).component_min(p3),
            p1.component_max(p2).component_max(p3),
        );
        let Some(fill) = ShapeFill::new(fill_style, bounds) else {
            return Ok(());
        };
        let points = Self::sort_by_y([p1, p2, p3]);
        for y in Self::triangle_rows(points) {
            let (min_x, max_x) = Self::triangle_span(points, y);
            Self::fill_span(min_x, max_x, y, &fill, target)?;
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
            for y in top.y..=bottom.y {
                let (min_x, _) = Self::triangle_span([top, left, bottom], y);
                let (_, max_x) = Self::triangle_span([top, right, bottom], y);
                Self::fill_span(min_x, max_x, y, &fill, target)?;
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
            for (start, end) in [(top, right), (right, bottom), (bottom, left), (left, top)] {
                ChartRenderer::draw_line(start, end, &line_style, target)?;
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

        let alpha = (y - top.y) as f32 / (bottom.y - top.y) as f32;
        let x1 = top.x + ((bottom.x - top.x) as f32 * alpha) as i32;
        let x2 = if y < mid.y {
            // Upper part (from top to mid)
            let beta = (y - top.y) as f32 / (mid.y - top.y) as f32;
            top.x + ((mid.x - top.x) as f32 * beta) as i32
        } else {
            // Lower part (from mid to bottom)
            let beta = (y - mid.y) as f32 / (bottom.y - mid.y) as f32;
            mid.x + ((bottom.x - mid.x) as f32 * beta) as i32
        };
        (x1.min(x2), x1.max(x2))
    }

    /// Fill the pixels `min_x..=max_x` of row `y`
    fn fill_span<C, D>(
        min_x: i32,
        max_x: i32,
        y: i32,
        fill: &ShapeFill<'_, C>,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let row = Rectangle::new(
            Point::new(min_x, y),
            Size::new((max_x - min_x) as u32 + 1, 1),
        );
        fill.fill_rows(&row, target)
            .map_err(|_| RenderError::DrawingFailed)
    }

    /// Draw a horizontal line from x1 to x2 at y coordinate
    fn draw_horizontal_line<C, D>(
        x1: i32,
        x2: i32,
        y: i32,
        color: C,
        target: &mut D,
    ) -> RenderResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        let (lo, hi) = if x1 <= x2 { (x1, x2) } else { (x2, x1) };
        target
            .fill_solid(
                &Rectangle::new(Point::new(lo, y), Size::new((hi - lo) as u32 + 1, 1)),
                color,
            )
            .map_err(|_| RenderError::DrawingFailed)?;
        Ok(())
    }

    /// Draw a diamond shape
    ///
    /// A gradient or pattern spans the bounding box of the whole diamond and covers
    /// the pixels a solid fill covers. The stroke follows the four outer edges and
    /// is on top of every fill.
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
        let half_size = size as i32 / 2;
        let top = Point::new(center.x, center.y - half_size);
        let right = Point::new(center.x + half_size, center.y);
        let bottom = Point::new(center.x, center.y + half_size);
        let left = Point::new(center.x - half_size, center.y);

        let corners = [top, right, bottom, left];
        let fill_color = fill_style.and_then(FillStyle::solid_color);
        if let (Some(fill), None) = (fill_style, fill_color) {
            return Self::draw_diamond_pattern(corners, stroke_style, fill, target);
        }

        Self::draw_solid_diamond(corners, stroke_style, fill_color, target)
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
