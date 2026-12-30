//! Error bar renderer.
//!
//! Draws `value ± error` whiskers (with optional end caps) in y and,
//! optionally, in x. The renderer is standalone: it is meant to be drawn on
//! top of a `LineChart` or scatter chart
//! that uses the same data bounds, viewport and margins. Set the chart's bounds
//! (its axis ranges, if it has axes) with
//! [`ErrorBarRendererBuilder::bounds`]: the bounds that
//! [`ErrorBarRenderer::draw`] computes otherwise include the error extents,
//! which the chart's do not. It maps data to the
//! screen like `LineChart` does, so the bar centres coincide with the line
//! vertices. With the `fixed-point` and `integer-math` backends `LineChart`
//! rounds positions more coarsely, so a vertex can be off the bar centre: by
//! one pixel for data ranges of 10 or more (measured on viewports up to 1000
//! pixels), and by more for small ranges, with `integer-math` by about 100
//! pixels for a range of 0.01.
//!
//! All storage is heapless and only basic `f32` arithmetic is used, so the
//! module behaves the same for every math backend.
//!
//! ```
//! use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
//! use embedded_charts::data::Point2D;
//! use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
//!
//! let mut data = ErrorBarData::<8>::new();
//! data.push(ErrorPoint::new(Point2D::new(0.0, 1.0), ErrorValue::symmetric(0.5))).unwrap();
//! data.push(ErrorPoint::new(Point2D::new(1.0, 2.0), ErrorValue::asymmetric(0.2, 0.8))).unwrap();
//! let renderer = ErrorBarRenderer::<Rgb565>::builder().color(Rgb565::RED).build();
//! # let _ = (&data, &renderer, Rectangle::new(Point::zero(), Size::new(10, 10)));
//! ```

use crate::chart::traits::Margins;
use crate::data::{DataBounds, Point2D};
use crate::error::{ChartError, ChartResult, DataError};
use embedded_graphics::{draw_target::DrawTarget, prelude::*, primitives::Rectangle};

/// Error extent of one point. Extents are magnitudes (never negative).
///
/// The fields are public, so other values can be stored. [`ErrorBarData::bounds`]
/// and drawing both count a NaN or negative extent as 0, on that side only.
/// An infinite extent is left out of the bounds, and its whisker is drawn to the
/// viewport edge without a cap (in an axis whose bounds are empty, `max <= min`,
/// every value is drawn in the middle instead, and in a plot area one pixel wide
/// or high every value is on that pixel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ErrorValue {
    /// Extent below the value in y (`-lo`)
    pub y_minus: f32,
    /// Extent above the value in y (`+hi`)
    pub y_plus: f32,
    /// Optional x extents `(-lo, +hi)`
    pub x: Option<(f32, f32)>,
}

fn mag(v: f32) -> f32 {
    if v > 0.0 {
        v
    } else {
        0.0
    }
}

impl ErrorValue {
    /// Symmetric y error `±e`. A NaN or negative `e` is stored as 0.
    pub fn symmetric(e: f32) -> Self {
        Self::asymmetric(e, e)
    }

    /// Asymmetric y error `−lo / +hi`. A NaN or negative value is stored as 0.
    /// There is no x error until one is added.
    pub fn asymmetric(lo: f32, hi: f32) -> Self {
        Self {
            y_minus: mag(lo),
            y_plus: mag(hi),
            x: None,
        }
    }

    /// Add a symmetric x error `±e`. A NaN or negative `e` is stored as 0.
    pub fn with_x(self, e: f32) -> Self {
        self.with_x_asymmetric(e, e)
    }

    /// Add an asymmetric x error `−lo / +hi`. A NaN or negative value is stored
    /// as 0. It replaces an x error set before.
    pub fn with_x_asymmetric(mut self, lo: f32, hi: f32) -> Self {
        self.x = Some((mag(lo), mag(hi)));
        self
    }

    /// The extents as `bounds` and drawing use them: NaN and negative
    /// values, which the public fields allow, count as 0.
    fn magnitudes(self) -> Self {
        Self {
            y_minus: mag(self.y_minus),
            y_plus: mag(self.y_plus),
            x: self.x.map(|(lo, hi)| (mag(lo), mag(hi))),
        }
    }
}

/// A data point together with its error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ErrorPoint {
    /// The value (bar centre)
    pub point: Point2D,
    /// The error extents
    pub error: ErrorValue,
}

impl ErrorPoint {
    /// Create an error point
    pub fn new(point: Point2D, error: ErrorValue) -> Self {
        Self { point, error }
    }
}

/// Heapless collection of error points.
#[derive(Debug, Clone)]
pub struct ErrorBarData<const N: usize> {
    points: heapless::Vec<ErrorPoint, N>,
}

impl<const N: usize> ErrorBarData<N> {
    /// Create an empty collection
    pub fn new() -> Self {
        Self {
            points: heapless::Vec::new(),
        }
    }

    /// Append a point; fails with `MemoryFull` when all `N` places are taken,
    /// and the collection stays as it was
    pub fn push(&mut self, p: ErrorPoint) -> ChartResult<()> {
        self.points.push(p).map_err(|_| ChartError::MemoryFull)
    }

    /// Number of points
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Whether there are no points
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Iterate the points
    pub fn iter(&self) -> core::slice::Iter<'_, ErrorPoint> {
        self.points.iter()
    }

    /// Bounds of the values including their error extents. The result is
    /// always finite.
    ///
    /// - A point whose x or y is NaN or infinite is ignored together with its
    ///   extents, as it is when drawing.
    /// - A NaN or negative extent counts as 0, here and when drawing.
    /// - An infinite extent is ignored; the point itself and its other extents
    ///   still count. This only concerns the range: drawing runs that whisker
    ///   to the viewport edge (see [`ErrorValue`]).
    /// - A value plus or minus an extent that overflows `f32` is clamped to
    ///   `f32::MIN..=f32::MAX`. Drawing does not clamp: such an end can lie
    ///   beyond the plot area.
    ///
    /// The limits of an axis are equal if all its values and ends are the same,
    /// as in x for a single point without an x error. Drawing then puts every
    /// value in the middle of that axis.
    ///
    /// # Errors
    ///
    /// [`ChartError::InsufficientData`] if there are no points, and
    /// [`ChartError::DataError`] with [`DataError::InsufficientData`] if there
    /// are points but none has a finite x and y. [`ErrorBarRenderer::draw`]
    /// draws nothing and returns `Ok` in the latter case.
    pub fn bounds(&self) -> ChartResult<DataBounds<f32, f32>> {
        if self.points.is_empty() {
            return Err(ChartError::InsufficientData);
        }
        let (min_x, max_x) = range(&self.points, false, 0.0);
        let (min_y, max_y) = range(&self.points, true, 0.0);
        if min_x > max_x {
            return Err(DataError::InsufficientData.into());
        }
        let [min_x, max_x, min_y, max_y] =
            [min_x, max_x, min_y, max_y].map(|v| v.clamp(f32::MIN, f32::MAX));
        Ok(DataBounds {
            min_x,
            max_x,
            min_y,
            max_y,
        })
    }
}

/// Lowest and highest end in y or x, relative to `origin`, which is
/// subtracted from the values before the extents are added. The lowest is
/// the larger one if no point is finite. An end that overflows is infinite.
fn range(points: &[ErrorPoint], in_y: bool, origin: f32) -> (f32, f32) {
    let finite = |v: f32| mag(if v.is_finite() { v } else { 0.0 });
    let (mut min, mut max) = (f32::INFINITY, f32::NEG_INFINITY);
    for p in points {
        let Point2D { x, y } = p.point;
        if !(x.is_finite() && y.is_finite()) {
            continue;
        }
        let (mut v, mut e) = (x, p.error.x.unwrap_or((0.0, 0.0)));
        if in_y {
            (v, e) = (y, (p.error.y_minus, p.error.y_plus));
        }
        let (lo, hi) = e;
        let v = v - origin;
        let lo = v - finite(lo);
        let hi = v + finite(hi);
        if lo < min {
            min = lo;
        }
        if hi > max {
            max = hi;
        }
    }
    (min, max)
}

/// Choose the origin for drawing an axis and make its bounds relative to it.
///
/// Often `f32` cannot hold the sum of a value and its extent: around 20 its
/// steps are 0.000002, a pixel once the plot spans 0.0004. In a range that is
/// narrow for its values the origin is therefore the lower bound. Subtracting
/// that first is exact there. In other ranges the origin is 0, which leaves
/// every position as it is.
fn shift(points: &[ErrorPoint], in_y: bool, min: &mut f32, max: &mut f32) -> f32 {
    let (origin, span) = (*min, *max - *min);
    if !(span > 0.0 && span * 1024.0 < origin.abs()) {
        return 0.0;
    }
    // Bounds that are those of the data, rounded, stand for the exact ones.
    // Otherwise the outermost ends could miss the edges of the plot area.
    let given = (*min, *max);
    (*min, *max) = (0.0, span);
    if range(points, in_y, 0.0) == given {
        (*min, *max) = range(points, in_y, origin);
    }
    origin
}

impl<const N: usize> Default for ErrorBarData<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// Visual style of the error bars.
#[derive(Debug, Clone, Copy)]
pub struct ErrorBarStyle<C: PixelColor> {
    /// Whisker colour
    pub color: C,
    /// Stroke width of whiskers and caps in pixels; 0 draws nothing. At most 4096
    /// are drawn: a larger value is stored, but drawn as 4096.
    pub line_width: u32,
    /// Cap length in pixels (0 disables caps). A cap is centred on its whisker;
    /// for an even length the extra pixel is to the left of a y whisker and
    /// above an x whisker. A zero extent has its cap too, across the centre.
    pub cap_width: u32,
}

/// One axis of the plot area.
struct PlotAxis {
    min: f32,
    max: f32,
    /// `max - min`, computed once per axis. It can be infinite.
    span: f32,
    /// `len - 1` in `f32`, the offset of the last pixel.
    last: f32,
    /// Pixel of `min`
    start: i64,
    len: u32,
    /// Whether the pixels are counted against the axis, as in y
    down: bool,
}

impl PlotAxis {
    /// Pixel of the value `v` plus a signed extent `e`. The sum may lie beyond
    /// the `f32` range, and the pixel beyond that of `i32`.
    // Not inlined, because drawing calls it in six places.
    #[inline(never)]
    fn position(&self, v: f32, e: f32) -> i64 {
        let (min, max) = (self.min, self.max);
        // Position in `min..max` as a fraction. If a sum or difference
        // overflows, all operands are divided by 4 first: at most three of them
        // are added up. An infinite operand stays infinite.
        let n = if max > min {
            let (offset, span) = (v + e - min, self.span);
            if offset.is_finite() && span.is_finite() {
                offset / span
            } else {
                (v / 4.0 + e / 4.0 - min / 4.0) / (max / 4.0 - min / 4.0)
            }
        } else {
            0.5
        };
        // Offsets are clamped first: an infinite or huge value saturates the
        // float-to-int cast and would overflow the sum. `f32` holds lengths up
        // to 2^24 exactly; in a longer plot the upper bound can round to a pixel
        // past the last one.
        let mut off = (n * self.last).clamp(-1.0e10, 1.0e10) as i64;
        if n <= 1.0 && self.len > 1 << 24 {
            off = off.min(self.len as i64 - 1);
        }
        if self.down {
            off = -off;
        }
        self.start + off
    }
}

/// Renders error bars.
#[derive(Debug, Clone)]
pub struct ErrorBarRenderer<C: PixelColor> {
    style: ErrorBarStyle<C>,
    margins: Margins,
    bounds: Option<DataBounds<f32, f32>>,
}

impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> ErrorBarRenderer<C> {
    /// Create a renderer with default style (red, width 1, cap 5, margins 10)
    ///
    /// On a one-bit (`BinaryColor`) display this red becomes `Off`, so the bars
    /// cannot be seen on a black background: set the colour with
    /// [`ErrorBarRendererBuilder::color`].
    pub fn new() -> Self {
        Self::builder().build()
    }

    /// Start building a renderer
    pub fn builder() -> ErrorBarRendererBuilder<C> {
        ErrorBarRendererBuilder::new()
    }
}

impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> Default for ErrorBarRenderer<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor> ErrorBarRenderer<C> {
    /// Stroke width used for drawing: the stored value, bounded so that huge
    /// widths cannot overflow inside `embedded-graphics` or make a draw hang.
    fn draw_line_width(width: u32) -> u32 {
        width.min(1 << 12)
    }

    /// Current style
    pub fn style(&self) -> &ErrorBarStyle<C> {
        &self.style
    }

    /// Map a data position to the screen as `LineChart` does for the same
    /// bounds, viewport and margins (to the pixel, except for the coarser
    /// `fixed-point` and `integer-math` backends, see the module documentation).
    /// The other exception is a range wider than `f32::MAX` (for example
    /// `-f32::MAX..f32::MAX`), or a value further than that from the lower
    /// bound: both are mapped to scale here, but `LineChart` does not handle
    /// them.
    ///
    /// The `bounds` argument is used, not the configured ones. A value outside
    /// them maps beyond the plot area, or onto its edge if it is less than a
    /// pixel away. On an axis with equal or reversed limits every value maps to
    /// the middle. Nothing is checked: with NaN or infinite input, or margins
    /// that leave no plot area, the result has no meaning, even if it looks
    /// like a position in the plot, so check the input first.
    pub fn to_screen(
        &self,
        x: f32,
        y: f32,
        viewport: Rectangle,
        bounds: &DataBounds<f32, f32>,
    ) -> Point {
        let [x_axis, y_axis] = self.plot_axes(viewport, bounds);
        let (x, y) = (x_axis.position(x, 0.0), y_axis.position(y, 0.0));
        let fit = |v: i64| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        Point::new(fit(x), fit(y))
    }

    /// The x and the y axis of the plot area.
    fn plot_axes(&self, viewport: Rectangle, bounds: &DataBounds<f32, f32>) -> [PlotAxis; 2] {
        let area = self.margins.apply_to(viewport).size;
        // Not the corner from `apply_to`, which saturates at `i32::MAX`.
        let left = viewport.top_left.x as i64 + self.margins.left as i64;
        let top = viewport.top_left.y as i64 + self.margins.top as i64;
        [
            PlotAxis {
                min: bounds.min_x,
                max: bounds.max_x,
                span: bounds.max_x - bounds.min_x,
                last: area.width as f32 - 1.0,
                start: left,
                len: area.width,
                down: false,
            },
            PlotAxis {
                min: bounds.min_y,
                max: bounds.max_y,
                span: bounds.max_y - bounds.min_y,
                last: area.height as f32 - 1.0,
                start: top + area.height as i64 - 1,
                len: area.height,
                down: true,
            },
        ]
    }

    /// Draw using the explicit bounds if configured, else bounds computed
    /// from the data including error extents.
    ///
    /// # Errors
    ///
    /// As [`Self::draw_with_bounds`].
    pub fn draw<D, const N: usize>(
        &self,
        data: &ErrorBarData<N>,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let bounds = match self.bounds {
            Some(b) => b,
            None => match data.bounds() {
                Ok(b) => b,
                // No finite point: there is nothing to draw.
                Err(ChartError::DataError(DataError::InsufficientData)) => return Ok(()),
                Err(e) => return Err(e),
            },
        };
        self.draw_with_bounds(data, viewport, &bounds, target)
    }

    /// Draw with explicit data bounds (e.g. those of the chart underneath),
    /// instead of any configured ones. Whiskers and caps, with their whole stroke
    /// width, are clipped to the viewport; a cap whose whisker end is clipped is
    /// omitted. Nothing is drawn in column or row `i32::MAX`.
    ///
    /// A point whose centre maps outside the viewport is skipped entirely,
    /// even if its whiskers would reach inside (for example `x = 12` with an
    /// x error of 6 over x bounds `0..10` and no margins). A point outside the
    /// bounds whose centre is still inside the viewport (in a margin) is drawn.
    ///
    /// On an axis with equal or reversed limits, every value is drawn in the
    /// middle.
    ///
    /// If any of the four bounds is NaN or infinite, no point can be placed:
    /// nothing is drawn and the result is `Ok`. This holds for
    /// [`Self::draw`] with configured bounds too, and for margins that leave no
    /// plot area.
    ///
    /// On an axis where the bounds equal those of [`ErrorBarData::bounds`], the
    /// outermost ends lie on the edges of the plot area. If the range is only a
    /// few hundred `f32` steps of the values wide, the centres can then be
    /// pixels away from [`Self::to_screen`], as `f32` cannot hold these ends.
    ///
    /// # Errors
    ///
    /// [`ChartError::InsufficientData`] if `data` has no points, and
    /// [`ChartError::RenderingError`] if the target fails.
    pub fn draw_with_bounds<D, const N: usize>(
        &self,
        data: &ErrorBarData<N>,
        viewport: Rectangle,
        bounds: &DataBounds<f32, f32>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        self.draw_slice(&data.points, viewport, bounds, target)
    }

    /// Draw points of any capacity, so that data sets of several capacities
    /// share one copy of the code.
    fn draw_slice<D>(
        &self,
        points: &[ErrorPoint],
        viewport: Rectangle,
        bounds: &DataBounds<f32, f32>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if points.is_empty() {
            return Err(ChartError::InsufficientData);
        }
        let b = bounds;
        if [b.min_x, b.max_x, b.min_y, b.max_y]
            .iter()
            .any(|v| !v.is_finite())
        {
            return Ok(());
        }
        let area = self.margins.apply_to(viewport).size;
        if area.width == 0 || area.height == 0 {
            return Ok(());
        }
        let mut bounds = *b;
        let ox = shift(points, false, &mut bounds.min_x, &mut bounds.max_x);
        let oy = shift(points, true, &mut bounds.min_y, &mut bounds.max_y);
        let [x_axis, y_axis] = self.plot_axes(viewport, &bounds);
        let width = Self::draw_line_width(self.style.line_width);
        // Positions stay i64 until they are cut to the viewport: near the limits
        // of i32 a clamped one would look as if it were inside.
        let (vx0, vy0) = (viewport.top_left.x as i64, viewport.top_left.y as i64);
        let vx1 = vx0 + viewport.size.width as i64 - 1;
        let vy1 = vy0 + viewport.size.height as i64 - 1;
        // Stroke rows and columns before the centre line. Halved as `u32`: at
        // opt-level z an `i64` division links a 64-bit division routine.
        let w = width as i64;
        let above = (width / 2) as i64;
        let left_of = (width.saturating_sub(1) / 2) as i64;
        // Cap pixels before (left of, above) and after the whisker.
        let before = (self.style.cap_width / 2) as i64;
        let after = (self.style.cap_width.saturating_sub(1) / 2) as i64;
        let cap = self.style.cap_width > 0;

        // The stroke of a line drawn rightwards, and of one drawn downwards, as
        // the first and last column and row: `[x0, y0, x1, y1]`.
        let across = |x0: i64, x1: i64, y: i64| [x0, y - above, x1, y - above + w - 1];
        let down = |x: i64, y0: i64, y1: i64| [x - left_of, y0, x - left_of + w - 1, y1];

        for p in points {
            if width == 0 || !(p.point.x.is_finite() && p.point.y.is_finite()) {
                continue;
            }
            let (x, y) = (p.point.x - ox, p.point.y - oy);
            let (cx, cy) = (x_axis.position(x, 0.0), y_axis.position(y, 0.0));
            if cx < vx0 || cx > vx1 || cy < vy0 || cy > vy1 {
                continue;
            }
            let e = p.error.magnitudes();
            let (top, bot) = (y_axis.position(y, e.y_plus), y_axis.position(y, -e.y_minus));
            let (l, r) = e.x.map_or((0, 0), |(lo, hi)| {
                (x_axis.position(x, -lo), x_axis.position(x, hi))
            });
            // Every whisker and cap is axis-aligned, so it is one `fill_solid`
            // rectangle (a single window set-up) with the pixels of the styled
            // `Line`, cut to the viewport because the stroke reaches past the
            // centre line. All six are drawn by the same code to keep it small.
            for part in 0..6 {
                if part >= 3 && e.x.is_none() {
                    break;
                }
                let [x0, y0, x1, y1] = match part {
                    // y whisker (screen y grows downwards)
                    0 => {
                        let (ty, by) = (top.max(vy0), bot.min(vy1));
                        if ty == by {
                            // A line of one pixel counts as horizontal.
                            across(cx, cx, ty)
                        } else {
                            down(cx, ty, by)
                        }
                    }
                    3 => across(l, r, cy),
                    1 | 2 => {
                        let y = if part == 1 { top } else { bot };
                        if !cap || y < vy0 || y > vy1 {
                            continue;
                        }
                        across(cx - before, cx + after, y)
                    }
                    _ => {
                        let x = if part == 4 { l } else { r };
                        if !cap || x < vx0 || x > vx1 {
                            continue;
                        }
                        down(x, cy - before, cy + after)
                    }
                };
                // Rectangles must not end past i32::MAX.
                let last = i32::MAX as i64 - 1;
                let (mut x0, mut y0) = (x0.max(vx0), y0.max(vy0));
                let (mut x1, mut y1) = (x1.min(vx1).min(last), y1.min(vy1).min(last));
                // embedded-graphics cannot add a side longer than i32::MAX to a
                // corner, so such a rectangle is cut to the target too.
                if (x1 - x0).max(y1 - y0) >= i32::MAX as i64 {
                    let b = target.bounding_box();
                    let (bx, by) = (b.top_left.x as i64, b.top_left.y as i64);
                    (x0, y0) = (x0.max(bx), y0.max(by));
                    x1 = x1.min(bx + b.size.width as i64 - 1);
                    y1 = y1.min(by + b.size.height as i64 - 1);
                }
                if x0 > x1 || y0 > y1 {
                    continue;
                }
                let size = Size::new((x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32);
                let rect = Rectangle::new(Point::new(x0 as i32, y0 as i32), size);
                target
                    .fill_solid(&rect, self.style.color)
                    .map_err(|_| ChartError::RenderingError)?;
            }
        }
        Ok(())
    }
}

/// Builder for [`ErrorBarRenderer`].
#[derive(Debug, Clone)]
pub struct ErrorBarRendererBuilder<C: PixelColor> {
    style: ErrorBarStyle<C>,
    margins: Margins,
    bounds: Option<DataBounds<f32, f32>>,
}

impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> ErrorBarRendererBuilder<C> {
    /// New builder with defaults
    pub fn new() -> Self {
        Self {
            style: ErrorBarStyle {
                color: embedded_graphics::pixelcolor::Rgb565::RED.into(),
                line_width: 1,
                cap_width: 5,
            },
            margins: Margins::all(10),
            bounds: None,
        }
    }
}

impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> Default
    for ErrorBarRendererBuilder<C>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor> ErrorBarRendererBuilder<C> {
    /// Colour of whiskers and caps. The default is red, which cannot be seen on a
    /// black one-bit display (see [`ErrorBarRenderer::new`]).
    pub fn color(mut self, color: C) -> Self {
        self.style.color = color;
        self
    }

    /// Stroke width of whiskers and caps (0 draws nothing); at most 4096 pixels
    /// are drawn, see [`ErrorBarStyle::line_width`]
    pub fn line_width(mut self, width: u32) -> Self {
        self.style.line_width = width;
        self
    }

    /// Cap length in pixels (0 = no caps), see [`ErrorBarStyle::cap_width`]
    pub fn cap_width(mut self, width: u32) -> Self {
        self.style.cap_width = width;
        self
    }

    /// Margins; must match the chart drawn underneath
    pub fn margins(mut self, margins: Margins) -> Self {
        self.margins = margins;
        self
    }

    /// Explicit data bounds, to align with a chart drawn over the same bounds.
    /// Only [`ErrorBarRenderer::draw`] uses them.
    pub fn bounds(mut self, bounds: DataBounds<f32, f32>) -> Self {
        self.bounds = Some(bounds);
        self
    }

    /// Build the renderer
    pub fn build(self) -> ErrorBarRenderer<C> {
        ErrorBarRenderer {
            style: self.style,
            margins: self.margins,
            bounds: self.bounds,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{mock_display::MockDisplay, pixelcolor::BinaryColor};

    fn vp() -> Rectangle {
        Rectangle::new(Point::zero(), Size::new(21, 21))
    }

    fn bnd() -> DataBounds<f32, f32> {
        DataBounds {
            min_x: 0.0,
            max_x: 10.0,
            min_y: 0.0,
            max_y: 10.0,
        }
    }

    fn render(r: &ErrorBarRenderer<BinaryColor>, d: &ErrorBarData<4>) -> MockDisplay<BinaryColor> {
        let mut m = MockDisplay::new();
        m.set_allow_overdraw(true);
        r.draw_with_bounds(d, vp(), &bnd(), &mut m).unwrap();
        m
    }

    fn rend(cap: u32) -> ErrorBarRenderer<BinaryColor> {
        ErrorBarRenderer::builder()
            .color(BinaryColor::On)
            .cap_width(cap)
            .margins(Margins::all(0))
            .build()
    }

    fn one(x: f32, y: f32, e: ErrorValue) -> ErrorBarData<4> {
        let mut d = ErrorBarData::new();
        d.push(ErrorPoint::new(Point2D::new(x, y), e)).unwrap();
        d
    }

    #[test]
    fn symmetric_bar_with_caps() {
        let m = render(&rend(5), &one(5.0, 5.0, ErrorValue::symmetric(2.0)));
        m.assert_pattern(&[
            "                     ",
            "                     ",
            "                     ",
            "                     ",
            "                     ",
            "                     ",
            "        #####        ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "        #####        ",
        ]);
    }

    #[test]
    fn asymmetric_bar_no_caps() {
        let m = render(&rend(0), &one(5.0, 5.0, ErrorValue::asymmetric(1.0, 3.0)));
        m.assert_pattern(&[
            "                     ",
            "                     ",
            "                     ",
            "                     ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
        ]);
    }

    #[test]
    fn x_error_bar() {
        let m = render(
            &rend(3),
            &one(5.0, 5.0, ErrorValue::symmetric(0.0).with_x(2.0)),
        );
        m.assert_pattern(&[
            "                     ",
            "                     ",
            "                     ",
            "                     ",
            "                     ",
            "                     ",
            "                     ",
            "                     ",
            "                     ",
            "      #       #      ",
            "      #########      ",
            "      #       #      ",
        ]);
    }

    #[test]
    fn whisker_clipped_at_viewport_edge() {
        let m = render(&rend(5), &one(5.0, 8.0, ErrorValue::symmetric(5.0)));
        m.assert_pattern(&[
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "          #          ",
            "        #####        ",
        ]);
    }

    #[test]
    fn bounds_include_error_extents() {
        let d = one(2.0, 3.0, ErrorValue::asymmetric(1.0, 4.0).with_x(0.5));
        let b = d.bounds().unwrap();
        assert_eq!((b.min_x, b.max_x, b.min_y, b.max_y), (1.5, 2.5, 2.0, 7.0));
        assert!(ErrorBarData::<2>::new().bounds().is_err());
    }

    #[test]
    fn capacity_is_enforced() {
        let mut d = ErrorBarData::<1>::new();
        let p = ErrorPoint::new(Point2D::new(0.0, 0.0), ErrorValue::symmetric(1.0));
        d.push(p).unwrap();
        assert_eq!(d.push(p), Err(ChartError::MemoryFull));
    }

    #[cfg(feature = "line")]
    #[test]
    fn overlay_matches_line_chart_vertices() {
        use crate::chart::line::LineChart;
        use crate::chart::traits::{Chart, ChartBuilder};
        use crate::data::series::StaticDataSeries;

        let pts = [(0.0f32, 1.0f32), (1.0, 3.0), (2.0, 2.0), (3.0, 5.0)];
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        let mut ebd = ErrorBarData::<8>::new();
        for (x, y) in pts {
            series.push(Point2D::new(x, y)).unwrap();
            ebd.push(ErrorPoint::new(
                Point2D::new(x, y),
                ErrorValue::symmetric(0.0),
            ))
            .unwrap();
        }
        let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
        let margins = Margins::all(8);
        let chart = LineChart::<BinaryColor>::builder()
            .line_color(BinaryColor::On)
            .line_width(1)
            .margins(margins)
            .build()
            .unwrap();
        let mut line_disp = MockDisplay::<BinaryColor>::new();
        line_disp.set_allow_overdraw(true);
        chart
            .draw(&series, chart.config(), viewport, &mut line_disp)
            .unwrap();

        // Bounds the chart derives from its data
        let bounds = series.bounds().unwrap();
        let r = ErrorBarRenderer::builder()
            .color(BinaryColor::On)
            .cap_width(0)
            .margins(margins)
            .bounds(bounds)
            .build();
        // Bars with real error, drawn over the same display (overdraw ok)
        let mut ebd2 = ErrorBarData::<8>::new();
        for p in ebd.iter() {
            ebd2.push(ErrorPoint::new(p.point, ErrorValue::symmetric(0.5)))
                .unwrap();
        }
        let mut bar_disp = MockDisplay::<BinaryColor>::new();
        bar_disp.set_allow_overdraw(true);
        r.draw(&ebd2, viewport, &mut bar_disp).unwrap();
        r.draw(&ebd2, viewport, &mut line_disp).unwrap();

        for (x, y) in pts {
            let c = r.to_screen(x, y, viewport, &bounds);
            assert_eq!(line_disp.get_pixel(c), Some(BinaryColor::On));
            assert_eq!(bar_disp.get_pixel(c), Some(BinaryColor::On));
        }
    }
}
