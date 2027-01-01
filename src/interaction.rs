//! Viewport zoom/pan and nearest-point hit testing
//!
//! Input-device-independent interaction: [`DataViewport`] zoom/pan over data
//! bounds and nearest-data-point hit testing.
//!
//! Nothing in this module knows about touch panels, mice or buttons. An
//! application translates its own input events into calls such as
//! [`DataViewport::zoom_at_screen`], [`DataViewport::pan_screen`] and
//! [`find_nearest_point`], then redraws its chart over
//! [`DataViewport::visible`].
//!
//! [`DataViewport`]: crate::interaction::DataViewport
//! [`DataViewport::zoom_at_screen`]: crate::interaction::DataViewport::zoom_at_screen
//! [`DataViewport::pan_screen`]: crate::interaction::DataViewport::pan_screen
//! [`find_nearest_point`]: crate::interaction::find_nearest_point
//! [`DataViewport::visible`]: crate::interaction::DataViewport::visible
//!
//! # Screen mapping
//!
//! All screen-space functions take the *plot area* rectangle, i.e. the chart
//! viewport with its margins already removed (`margins.apply_to(viewport)`).
//! The mapping is the same one `LineChart` uses:
//! the visible minimum X lands on the left column, the visible maximum X on
//! the right column, the visible minimum Y on the bottom row and the visible
//! maximum Y on the top row, with fractional pixels truncated.
//!
//! # Allocation and math backends
//!
//! The module uses no allocator and only basic `f32` arithmetic (no `sqrt`,
//! no trigonometry), so it behaves identically for every math backend.
//! Hit testing compares squared integer pixel distances.
//!
//! # Example
//!
//! ```
//! use embedded_charts::data::{FloatBounds, Point2D};
//! use embedded_charts::interaction::{find_nearest_point, DataViewport};
//! use embedded_graphics::prelude::*;
//! use embedded_graphics::primitives::Rectangle;
//!
//! let full = FloatBounds::new(0.0, 10.0, 0.0, 10.0).unwrap();
//! let mut viewport = DataViewport::new(full);
//! let plot = Rectangle::new(Point::new(0, 0), Size::new(101, 101));
//!
//! // Zoom 2x around the centre, then drag the content 10 px to the left.
//! viewport.zoom(2.0, Point2D::new(5.0, 5.0));
//! viewport.pan_screen(-10, 0, plot);
//!
//! let data = [Point2D::new(5.0, 5.0), Point2D::new(6.0, 6.0)];
//! let hit = find_nearest_point(&[&data[..]], &viewport, plot, Point::new(38, 50), 8);
//! assert_eq!(hit.map(|h| h.point_index), Some(0));
//! ```

use embedded_graphics::{
    prelude::{DrawTarget, PixelColor, Point, Size},
    primitives::Rectangle,
};

use crate::data::bounds::FloatBounds;
use crate::data::point::Point2D;
use crate::data::series::{MultiSeries, StaticDataSeries};
use crate::error::{ChartError, ChartResult};

/// Default minimum zoom level (the full bounds are visible).
pub const DEFAULT_MIN_ZOOM: f32 = 1.0;

/// Default maximum zoom level (1/100 of the full range is visible).
pub const DEFAULT_MAX_ZOOM: f32 = 100.0;

/// The visible data window over a fixed set of full data bounds.
///
/// The window is always kept inside the full bounds. Its size per axis is
/// limited by the zoom limits: at zoom level `z` the visible width is
/// `full_width / z`, and `z` is kept within `[min_zoom, max_zoom]`
/// (defaults [`DEFAULT_MIN_ZOOM`] and [`DEFAULT_MAX_ZOOM`]).
///
/// # Precision
///
/// The window is held in `f32`, whose representable values are a *step* apart
/// that grows with the magnitude: about `1e-6` near 10, 8 near `1e8` and 128
/// near `1.7e9` (a Unix timestamp). Along each axis the window is at least 4
/// steps (at the larger magnitude of its two edges) wide, or the full range
/// where that is narrower, so it never collapses while the full range is not
/// zero. This limit wins over the zoom limits: [`Self::zoom_level`] reports
/// the zoom really reached, and [`Self::pan`] moves by whole steps. A range
/// wider than [`f32::MAX`] cannot be zoomed.
///
/// Subtract an offset from timestamps (or other large values with a small
/// range) before plotting them, for example seconds since the first sample
/// instead of since 1970: the steps are then as fine as the values are small.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DataViewport {
    full: FloatBounds,
    visible: FloatBounds,
    min_zoom: f32,
    max_zoom: f32,
}

impl DataViewport {
    /// Create a viewport showing all of `full_bounds`.
    ///
    /// The bounds are made finite and ordered first, each axis on its own,
    /// and [`Self::full_bounds`] returns the result. A NaN limit is ignored:
    /// the other limit stands for both, or `0.0` if both are NaN. An infinite
    /// limit stops at [`f32::MIN`] or [`f32::MAX`]. A minimum above its
    /// maximum gives an axis of zero width at the centre of the two. Finite,
    /// ordered bounds are kept as they are, zero width included.
    pub fn new(full_bounds: FloatBounds) -> Self {
        let (min_x, max_x) = sanitise_axis(full_bounds.min_x, full_bounds.max_x);
        let (min_y, max_y) = sanitise_axis(full_bounds.min_y, full_bounds.max_y);
        let full_bounds = FloatBounds {
            min_x,
            max_x,
            min_y,
            max_y,
        };
        Self {
            full: full_bounds,
            visible: full_bounds,
            min_zoom: DEFAULT_MIN_ZOOM,
            max_zoom: DEFAULT_MAX_ZOOM,
        }
    }

    /// Set the zoom limits (builder style). See [`Self::set_zoom_limits`].
    pub fn with_zoom_limits(mut self, min_zoom: f32, max_zoom: f32) -> Self {
        self.set_zoom_limits(min_zoom, max_zoom);
        self
    }

    /// Set the zoom limits and re-clamp the visible window to them.
    ///
    /// `min_zoom` is raised to at least `1.0` (the window never grows past
    /// the full bounds) and `max_zoom` to at least `min_zoom`. Non-finite or
    /// NaN limits are ignored and keep the previous value.
    pub fn set_zoom_limits(&mut self, min_zoom: f32, max_zoom: f32) {
        if min_zoom.is_finite() {
            self.min_zoom = if min_zoom < 1.0 { 1.0 } else { min_zoom };
        }
        if max_zoom.is_finite() {
            self.max_zoom = max_zoom;
        }
        if self.max_zoom < self.min_zoom {
            self.max_zoom = self.min_zoom;
        }
        // Re-apply the limits to the current window, keeping its centre.
        let (v, f, limits) = (self.visible, self.full, (self.min_zoom, self.max_zoom));
        let (min_x, max_x) = limit_axis((v.min_x, v.max_x), (f.min_x, f.max_x), limits);
        let (min_y, max_y) = limit_axis((v.min_y, v.max_y), (f.min_y, f.max_y), limits);
        self.visible = FloatBounds {
            min_x,
            max_x,
            min_y,
            max_y,
        };
    }

    /// The `(min_zoom, max_zoom)` limits.
    pub fn zoom_limits(&self) -> (f32, f32) {
        (self.min_zoom, self.max_zoom)
    }

    /// The full data bounds this viewport moves within.
    pub fn full_bounds(&self) -> FloatBounds {
        self.full
    }

    /// The currently visible data window.
    pub fn visible(&self) -> FloatBounds {
        self.visible
    }

    /// The current zoom level along X (`full_width / visible_width`).
    ///
    /// The result is always finite. It is `1.0` when the full X range is
    /// degenerate (zero width) or wider than [`f32::MAX`]. Rounding of the
    /// window's edges can put it slightly above the maximum zoom.
    pub fn zoom_level(&self) -> f32 {
        let full_w = self.full.max_x - self.full.min_x;
        let vis_w = self.visible.max_x - self.visible.min_x;
        if full_w > 0.0 && vis_w > 0.0 {
            let zoom = full_w / vis_w;
            if zoom.is_finite() {
                zoom
            } else if full_w.is_finite() {
                f32::MAX
            } else {
                1.0
            }
        } else {
            1.0
        }
    }

    /// Whether `point` lies inside the visible window (edges included).
    pub fn contains(&self, point: Point2D) -> bool {
        point.x >= self.visible.min_x
            && point.x <= self.visible.max_x
            && point.y >= self.visible.min_y
            && point.y <= self.visible.max_y
    }

    /// Zoom by `factor` keeping the data point `anchor` at the same place.
    ///
    /// `factor > 1.0` zooms in (the window shrinks by `factor`), `factor <
    /// 1.0` zooms out. The resulting zoom level is clamped to the zoom
    /// limits and the window is then shifted back inside the full bounds;
    /// only that shift can move the anchor. Non-positive or non-finite
    /// factors are ignored.
    ///
    /// Where `f32` is coarse the window stops at the smallest size described
    /// under [Precision](Self#precision), and a zoom out grows it by at least
    /// two steps (within the zoom limits).
    pub fn zoom(&mut self, factor: f32, anchor: Point2D) {
        if !is_zoom_factor(factor) || !anchor.x.is_finite() || !anchor.y.is_finite() {
            return;
        }
        let (v, f, limits) = (self.visible, self.full, (self.min_zoom, self.max_zoom));
        let (min_x, max_x) = zoom_axis(
            (v.min_x, v.max_x),
            (f.min_x, f.max_x),
            limits,
            factor,
            anchor.x,
        );
        let (min_y, max_y) = zoom_axis(
            (v.min_y, v.max_y),
            (f.min_y, f.max_y),
            limits,
            factor,
            anchor.y,
        );
        self.visible = FloatBounds {
            min_x,
            max_x,
            min_y,
            max_y,
        };
    }

    /// Zoom by `factor` around the screen point `at` inside the plot area
    /// `screen`. See [`Self::zoom`].
    ///
    /// The data under the pointer, [`Self::screen_to_data`] of `at`, stays on
    /// the pixel `at`, with the limits stated there. The exception is the
    /// shift back inside the full bounds described at [`Self::zoom`]: a window
    /// edge resting on a full bound stays on it, even where that leaves the
    /// data a pixel off.
    pub fn zoom_at_screen(&mut self, factor: f32, at: Point, screen: Rectangle) {
        if !is_zoom_factor(factor) {
            return;
        }
        let anchor = self.screen_to_data(at, screen);
        let old = self.visible;
        self.zoom(factor, anchor);
        let new = self.visible;

        // The anchor sits on a pixel edge, so rounding in the new window can
        // drop it onto the neighbouring pixel: take that rounding back.
        let (span_x, span_y) = pixel_spans(screen);
        let column = at.x as i64 - screen.top_left.x as i64;
        let row = screen.top_left.y as i64 + span_y as i64 - at.y as i64;
        // Only where the zoom moved the window, and only for an anchor that
        // was on its pixel before: nothing else is the zoom's rounding.
        if (new.min_x, new.max_x) != (old.min_x, old.max_x)
            && pixel_offset(anchor.x, span_x, old.min_x, old.max_x) == column
        {
            keep_on_pixel(
                anchor.x,
                column,
                span_x,
                (&mut self.visible.min_x, &mut self.visible.max_x),
                (self.full.min_x, self.full.max_x),
            );
        }
        if (new.min_y, new.max_y) != (old.min_y, old.max_y)
            && pixel_offset(anchor.y, span_y, old.min_y, old.max_y) == row
        {
            keep_on_pixel(
                anchor.y,
                row,
                span_y,
                (&mut self.visible.min_y, &mut self.visible.max_y),
                (self.full.min_y, self.full.max_y),
            );
        }
    }

    /// Move the window by `dx`, `dy` data units, clamped to the full bounds.
    ///
    /// A delta too small for `f32` to show moves the window by one step in
    /// its direction instead (see [Precision](Self#precision)), so only a
    /// window resting on a full bound, or a zero delta, does not move. If
    /// either delta is NaN or infinite the call is ignored on both axes.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let (v, f, limits) = (self.visible, self.full, (self.min_zoom, self.max_zoom));
        let (min_x, max_x) = pan_axis((v.min_x, v.max_x), dx, (f.min_x, f.max_x), limits);
        let (min_y, max_y) = pan_axis((v.min_y, v.max_y), dy, (f.min_y, f.max_y), limits);
        self.visible = FloatBounds {
            min_x,
            max_x,
            min_y,
            max_y,
        };
    }

    /// Pan by a pointer drag of `dx_px`, `dy_px` pixels over the plot area
    /// `screen`: the content follows the pointer. Dragging right reveals
    /// smaller X values; dragging down reveals larger Y values. Where `f32`
    /// is coarse (see [Precision](Self#precision)) the window moves in whole
    /// steps and can run ahead of the pointer.
    pub fn pan_screen(&mut self, dx_px: i32, dy_px: i32, screen: Rectangle) {
        let v = self.visible;
        let (span_x, span_y) = pixel_spans(screen);
        self.pan(
            -drag_distance(dx_px, v.max_x - v.min_x, span_x),
            drag_distance(dy_px, v.max_y - v.min_y, span_y),
        );
    }

    /// Show the full bounds again (zoom level 1).
    ///
    /// If `min_zoom` is above `1.0`, the window is centred on the full bounds
    /// at `min_zoom` instead.
    pub fn reset(&mut self) {
        self.visible = self.full;
        if self.min_zoom > 1.0 {
            let z = self.min_zoom;
            self.set_zoom_limits(z, self.max_zoom);
        }
    }

    /// Map a data point to a screen pixel inside the plot area `screen`.
    ///
    /// Uses the same mapping as `LineChart`, so a
    /// line chart drawn over [`Self::visible`] in the same plot area puts the
    /// point on exactly this pixel. Points outside the visible window map
    /// outside `screen` (saturating at `i32` limits), except that a point less
    /// than one pixel above the maximum can share the last column or top row,
    /// and that a plot area one pixel wide or high has only that pixel. Use
    /// [`Self::contains`] to tell whether a point is visible.
    pub fn data_to_screen(&self, point: Point2D, screen: Rectangle) -> Point {
        let v = self.visible;
        let w = v.max_x - v.min_x;
        let h = v.max_y - v.min_y;
        let (span_x, span_y) = pixel_spans(screen);
        let column = if w > 0.0 {
            pixel_offset(point.x, span_x, v.min_x, v.max_x)
        } else {
            span_x as i64 / 2
        };
        let row = if h > 0.0 {
            pixel_offset(point.y, span_y, v.min_y, v.max_y)
        } else {
            span_y as i64 / 2
        };
        let pixel = |p: i64| p.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        let x = pixel(screen.top_left.x as i64 + column);
        let y = pixel(screen.top_left.y as i64 + span_y as i64 - row);
        Point::new(x, y)
    }

    /// Map a screen pixel inside the plot area `screen` back to data space.
    ///
    /// [`Self::data_to_screen`] maps the result back to `at`; the result is
    /// not clamped to the visible window. It is the linear interpolation of
    /// the window at the pixel, moved where necessary to the nearest `f32`
    /// that rounding does not put on the neighbouring pixel.
    ///
    /// Limits: along an axis the round trip holds whenever some `f32` is
    /// drawn on that column or row. It cannot hold for every pixel when the
    /// values near the window are spaced wider than the data one pixel
    /// covers (for example a window 64 wide at `1e8`, where `f32` values are
    /// 8 apart); the plain interpolation is returned for a pixel no value
    /// reaches, or `f32::MIN` or `f32::MAX` where it lies beyond them. Nor can
    /// it hold along an axis whose visible range has zero width, or for a plot
    /// area one pixel wide or high and a position outside it.
    pub fn screen_to_data(&self, at: Point, screen: Rectangle) -> Point2D {
        let v = self.visible;
        let (span_x, span_y) = pixel_spans(screen);
        let column = at.x as i64 - screen.top_left.x as i64;
        let row = screen.top_left.y as i64 + span_y as i64 - at.y as i64;
        Point2D::new(
            data_at_pixel(column, span_x, v.min_x, v.max_x),
            data_at_pixel(row, span_y, v.min_y, v.max_y),
        )
    }
}

/// The result of a successful [`find_nearest_point`] query.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitResult {
    /// Index of the series containing the point.
    pub series_index: usize,
    /// Index of the point within its series.
    pub point_index: usize,
    /// The data point that was hit.
    pub point: Point2D,
    /// Where the point is drawn on screen.
    pub screen_point: Point,
    /// Squared pixel distance between the query position and `screen_point`,
    /// capped at `u32::MAX`.
    ///
    /// [`find_nearest_point`] returns `u32::MAX` exactly when the two are
    /// 65536 pixels or more apart, which needs a `max_distance_px` of at
    /// least 65536. Two such values therefore do not tell which hit is nearer.
    /// The search itself compares the uncapped distances, so it still picks
    /// the nearest point.
    pub distance_sq: u32,
}

/// A set of point series that [`find_nearest_point`] can search.
///
/// Implemented for slices and arrays of `&[Point2D]`, for a single
/// [`StaticDataSeries`] of [`Point2D`] and for a [`MultiSeries`] of
/// [`Point2D`].
pub trait PointSeriesSet {
    /// Number of series.
    fn series_count(&self) -> usize;
    /// Points of the series at `index` (empty when out of range).
    fn series_points(&self, index: usize) -> &[Point2D];
}

impl PointSeriesSet for [&[Point2D]] {
    fn series_count(&self) -> usize {
        self.len()
    }
    fn series_points(&self, index: usize) -> &[Point2D] {
        self.get(index).copied().unwrap_or(&[])
    }
}

impl<const N: usize> PointSeriesSet for [&[Point2D]; N] {
    fn series_count(&self) -> usize {
        N
    }
    fn series_points(&self, index: usize) -> &[Point2D] {
        self.get(index).copied().unwrap_or(&[])
    }
}

impl<const N: usize> PointSeriesSet for StaticDataSeries<Point2D, N> {
    fn series_count(&self) -> usize {
        1
    }
    fn series_points(&self, index: usize) -> &[Point2D] {
        if index == 0 {
            self.as_slice()
        } else {
            &[]
        }
    }
}

impl<const SERIES: usize, const POINTS: usize> PointSeriesSet
    for MultiSeries<Point2D, SERIES, POINTS>
{
    fn series_count(&self) -> usize {
        MultiSeries::series_count(self)
    }
    fn series_points(&self, index: usize) -> &[Point2D] {
        self.get_series(index).map(|s| s.as_slice()).unwrap_or(&[])
    }
}

/// Find the data point drawn nearest to the screen position `at`.
///
/// Every point inside the visible window of `viewport` is mapped into the
/// plot area `screen` with [`DataViewport::data_to_screen`]; the one with the
/// smallest squared pixel distance to `at` wins, provided that distance is
/// at most `max_distance_px` pixels. Ties go to the lowest series index, then
/// to the lowest point index. Points outside the visible window (and NaN
/// points) are ignored.
pub fn find_nearest_point<S>(
    series: &S,
    viewport: &DataViewport,
    screen: Rectangle,
    at: Point,
    max_distance_px: u32,
) -> Option<HitResult>
where
    S: PointSeriesSet + ?Sized,
{
    let max_sq = (max_distance_px as u64) * (max_distance_px as u64);
    let mut best: Option<HitResult> = None;
    let mut best_sq = u64::MAX;

    for series_index in 0..series.series_count() {
        for (point_index, point) in series.series_points(series_index).iter().enumerate() {
            if !viewport.contains(*point) {
                continue;
            }
            let screen_point = viewport.data_to_screen(*point, screen);
            let dx = (screen_point.x as i64 - at.x as i64).unsigned_abs();
            let dy = (screen_point.y as i64 - at.y as i64).unsigned_abs();
            let d_sq = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
            if d_sq <= max_sq && d_sq < best_sq {
                best_sq = d_sq;
                best = Some(HitResult {
                    series_index,
                    point_index,
                    point: *point,
                    screen_point,
                    distance_sq: if d_sq > u32::MAX as u64 {
                        u32::MAX
                    } else {
                        d_sq as u32
                    },
                });
            }
        }
    }
    best
}

/// Shape of the marker drawn by [`draw_highlight`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlightShape {
    /// A `+` crosshair with arms of `size` pixels on each side.
    Crosshair,
    /// A square outline with its edges `size` pixels from the centre.
    Square,
}

/// Style of the marker drawn by [`draw_highlight`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighlightStyle<C: PixelColor> {
    /// Marker shape.
    pub shape: HighlightShape,
    /// Marker colour.
    pub color: C,
    /// Half-extent of the marker in pixels (arm length or distance from the
    /// centre to the square's edge).
    pub size: u32,
}

impl<C: PixelColor> HighlightStyle<C> {
    /// A crosshair of half-extent `size`.
    pub fn crosshair(color: C, size: u32) -> Self {
        Self {
            shape: HighlightShape::Crosshair,
            color,
            size,
        }
    }

    /// A square outline of half-extent `size`.
    pub fn square(color: C, size: u32) -> Self {
        Self {
            shape: HighlightShape::Square,
            color,
            size,
        }
    }
}

/// Draw a highlight marker centred on `hit.screen_point`.
///
/// Every pixel is drawn exactly once. A crosshair of size `s` covers
/// `4 * s + 1` pixels; a square of size `s > 0` covers the `8 * s` pixels of
/// the outline of a `(2s + 1) x (2s + 1)` box. Size `0` draws one pixel.
pub fn draw_highlight<C, D>(
    hit: &HitResult,
    style: &HighlightStyle<C>,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let c = hit.screen_point;
    let s = style.size.min(i32::MAX as u32 / 2) as i32;
    let color = style.color;
    let len = 2 * s as u32 + 1;
    let arm = s as u32;
    let mut spans = |origin: Point, size: Size| {
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let bounds = target.bounding_box();
        match crate::chart::axis_line::drawable_rect(Rectangle::new(origin, size), bounds) {
            Some(area) => target.fill_solid(&area, color),
            None => Ok(()),
        }
    };
    let result = match style.shape {
        HighlightShape::Crosshair => {
            spans(Point::new(c.x.saturating_sub(s), c.y), Size::new(len, 1))
                .and_then(|_| spans(Point::new(c.x, c.y.saturating_sub(s)), Size::new(1, arm)))
                .and_then(|_| spans(Point::new(c.x, c.y.saturating_add(1)), Size::new(1, arm)))
        }
        HighlightShape::Square => {
            if s == 0 {
                spans(c, Size::new(1, 1))
            } else {
                let side = Size::new(1, arm * 2 - 1);
                let (left, right) = (c.x.saturating_sub(s), c.x.saturating_add(s));
                let (top, bottom) = (c.y.saturating_sub(s), c.y.saturating_add(s));
                spans(Point::new(left, top), Size::new(len, 1))
                    .and_then(|_| spans(Point::new(left, bottom), Size::new(len, 1)))
                    .and_then(|_| spans(Point::new(left, top.saturating_add(1)), side))
                    .and_then(|_| spans(Point::new(right, top.saturating_add(1)), side))
            }
        }
    };
    result.map_err(|_| ChartError::RenderingError)
}

/// The bounding box of the marker [`draw_highlight`] draws for `hit`.
pub fn highlight_bounds<C: PixelColor>(hit: &HitResult, style: &HighlightStyle<C>) -> Rectangle {
    let s = style.size.min(i32::MAX as u32 / 2);
    Rectangle::new(
        Point::new(
            hit.screen_point.x.saturating_sub(s as i32),
            hit.screen_point.y.saturating_sub(s as i32),
        ),
        Size::new(2 * s + 1, 2 * s + 1),
    )
}

/// One axis of the bounds given to [`DataViewport::new`], finite and ordered.
fn sanitise_axis(min: f32, max: f32) -> (f32, f32) {
    let lo = if min.is_nan() { max } else { min };
    if lo.is_nan() {
        return (0.0, 0.0);
    }
    let hi = if max.is_nan() { lo } else { max };
    let (lo, hi) = (lo.clamp(f32::MIN, f32::MAX), hi.clamp(f32::MIN, f32::MAX));
    if lo > hi {
        // Halves, so that the sum cannot overflow.
        let centre = lo * 0.5 + hi * 0.5;
        (centre, centre)
    } else {
        (lo, hi)
    }
}

/// Whether [`DataViewport::zoom`] acts on `factor`: positive and finite.
fn is_zoom_factor(factor: f32) -> bool {
    factor > 0.0 && factor.is_finite()
}

/// `(width - 1, height - 1)` of the plot area, as used by the line chart.
fn pixel_spans(screen: Rectangle) -> (i32, i32) {
    let w = screen.size.width.min(i32::MAX as u32) as i32;
    let h = screen.size.height.min(i32::MAX as u32) as i32;
    ((w - 1).max(0), (h - 1).max(0))
}

/// `floor` for f32 without a math backend. Exact up to 2^39, where it stops;
/// NaN maps to 0.
fn floor_i64(v: f32) -> i64 {
    // From 2^31 on every `f32` is a multiple of 256, which leaves nothing to
    // round. This avoids the conversions between `f32` and `i64`, which cost
    // about 300 bytes of flash without an FPU.
    const LARGE: f32 = 2_147_483_648.0;
    if v >= LARGE || v <= -LARGE {
        return (v * (1.0 / 256.0)) as i32 as i64 * 256;
    }
    let t = v as i32;
    if (t as f32) > v {
        t as i64 - 1
    } else {
        t as i64
    }
}

/// The pixel offset from the low end of an axis that `data_to_screen` gives
/// `value`, for a window `min..max` with `min < max` over `span` pixel steps.
/// It never decreases as `value` grows.
fn pixel_offset(value: f32, span: i32, min: f32, max: f32) -> i64 {
    let part = fraction(value, min, max);
    let offset = floor_i64(part * span as f32);
    // `span as f32` can round up from 2^24 pixels on.
    if part <= 1.0 {
        offset.min(span as i64)
    } else {
        offset
    }
}

/// The data distance of a drag over `px` of the `span` pixel steps that show
/// `size`. One over more data than `f32` holds ends at the full bounds.
fn drag_distance(px: i32, size: f32, span: i32) -> f32 {
    // Without this, a range wider than `f32::MAX` would give 0 * infinity.
    if px == 0 || span <= 0 {
        return 0.0;
    }
    let (px, span) = (px as f32, span as f32);
    let per_px = size / span;
    let distance = if per_px >= f32::MIN_POSITIVE {
        px * per_px
    } else {
        // Dividing first would lose digits below the normal range.
        px * size / span
    };
    distance.clamp(f32::MIN, f32::MAX)
}

/// The position of `value` in `min..max`: 0 at `min`, 1 at `max`. A range
/// wider than `f32::MAX` keeps the plain formula, as `LineChart` does.
fn fraction(value: f32, min: f32, max: f32) -> f32 {
    let (distance, size) = (value - min, max - min);
    if distance.is_finite() || !size.is_finite() {
        distance / size
    } else {
        // Half of a difference of two finite values always fits.
        (value * 0.5 - min * 0.5) / (max * 0.5 - min * 0.5)
    }
}

/// The middle between `a` and `b`.
fn centre(a: f32, b: f32) -> f32 {
    let sum = a + b;
    if sum.is_finite() {
        sum * 0.5
    } else {
        a * 0.5 + b * 0.5
    }
}

/// The data value on the pixel `offset` steps from the low end of an axis.
fn data_at_pixel(offset: i64, span: i32, min: f32, max: f32) -> f32 {
    if span <= 0 {
        let middle = min + 0.5 * (max - min);
        return if middle.is_finite() {
            middle
        } else {
            centre(min, max)
        };
    }
    let part = offset as f32 / span as f32;
    let mut value = min + part * (max - min);
    if !value.is_finite() {
        // An intermediate overflowed; the halves only do if the value does,
        // and then the largest `f32` is the nearest there is.
        let half = part * (max * 0.5 - min * 0.5);
        value = (min + half + half).clamp(f32::MIN, f32::MAX);
    }
    // `partial_cmp`: a NaN or empty window has nothing to correct.
    if (max - min).partial_cmp(&0.0) != Some(core::cmp::Ordering::Greater) {
        return value;
    }
    let got = pixel_offset(value, span, min, max);
    // In a range wider than `f32::MAX` every value is on offset 0, so the
    // search below could only fail.
    if got == offset || max - min == f32::INFINITY {
        return value;
    }
    let up = got < offset;
    first_float(value, up, |v| {
        let o = pixel_offset(v, span, min, max);
        if up {
            o >= offset
        } else {
            o <= offset
        }
    })
    .filter(|&v| pixel_offset(v, span, min, max) == offset)
    .unwrap_or(value)
}

/// Move one edge of the `window` by no more than rounding noise so that
/// `value` is on the pixel `offset` again. Edges on a `full` bound stay.
fn keep_on_pixel(
    value: f32,
    offset: i64,
    span: i32,
    window: (&mut f32, &mut f32),
    full: (f32, f32),
) {
    let (min, max) = window;
    let (lo, hi) = (*min, *max);
    if span <= 0 || (hi - lo).partial_cmp(&0.0) != Some(core::cmp::Ordering::Greater) {
        return;
    }
    let got = pixel_offset(value, span, lo, hi);
    // Further off than one pixel is a shift at the bounds, not rounding.
    if got - offset != 1 && offset - got != 1 {
        return;
    }
    // 1/256 pixel, or a few representable values where `f32` is coarser.
    let spacing = step_at(lo, hi);
    let pixel = (hi - lo) / span as f32;
    let limit = if 4.0 * spacing > pixel / 256.0 {
        4.0 * spacing
    } else {
        pixel / 256.0
    };
    // A lower edge (either one) raises the value's pixel.
    let up = got > offset;
    let reached = |o: i64| if up { o <= offset } else { o >= offset };

    if hi < full.1 {
        let moved = first_float(hi, up, |m| reached(pixel_offset(value, span, lo, m)));
        if let Some(m) = moved {
            if m - hi <= limit
                && hi - m <= limit
                && m <= full.1
                && m > lo
                && wide_enough(lo, m)
                && pixel_offset(value, span, lo, m) == offset
            {
                *max = m;
                return;
            }
        }
    }
    if lo > full.0 {
        let moved = first_float(lo, up, |m| reached(pixel_offset(value, span, m, hi)));
        if let Some(m) = moved {
            if m - lo <= limit
                && lo - m <= limit
                && m >= full.0
                && m < hi
                && wide_enough(m, hi)
                && pixel_offset(value, span, m, hi) == offset
            {
                *min = m;
            }
        }
    }
}

/// The position of `x` in the ordered sequence of `f32` values.
fn ordinal(x: f32) -> i64 {
    let bits = x.to_bits();
    let magnitude = (bits & 0x7fff_ffff) as i64;
    if bits >> 31 == 0 {
        magnitude
    } else {
        -magnitude
    }
}

/// The inverse of [`ordinal`].
fn from_ordinal(n: i64) -> f32 {
    if n >= 0 {
        f32::from_bits(n as u32)
    } else {
        f32::from_bits((-n) as u32 | 0x8000_0000)
    }
}

/// The first finite value above (`up`) or below `start` that passes, for a
/// test that fails at `start` and, once passed, stays passed. Doubling steps
/// and a bisection over the `f32` values: at most about 64 calls.
fn first_float(start: f32, up: bool, passes: impl Fn(f32) -> bool) -> Option<f32> {
    if !start.is_finite() {
        return None;
    }
    let sign: i64 = if up { 1 } else { -1 };
    // Search upwards in `sign * ordinal`.
    let end = ordinal(f32::MAX);
    let mut failed = sign * ordinal(start);
    let mut step = 1;
    let mut passed = loop {
        if failed >= end {
            return None;
        }
        let next = (failed + step).min(end);
        if passes(from_ordinal(sign * next)) {
            break next;
        }
        failed = next;
        step *= 2;
    };
    while passed - failed > 1 {
        let mid = failed + (passed - failed) / 2;
        if passes(from_ordinal(sign * mid)) {
            passed = mid;
        } else {
            failed = mid;
        }
    }
    Some(from_ordinal(sign * passed))
}

/// The fewest `f32` steps a visible window is wide.
const MIN_WINDOW_STEPS: f32 = 4.0;

/// The distance between neighbouring `f32` values at the larger magnitude of
/// `lo` and `hi`; zero if either is not finite.
fn step_at(lo: f32, hi: f32) -> f32 {
    if !lo.is_finite() || !hi.is_finite() {
        return 0.0;
    }
    let (a, b) = (
        f32::from_bits(lo.to_bits() & 0x7fff_ffff),
        f32::from_bits(hi.to_bits() & 0x7fff_ffff),
    );
    let magnitude = if a > b { a } else { b };
    if magnitude < f32::MAX {
        from_ordinal(ordinal(magnitude) + 1) - magnitude
    } else {
        magnitude - from_ordinal(ordinal(magnitude) - 1)
    }
}

/// Whether the window `lo..hi` is at least [`MIN_WINDOW_STEPS`] wide.
fn wide_enough(lo: f32, hi: f32) -> bool {
    let least = MIN_WINDOW_STEPS * step_at(lo, hi);
    least == 0.0 || hi - lo >= least
}

/// The window brought within the zoom `limits`, around its centre.
fn limit_axis(window: (f32, f32), full: (f32, f32), limits: (f32, f32)) -> (f32, f32) {
    let middle = centre(window.0, window.1);
    let size = clamp_size(window.1 - window.0, full.1 - full.0, limits.0, limits.1);
    open_axis(&|size| middle - 0.5 * size, size, full)
}

/// The window zoomed by `factor` around `anchor`, within the zoom `limits`.
fn zoom_axis(
    window: (f32, f32),
    full: (f32, f32),
    limits: (f32, f32),
    factor: f32,
    anchor: f32,
) -> (f32, f32) {
    let (lo, hi) = window;
    let old = hi - lo;
    // A small zoom out of a window only a few steps wide would round back to
    // the same window.
    let scaled = old / factor;
    let step = step_at(lo, hi);
    let least = 2.0 * step;
    let target = if factor < 1.0 && scaled - old < least {
        old + least
    } else {
        scaled
    };
    let size = clamp_size(target, full.1 - full.0, limits.0, limits.1);

    // The data on an edge pixel can be rounded to just outside the window.
    let near = anchor >= lo - least && anchor <= hi + least;
    if near || old.is_nan() || old <= 0.0 {
        // Fraction of the window lying left of / below the anchor.
        let at = if old > 0.0 {
            fraction(anchor, lo, hi)
        } else {
            0.5
        };
        return open_axis(&|size| anchor - at * size, size, full);
    }
    // The distance to an anchor outside the window, counted in windows, can
    // overflow or lose the window's own digits. Move the nearest edge by its
    // share of that distance instead.
    let (edge, at) = if anchor < lo { (lo, 0.0) } else { (hi, 1.0) };
    let settled = settled_size(window, full, limits);
    let start = |size: f32| {
        // A window as small as `f32` allows can only grow: towards the anchor.
        if factor > 1.0 && size > old {
            return if anchor < lo { hi - size } else { lo };
        }
        // A size that differs by rounding only must not count as a zoom: over
        // a long distance that would move the window.
        let shrunk = settled - size;
        let part = if (factor > 1.0 && shrunk > step) || (factor < 1.0 && shrunk < -step) {
            shrunk / old
        } else {
            0.0
        };
        // Start from the end of the way that is nearer: it loses fewer digits.
        let (from, part) = if part > 0.5 {
            (anchor, -(size / old))
        } else {
            (edge, part)
        };
        let distance = anchor - edge;
        let moved = if distance.is_finite() {
            from + distance * part
        } else {
            let half = (anchor * 0.5 - edge * 0.5) * part;
            from + half + half
        };
        moved - at * size
    };
    open_axis(&start, size, full)
}

/// [`clamp_axis`] for a window of `size` that begins at `start(size)`, grown
/// where `f32` is too coarse for that size.
fn open_axis(start: &dyn Fn(f32) -> f32, size: f32, full: (f32, f32)) -> (f32, f32) {
    let mut window = clamp_axis(start(size), size, full.0, full.1);
    if full.1.partial_cmp(&full.0) != Some(core::cmp::Ordering::Greater) {
        return window;
    }
    let mut size = size;
    // The size at least doubles each time, up to the full range.
    while !wide_enough(window.0, window.1) && window != full {
        let least = MIN_WINDOW_STEPS * step_at(window.0, window.1);
        size = if least > size { least } else { size * 2.0 };
        window = clamp_axis(start(size), size, full.0, full.1);
    }
    window
}

/// The size of `window`, or the size at one of the zoom `limits` where it
/// differs from that by rounding only.
fn settled_size(window: (f32, f32), full: (f32, f32), limits: (f32, f32)) -> f32 {
    let size = window.1 - window.0;
    let extent = full.1 - full.0;
    let step = step_at(window.0, window.1);
    // Placing the window rounds its size by up to a step, and
    // `keep_on_pixel` can add 4. In a window of few steps so many would be a
    // visible part of it, so only the first counts there.
    let (few, cap) = (5.0 * step, size * 0.001);
    let rounding = if few < cap {
        few
    } else if cap > step {
        cap
    } else {
        step
    };
    for zoom in [limits.1, limits.0] {
        let limit = extent / zoom;
        if limit < extent && size - limit <= rounding && limit - size <= rounding {
            return limit;
        }
    }
    size
}

/// The window moved by `delta`, by at least one step if it can move at all.
fn pan_axis(window: (f32, f32), delta: f32, full: (f32, f32), limits: (f32, f32)) -> (f32, f32) {
    let size = window.1 - window.0;
    let moved = |d: f32, size: f32| open_axis(&|_| window.0 + d, size, full);
    let mut delta = delta;
    let mut result = moved(delta, size);
    if result == window {
        let step = step_at(window.0, window.1);
        if delta > 0.0 && delta < step {
            delta = step;
        } else if delta < 0.0 && delta > -step {
            delta = -step;
        } else {
            return result;
        }
        result = moved(delta, size);
    }
    // The rounding of the size here can be many steps where the window goes:
    // leave it behind.
    let settled = settled_size(window, full, limits);
    if settled != size && result != window {
        result = moved(delta, settled);
    }
    result
}

/// Clamp a window size to the zoom limits for an axis of `full` extent.
fn clamp_size(size: f32, full: f32, min_zoom: f32, max_zoom: f32) -> f32 {
    if full.is_nan() || full <= 0.0 {
        return 0.0;
    }
    let largest = full / min_zoom;
    let smallest = full / max_zoom;
    if size.is_nan() || size < smallest {
        smallest
    } else if size > largest {
        largest
    } else {
        size
    }
}

/// Shift a window `[min, min + size]` so it lies inside `[full_min, full_max]`.
fn clamp_axis(min: f32, size: f32, full_min: f32, full_max: f32) -> (f32, f32) {
    let full = full_max - full_min;
    if size.is_nan() || size >= full {
        return (full_min, full_max);
    }
    if min.is_nan() || min <= full_min {
        (full_min, full_min + size)
    } else if min + size >= full_max {
        (full_max - size, full_max)
    } else {
        (min, min + size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::mock_display::MockDisplay;
    use embedded_graphics::pixelcolor::BinaryColor;

    fn bounds(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> FloatBounds {
        FloatBounds::new(min_x, max_x, min_y, max_y).unwrap()
    }

    fn approx(a: f32, b: f32) -> bool {
        let d = a - b;
        d < 1e-4 && d > -1e-4
    }

    fn assert_bounds(actual: FloatBounds, expected: FloatBounds) {
        assert!(
            approx(actual.min_x, expected.min_x)
                && approx(actual.max_x, expected.max_x)
                && approx(actual.min_y, expected.min_y)
                && approx(actual.max_y, expected.max_y),
            "{actual:?} != {expected:?}"
        );
    }

    /// 101x101 plot area at (10, 20): one pixel per 0.1 data unit over 0..10.
    fn plot() -> Rectangle {
        Rectangle::new(Point::new(10, 20), Size::new(101, 101))
    }

    #[test]
    fn new_shows_full_bounds() {
        let vp = DataViewport::new(bounds(0.0, 10.0, -5.0, 5.0));
        assert_eq!(vp.visible(), bounds(0.0, 10.0, -5.0, 5.0));
        assert_eq!(vp.zoom_limits(), (DEFAULT_MIN_ZOOM, DEFAULT_MAX_ZOOM));
        assert!(approx(vp.zoom_level(), 1.0));
    }

    #[test]
    fn zoom_keeps_anchor_fixed() {
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        vp.zoom(2.0, Point2D::new(4.0, 6.0));
        // Anchor at 40%/60% of the window both before and after.
        assert_bounds(vp.visible(), bounds(2.0, 7.0, 3.0, 8.0));
        assert!(approx(vp.zoom_level(), 2.0));

        vp.zoom(2.0, Point2D::new(3.0, 4.0));
        // (3-2)/5 = 0.2, (4-3)/5 = 0.2 of the window: keeps those fractions.
        assert_bounds(vp.visible(), bounds(2.5, 5.0, 3.5, 6.0));
    }

    #[test]
    fn zoom_at_screen_keeps_pixel_fixed() {
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        let at = Point::new(10 + 30, 20 + 40);
        let before = vp.screen_to_data(at, plot());
        vp.zoom_at_screen(4.0, at, plot());
        let after = vp.screen_to_data(at, plot());
        assert!(approx(before.x, after.x) && approx(before.y, after.y));
        assert!(approx(vp.zoom_level(), 4.0));
    }

    #[test]
    fn zoom_out_clamps_to_full_bounds() {
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        vp.zoom(0.5, Point2D::new(1.0, 1.0));
        assert_eq!(vp.visible(), bounds(0.0, 10.0, 0.0, 10.0));

        vp.zoom(4.0, Point2D::new(5.0, 5.0));
        vp.zoom(0.1, Point2D::new(9.0, 9.0));
        assert_eq!(vp.visible(), bounds(0.0, 10.0, 0.0, 10.0));
    }

    #[test]
    fn zoom_out_near_edge_shifts_inside_full_bounds() {
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        vp.zoom(4.0, Point2D::new(1.0, 1.0));
        assert_bounds(vp.visible(), bounds(0.75, 3.25, 0.75, 3.25));
        // Anchored on the top-right corner, zooming out would start below 0.
        vp.zoom(0.5, Point2D::new(3.25, 3.25));
        assert_bounds(vp.visible(), bounds(0.0, 5.0, 0.0, 5.0));
    }

    #[test]
    fn zoom_in_clamps_to_max_zoom() {
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0)).with_zoom_limits(1.0, 4.0);
        vp.zoom(100.0, Point2D::new(5.0, 5.0));
        assert_bounds(vp.visible(), bounds(3.75, 6.25, 3.75, 6.25));
        assert!(approx(vp.zoom_level(), 4.0));

        // Default limit is 100x.
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        vp.zoom(1.0e6, Point2D::new(5.0, 5.0));
        assert!(approx(vp.zoom_level(), DEFAULT_MAX_ZOOM));
    }

    #[test]
    fn zoom_limits_are_sanitised() {
        let vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0)).with_zoom_limits(0.25, 0.5);
        assert_eq!(vp.zoom_limits(), (1.0, 1.0));
        let vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0)).with_zoom_limits(f32::NAN, 8.0);
        assert_eq!(vp.zoom_limits(), (1.0, 8.0));

        // A minimum zoom above 1 shrinks the window around its centre.
        let vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0)).with_zoom_limits(2.0, 8.0);
        assert_bounds(vp.visible(), bounds(2.5, 7.5, 2.5, 7.5));
    }

    #[test]
    fn invalid_zoom_factors_are_ignored() {
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        vp.zoom(2.0, Point2D::new(5.0, 5.0));
        let before = vp.visible();
        vp.zoom(0.0, Point2D::new(5.0, 5.0));
        vp.zoom(-2.0, Point2D::new(5.0, 5.0));
        vp.zoom(f32::NAN, Point2D::new(5.0, 5.0));
        vp.zoom(f32::INFINITY, Point2D::new(5.0, 5.0));
        vp.zoom(2.0, Point2D::new(f32::NAN, 5.0));
        assert_eq!(vp.visible(), before);
    }

    #[test]
    fn pan_moves_and_clamps() {
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        // At full zoom panning does nothing.
        vp.pan(3.0, -3.0);
        assert_eq!(vp.visible(), bounds(0.0, 10.0, 0.0, 10.0));

        vp.zoom(2.0, Point2D::new(5.0, 5.0));
        vp.pan(1.0, -2.0);
        assert_bounds(vp.visible(), bounds(3.5, 8.5, 0.5, 5.5));

        vp.pan(100.0, -100.0);
        assert_bounds(vp.visible(), bounds(5.0, 10.0, 0.0, 5.0));
        vp.pan(-100.0, 100.0);
        assert_bounds(vp.visible(), bounds(0.0, 5.0, 5.0, 10.0));
    }

    #[test]
    fn pan_screen_follows_the_pointer() {
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        vp.zoom(2.0, Point2D::new(5.0, 5.0));
        // 5 data units over 100 pixel steps: 0.05 per pixel.
        let grabbed = Point2D::new(5.0, 5.0);
        let before = vp.data_to_screen(grabbed, plot());
        vp.pan_screen(20, -10, plot());
        assert_bounds(vp.visible(), bounds(1.5, 6.5, 2.0, 7.0));
        let after = vp.data_to_screen(grabbed, plot());
        assert_eq!(after - before, Point::new(20, -10));

        vp.pan_screen(-10_000, 10_000, plot());
        assert_bounds(vp.visible(), bounds(5.0, 10.0, 5.0, 10.0));
    }

    #[test]
    fn reset_restores_full_bounds() {
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        vp.zoom(3.0, Point2D::new(2.0, 2.0));
        vp.pan(1.0, 1.0);
        vp.reset();
        assert_eq!(vp.visible(), bounds(0.0, 10.0, 0.0, 10.0));
    }

    #[test]
    fn corner_round_trips() {
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        vp.zoom(2.0, Point2D::new(4.0, 6.0));
        let v = vp.visible();
        let screen = plot();
        let corners = [
            (Point2D::new(v.min_x, v.max_y), Point::new(10, 20)),
            (Point2D::new(v.max_x, v.max_y), Point::new(110, 20)),
            (Point2D::new(v.min_x, v.min_y), Point::new(10, 120)),
            (Point2D::new(v.max_x, v.min_y), Point::new(110, 120)),
        ];
        for (data, pixel) in corners {
            assert_eq!(vp.data_to_screen(data, screen), pixel);
            let back = vp.screen_to_data(pixel, screen);
            assert!(approx(back.x, data.x) && approx(back.y, data.y), "{back:?}");
            assert_eq!(vp.data_to_screen(back, screen), pixel);
        }
    }

    #[test]
    fn screen_round_trip_every_pixel() {
        let vp = DataViewport::new(bounds(-1.0, 1.0, -1.0, 1.0));
        let screen = Rectangle::new(Point::new(0, 0), Size::new(17, 9));
        for x in 0..17 {
            for y in 0..9 {
                let p = Point::new(x, y);
                let d = vp.screen_to_data(p, screen);
                // Nudge by a tiny amount to absorb truncation.
                let d = Point2D::new(d.x + 1e-4, d.y + 1e-4);
                assert_eq!(vp.data_to_screen(d, screen), p);
            }
        }
    }

    #[test]
    fn data_to_screen_matches_line_chart_mapping() {
        // Same values as LineChart's test_transform_point_no_axes: 200x100
        // viewport with 10 px margins on every side.
        let vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 20.0));
        let draw_area = Rectangle::new(Point::new(10, 10), Size::new(180, 80));
        assert_eq!(
            vp.data_to_screen(Point2D::new(0.0, 0.0), draw_area),
            Point::new(10, 89)
        );
        assert_eq!(
            vp.data_to_screen(Point2D::new(10.0, 20.0), draw_area),
            Point::new(189, 10)
        );
    }

    #[test]
    fn degenerate_bounds_map_to_centre() {
        let mut vp = DataViewport::new(bounds(3.0, 3.0, 1.0, 1.0));
        vp.zoom(2.0, Point2D::new(3.0, 1.0));
        vp.pan(1.0, 1.0);
        assert_eq!(vp.visible(), bounds(3.0, 3.0, 1.0, 1.0));
        let screen = Rectangle::new(Point::new(0, 0), Size::new(11, 11));
        assert_eq!(
            vp.data_to_screen(Point2D::new(3.0, 1.0), screen),
            Point::new(5, 5)
        );
    }

    fn sample_series() -> ([Point2D; 4], [Point2D; 3]) {
        (
            [
                Point2D::new(1.0, 1.0),
                Point2D::new(2.0, 5.0),
                Point2D::new(5.0, 5.0),
                Point2D::new(9.0, 9.0),
            ],
            [
                Point2D::new(5.0, 5.0),
                Point2D::new(5.3, 5.0),
                Point2D::new(8.0, 2.0),
            ],
        )
    }

    #[test]
    fn hit_test_finds_nearest() {
        let (a, _) = sample_series();
        let vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        // (2, 5) is drawn at (30, 70).
        let hit = find_nearest_point(&[&a[..]], &vp, plot(), Point::new(32, 71), 10).unwrap();
        assert_eq!(hit.series_index, 0);
        assert_eq!(hit.point_index, 1);
        assert_eq!(hit.point, Point2D::new(2.0, 5.0));
        assert_eq!(hit.screen_point, Point::new(30, 70));
        assert_eq!(hit.distance_sq, 5);
    }

    #[test]
    fn hit_test_respects_max_distance() {
        let (a, _) = sample_series();
        let vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        // 3-4-5 triangle from (30, 70).
        let at = Point::new(33, 74);
        assert!(find_nearest_point(&[&a[..]], &vp, plot(), at, 4).is_none());
        let hit = find_nearest_point(&[&a[..]], &vp, plot(), at, 5).unwrap();
        assert_eq!(hit.distance_sq, 25);
        // Distance zero with radius zero still hits.
        let hit = find_nearest_point(&[&a[..]], &vp, plot(), Point::new(30, 70), 0).unwrap();
        assert_eq!((hit.point_index, hit.distance_sq), (1, 0));
    }

    #[test]
    fn hit_test_ties_prefer_lowest_series_then_index() {
        let (a, b) = sample_series();
        let vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        // (5, 5) exists in both series at (60, 70).
        let hit =
            find_nearest_point(&[&b[..], &a[..]], &vp, plot(), Point::new(60, 70), 3).unwrap();
        assert_eq!((hit.series_index, hit.point_index), (0, 0));
        let hit =
            find_nearest_point(&[&a[..], &b[..]], &vp, plot(), Point::new(60, 70), 3).unwrap();
        assert_eq!((hit.series_index, hit.point_index), (0, 2));

        // Equidistant points within one series: lowest index wins.
        let same = [Point2D::new(4.0, 5.0), Point2D::new(6.0, 5.0)];
        let hit = find_nearest_point(&[&same[..]], &vp, plot(), Point::new(60, 70), 50).unwrap();
        assert_eq!((hit.point_index, hit.distance_sq), (0, 100));
    }

    #[test]
    fn hit_test_multi_series() {
        let (a, b) = sample_series();
        let vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        // (5.3, 5) of series 1 is drawn at (63, 70).
        let hit =
            find_nearest_point(&[&a[..], &b[..]], &vp, plot(), Point::new(64, 70), 5).unwrap();
        assert_eq!((hit.series_index, hit.point_index), (1, 1));
        assert_eq!(hit.screen_point, Point::new(63, 70));

        let mut multi: MultiSeries<Point2D, 2, 8> = MultiSeries::new();
        let mut s0 = StaticDataSeries::new();
        s0.extend(a.iter().copied()).unwrap();
        let mut s1 = StaticDataSeries::new();
        s1.extend(b.iter().copied()).unwrap();
        multi.add_series(s0).unwrap();
        multi.add_series(s1).unwrap();
        let hit = find_nearest_point(&multi, &vp, plot(), Point::new(64, 70), 5).unwrap();
        assert_eq!((hit.series_index, hit.point_index), (1, 1));
        let hit = find_nearest_point(&multi, &vp, plot(), Point::new(90, 102), 5).unwrap();
        assert_eq!((hit.series_index, hit.point_index), (1, 2));

        // A single StaticDataSeries works too.
        let single = multi.get_series(0).unwrap();
        let hit = find_nearest_point(single, &vp, plot(), Point::new(100, 31), 5).unwrap();
        assert_eq!((hit.series_index, hit.point_index), (0, 3));
    }

    #[test]
    fn hit_test_ignores_points_outside_visible_window() {
        let (a, _) = sample_series();
        let mut vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        vp.zoom(2.0, Point2D::new(10.0, 10.0)); // visible 5..10 x 5..10
        assert_bounds(vp.visible(), bounds(5.0, 10.0, 5.0, 10.0));
        // (2, 5) maps left of the plot area; querying there finds nothing.
        let p = vp.data_to_screen(Point2D::new(2.0, 5.0), plot());
        assert!(p.x < plot().top_left.x);
        assert!(find_nearest_point(&[&a[..]], &vp, plot(), p, 3).is_none());
        // (5, 5) sits on the window's bottom-left corner and is included.
        let hit = find_nearest_point(&[&a[..]], &vp, plot(), Point::new(10, 120), 3).unwrap();
        assert_eq!(hit.point_index, 2);

        let nan = [Point2D::new(f32::NAN, 7.0)];
        assert!(find_nearest_point(&[&nan[..]], &vp, plot(), Point::new(60, 70), 1000).is_none());
    }

    #[test]
    fn hit_test_empty_input() {
        let vp = DataViewport::new(bounds(0.0, 10.0, 0.0, 10.0));
        let none: [&[Point2D]; 0] = [];
        assert!(find_nearest_point(&none, &vp, plot(), Point::new(0, 0), 100).is_none());
        let empty: [&[Point2D]; 1] = [&[]];
        assert!(find_nearest_point(&empty, &vp, plot(), Point::new(0, 0), 100).is_none());
    }

    fn hit_at(x: i32, y: i32) -> HitResult {
        HitResult {
            series_index: 0,
            point_index: 0,
            point: Point2D::new(0.0, 0.0),
            screen_point: Point::new(x, y),
            distance_sq: 0,
        }
    }

    #[test]
    fn draw_highlight_crosshair_pixels() {
        let mut display = MockDisplay::<BinaryColor>::new();
        let style = HighlightStyle::crosshair(BinaryColor::On, 2);
        draw_highlight(&hit_at(3, 3), &style, &mut display).unwrap();
        display.assert_pattern(&[
            "       ", //
            "   #   ", //
            "   #   ", //
            " ##### ", //
            "   #   ", //
            "   #   ",
        ]);
        assert_eq!(
            display.affected_area(),
            highlight_bounds(&hit_at(3, 3), &style)
        );
    }

    #[test]
    fn draw_highlight_square_pixels() {
        let mut display = MockDisplay::<BinaryColor>::new();
        let style = HighlightStyle::square(BinaryColor::On, 2);
        draw_highlight(&hit_at(4, 3), &style, &mut display).unwrap();
        display.assert_pattern(&[
            "        ", //
            "  ##### ", //
            "  #   # ", //
            "  #   # ", //
            "  #   # ", //
            "  ##### ",
        ]);
        assert_eq!(
            highlight_bounds(&hit_at(4, 3), &style),
            Rectangle::new(Point::new(2, 1), Size::new(5, 5))
        );
    }

    #[test]
    fn draw_highlight_size_zero_is_one_pixel() {
        for style in [
            HighlightStyle::crosshair(BinaryColor::On, 0),
            HighlightStyle::square(BinaryColor::On, 0),
        ] {
            let mut display = MockDisplay::<BinaryColor>::new();
            draw_highlight(&hit_at(1, 1), &style, &mut display).unwrap();
            display.assert_pattern(&["   ", " # "]);
        }
    }

    #[test]
    fn draw_highlight_at_hit_test_result() {
        // End to end: hit test on a 9x9 plot area, then draw the marker.
        let vp = DataViewport::new(bounds(0.0, 4.0, 0.0, 4.0));
        let screen = Rectangle::new(Point::new(2, 2), Size::new(9, 9));
        let data = [Point2D::new(1.0, 3.0), Point2D::new(3.0, 1.0)];
        let hit = find_nearest_point(&[&data[..]], &vp, screen, Point::new(9, 9), 3).unwrap();
        assert_eq!(hit.point_index, 1);
        assert_eq!(hit.screen_point, Point::new(8, 8));

        let mut display = MockDisplay::<BinaryColor>::new();
        draw_highlight(
            &hit,
            &HighlightStyle::square(BinaryColor::On, 1),
            &mut display,
        )
        .unwrap();
        display.assert_pattern(&[
            "          ", //
            "          ", //
            "          ", //
            "          ", //
            "          ", //
            "          ", //
            "          ", //
            "       ###", //
            "       # #", //
            "       ###",
        ]);
    }
}
