//! Coverage-based anti-aliased rendering of polylines, discs, rings and
//! annular sectors.
//!
//! Embedded-graphics draw targets are write-only, so classic read-blend
//! anti-aliasing is not possible in general. This module instead blends
//! the mark color against a background color the caller names — exact
//! wherever the line crosses that background (the overwhelmingly common
//! case for chart lines), and a close approximation where it crosses
//! grid lines or other series.
//!
//! Coverage is computed per pixel from the exact distance to the line
//! segment, which anti-aliases any line width and gives round joints and
//! caps for free. A pixel shared by two consecutive segments is written
//! exactly once, by the segment that covers it most.
//!
//! # Extreme input
//!
//! No coordinate, radius, width or angle makes these functions panic, and
//! the clip box saturates instead of overflowing. A target reaching past the
//! end of the `i32` range is drawn up to column and row `i32::MAX - 1`.
//!
//! Non-finite geometry draws nothing: a segment with a NaN or infinite end
//! point (the rest of the polyline is still drawn), an infinite width, a
//! NaN or infinite center or outer radius, and a NaN or infinite sweep
//! angle. A NaN width counts as the minimum width of 1, and a NaN inner
//! radius as no hole.
//!
//! Huge finite values are limited by the `f32` arithmetic done per pixel:
//!
//! - A segment longer than about 1.8e19 has an infinite squared length. It
//!   is drawn as nothing, or only as a dot at one of its ends.
//! - A segment with one end on or near the display is otherwise accurate,
//!   whichever end comes first. If both ends are far off the display, the
//!   position of a pixel along it is lost in rounding: from about 1e7 pixels
//!   a crossing line is off by pixels, and from about 3e7 it is drawn partly,
//!   as a few pixels or not at all. Clip such a line to the neighbourhood of
//!   the display before drawing it.
//! - The edge of a disc, ring or sector can sit up to about 0.2 % of its
//!   radius inside the true circle (the error of the `sqrt` used), which is
//!   pixels from a radius of a few hundred on. When the center and radius
//!   are both huge the edge may miss the display altogether. A center more
//!   than about 1.8e19 away draws nothing.
//! - Sweep angles are subtracted as `f32`, so a sector with angles of
//!   millions of radians is inaccurate or empty.
//!
//! The distances use the `floating-point` backend's `sqrt`, which
//! `anti-aliasing` enables and which outranks the other math backends, so
//! fixed-point saturation does not apply here.

use crate::math::{Math, NumericConversion};
use embedded_graphics::pixelcolor::Rgb888;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::Pixel;

/// Blending configuration for anti-aliased rendering.
///
/// Carries the background color to blend against, plus the color-space
/// conversions captured where the concrete color type is known — so the
/// rendering code stays generic over [`PixelColor`] without extra bounds
/// on the chart implementations.
#[derive(Debug, Clone, Copy)]
pub struct AntiAlias<C: PixelColor> {
    /// The color the line is drawn over.
    pub background: C,
    to_rgb: fn(C) -> Rgb888,
    from_rgb: fn(Rgb888) -> C,
}

impl<C: PixelColor> AntiAlias<C> {
    /// Anti-alias against the given background color.
    pub fn over(background: C) -> Self
    where
        C: Into<Rgb888>,
        Rgb888: Into<C>,
    {
        Self {
            background,
            to_rgb: |c| c.into(),
            from_rgb: |c| c.into(),
        }
    }

    /// The same blending configuration with a different background color.
    ///
    /// Useful where a mark is drawn over something other than the chart
    /// background, such as a pie slice edge that borders a neighbouring
    /// slice: blend against that slice's color instead.
    pub fn with_background(self, background: C) -> Self {
        Self { background, ..self }
    }

    /// The RGB form of `color`, as a background for
    /// [`draw_aa_polyline_over`] and [`draw_aa_polyline_max`].
    #[cfg(feature = "line")]
    pub(crate) fn rgb(&self, color: C) -> Rgb888 {
        (self.to_rgb)(color)
    }

    /// `fg` blended over `bg` with coverage `t` in `[0, 1]`, as the
    /// renderers in this module blend edge pixels.
    #[cfg(feature = "pie")]
    pub(crate) fn mix(&self, bg: C, fg: C, t: f32) -> C {
        (self.from_rgb)(blend((self.to_rgb)(bg), (self.to_rgb)(fg), t))
    }
}

fn sqrt(x: f32) -> f32 {
    // The fixed/micromath backends approximate sqrt to a few percent,
    // which is visible as thickness ripple along an anti-aliased line;
    // one Newton-Raphson step brings the error below 1e-4.
    let estimate = f32::from_number(Math::sqrt(x.to_number()));
    if estimate <= f32::EPSILON {
        return 0.0;
    }
    0.5 * (estimate + x / estimate)
}

/// Distance from point `p` to the segment `a`-`b`.
fn distance_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq <= f32::EPSILON {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len_sq).clamp(0.0, 1.0)
    };
    let (ex, ey) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    sqrt(ex * ex + ey * ey)
}

/// The first and last pixels of `bounds` as `(x0, y0, x1, y1)`. The last
/// ones stop at `i32::MAX - 1`, so that a loop can step past them.
fn clip_box(bounds: Rectangle) -> (i32, i32, i32, i32) {
    if bounds.is_zero_sized() {
        return (0, 0, -1, -1);
    }
    let last = |first: i32, len: u32| {
        (i64::from(first) + i64::from(len) - 1).min(i64::from(i32::MAX) - 1) as i32
    };
    let Point { x, y } = bounds.top_left;
    (
        x,
        y,
        last(x, bounds.size.width),
        last(y, bounds.size.height),
    )
}

/// The pixels from `low - pad` to `high + pad` that lie in `first..=last`,
/// as inclusive ends. The float casts and the `+ 1` saturate.
fn clip_range(low: f32, high: f32, pad: f32, first: i32, last: i32) -> (i32, i32) {
    (
        ((low - pad) as i32).max(first),
        ((high + pad) as i32).saturating_add(1).min(last),
    )
}

/// The segment `a`-`b` with the end to measure it from first. Distances
/// are computed from the first end, and beyond 2^20 the offset of a pixel
/// from it is rounded to an eighth of a pixel or worse, so a segment that
/// starts that far out is turned round when its other end is nearer. Other
/// segments keep their order, and so their exact rounding.
fn near_end_first(a: (f32, f32), b: (f32, f32)) -> ((f32, f32), (f32, f32)) {
    const FAR: f32 = 1_048_576.0;
    let extent = |p: (f32, f32)| p.0.abs().max(p.1.abs());
    if extent(a) > FAR && extent(b) < extent(a) {
        (b, a)
    } else {
        (a, b)
    }
}

fn coverage(p: (f32, f32), a: (f32, f32), b: (f32, f32), half_width: f32) -> f32 {
    // A unit-slope ramp is the box-filter response: the summed coverage
    // across the line is the same for every sub-pixel position, so a
    // shallow line keeps a constant apparent thickness as it drifts
    // through pixel rows. A steeper ramp trades that for "sharper"
    // edges and visibly pulses the width of near-horizontal lines.
    (half_width + 0.5 - distance_to_segment(p, a, b)).clamp(0.0, 1.0)
}

fn blend(bg: Rgb888, fg: Rgb888, t: f32) -> Rgb888 {
    let mix = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * t + 0.5) as u8 };
    Rgb888::new(
        mix(bg.r(), fg.r()),
        mix(bg.g(), fg.g()),
        mix(bg.b(), fg.b()),
    )
}

/// Draw an anti-aliased polyline through `points` (screen coordinates,
/// where integer values are pixel centers).
///
/// A wrapper around [`draw_aa_polyline_iter`] for callers that already
/// hold the points in a slice.
pub fn draw_aa_polyline<C, D>(
    points: &[(f32, f32)],
    width: f32,
    color: C,
    aa: &AntiAlias<C>,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    draw_aa_polyline_iter(points.iter().copied(), width, color, aa, target)
}

/// Draw an anti-aliased polyline through the points an iterator yields
/// (screen coordinates, where integer values are pixel centers).
///
/// Renders exactly what [`draw_aa_polyline`] renders for the same points,
/// but needs no buffer: only a window of four consecutive points is held,
/// so the points can be produced on the fly (for example by transforming
/// a data series point by point).
pub fn draw_aa_polyline_iter<C, D, I>(
    points: I,
    width: f32,
    color: C,
    aa: &AntiAlias<C>,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
    I: IntoIterator<Item = (f32, f32)>,
{
    let bg = (aa.to_rgb)(aa.background);
    draw_aa_polyline_over(points, width, color, aa, |_| bg, target)
}

/// [`draw_aa_polyline_iter`] over a background that is not the same
/// everywhere: `background` gives the RGB form of what lies below a pixel
/// and is asked only for the partially covered ones. The background colour
/// of `aa` is not used.
///
/// `points` is not asked again once it has returned `None`.
///
/// Every caller with its own iterator or closure type gets a copy of the
/// whole renderer (about 2 KB of flash on a Cortex-M0).
pub(crate) fn draw_aa_polyline_over<C, D, I, B>(
    points: I,
    width: f32,
    color: C,
    aa: &AntiAlias<C>,
    mut background: B,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
    I: IntoIterator<Item = (f32, f32)>,
    B: FnMut(Point) -> Rgb888,
{
    let mut points = points.into_iter();
    if width == f32::INFINITY {
        return Ok(());
    }
    let half = (width.max(1.0)) * 0.5;
    let pad = half + 1.0;
    let fg = (aa.to_rgb)(color);
    let (clip_x0, clip_y0, clip_x1, clip_y1) = clip_box(target.bounding_box());

    // Sliding window over the polyline: segment `a`-`b`, with its
    // neighbours `prev`-`a` and `b`-`next` when they exist.
    // The one place that takes a point: with several, the iterator is not
    // inlined, and code of an iterator that is not needed stays in the
    // firmware.
    let mut window: [Option<(f32, f32)>; 3] = [None; 3];
    loop {
        let next = points.next();
        let [prev, a, b] = window;
        window = [a, b, next];
        let (Some(a), Some(b)) = (a, b) else {
            if next.is_none() {
                return Ok(());
            }
            continue;
        };
        let (x0, x1) = clip_range(a.0.min(b.0), a.0.max(b.0), pad, clip_x0, clip_x1);
        let (y0, y1) = clip_range(a.1.min(b.1), a.1.max(b.1), pad, clip_y0, clip_y1);
        // A segment with a non-finite end has no rows to draw.
        let finite = [a.0, a.1, b.0, b.1].iter().all(|v| v.is_finite());
        let rows = finite.then_some(y0..=y1);
        // Both segments at a joint see each other's ends in the same order.
        let this = near_end_first(a, b);
        let before = prev.map(|prev| near_end_first(prev, a));
        let after = next.map(|next| near_end_first(b, next));

        // Row-wise emission. Each row goes out through whichever emitter
        // needs fewer calls: [`fill_coverage_spans`] (one `fill_solid` or
        // `fill_contiguous` per stretch of covered pixels, so partial, full
        // run, partial is one call) or [`fill_coverage_row`] (full runs as
        // `fill_solid`, the blended pixels between them as one `draw_iter`
        // that may reach over uncovered gaps). Ties go to the spans, which
        // send no per-pixel `draw_iter`. Both write each covered pixel once
        // with the same color, so the output does not depend on the choice.
        // The ownership rule is folded into the per-pixel coverage: a pixel
        // another segment owns counts as uncovered here.
        for py in rows.into_iter().flatten() {
            let cov = |px: i32| {
                let p = (px as f32, py as f32);
                let cov = coverage(p, this.0, this.1, half);
                // NaN coverage (a non-finite point) counts as uncovered: the
                // run emitter skipped it, and the span emitter expects no NaN.
                if cov.is_nan() || cov <= 0.0 {
                    return 0.0;
                }
                // A pixel in reach of two consecutive segments is drawn
                // once, by the segment covering it most (ties go to the
                // later segment, consistently on both sides).
                if let Some((from, to)) = before {
                    if coverage(p, from, to, half) > cov {
                        return 0.0;
                    }
                }
                if let Some((from, to)) = after {
                    if coverage(p, from, to, half) >= cov {
                        return 0.0;
                    }
                }
                cov
            };
            let bg = |px: i32| background(Point::new(px, py));
            let (runs, stretches) = row_calls(x0, x1, cov);
            if stretches <= runs {
                fill_coverage_spans(py, x0, x1, color, bg, fg, aa, target, cov)?;
            } else {
                fill_coverage_row(py, x0, x1, color, bg, fg, aa, target, cov)?;
            }
        }

        if next.is_none() {
            return Ok(());
        }
    }
}

/// Columns of a row that [`draw_aa_polyline_max`] collects at a time.
#[cfg(feature = "line")]
const MAX_CHUNK: usize = 64;

/// [`draw_aa_polyline`] for points that lie close together, such as those of
/// a smoothed curve: every pixel gets the highest coverage of *any* segment,
/// and is written once.
///
/// [`draw_aa_polyline_iter`] compares a segment with its two neighbours
/// only, so where points are under a pixel apart, or a polyline comes back
/// onto itself, a segment further away can overwrite a covered pixel with a
/// much lower coverage. This one goes row by row instead, holding the
/// coverage of [`MAX_CHUNK`] columns, and looks at every segment for each.
///
/// `background` is that of [`draw_aa_polyline_over`], and as there, every
/// closure type adds a copy of the renderer.
#[cfg(feature = "line")]
pub(crate) fn draw_aa_polyline_max<C, D, B>(
    points: &[(f32, f32)],
    width: f32,
    color: C,
    aa: &AntiAlias<C>,
    mut background: B,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
    B: FnMut(Point) -> Rgb888,
{
    if width == f32::INFINITY {
        return Ok(());
    }
    let half = (width.max(1.0)) * 0.5;
    let pad = half + 1.0;
    let fg = (aa.to_rgb)(color);
    let (clip_x0, clip_y0, clip_x1, clip_y1) = clip_box(target.bounding_box());

    // The segments that reach the clip box, each with its columns and rows.
    let segments = || {
        points.windows(2).filter_map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            if ![a.0, a.1, b.0, b.1].iter().all(|v| v.is_finite()) {
                return None;
            }
            let columns = clip_range(a.0.min(b.0), a.0.max(b.0), pad, clip_x0, clip_x1);
            let rows = clip_range(a.1.min(b.1), a.1.max(b.1), pad, clip_y0, clip_y1);
            (columns.0 <= columns.1 && rows.0 <= rows.1)
                .then(|| (columns, rows, near_end_first(a, b)))
        })
    };
    let (top, bottom) = segments().fold((i32::MAX, i32::MIN), |(top, bottom), (_, rows, _)| {
        (top.min(rows.0), bottom.max(rows.1))
    });

    // The coverages of the columns being drawn, by the low bits of the column.
    let mut row = [0.0f32; MAX_CHUNK];
    let column = |px: i32| px as usize % MAX_CHUNK;
    for py in top..=bottom {
        let in_row = || segments().filter(move |(_, rows, _)| rows.0 <= py && py <= rows.1);
        let mut from = clip_x0;
        // The next chunk starts at the leftmost column still to be drawn.
        while let Some(x0) = in_row()
            .filter(|(columns, _, _)| columns.1 >= from)
            .map(|(columns, _, _)| columns.0.max(from))
            .min()
        {
            let x1 = x0.saturating_add(MAX_CHUNK as i32 - 1).min(clip_x1);
            row.fill(0.0);
            for (columns, _, (a, b)) in in_row() {
                for px in columns.0.max(x0)..=columns.1.min(x1) {
                    // `max` passes over the NaN of an overflowing distance.
                    let highest = &mut row[column(px)];
                    *highest = highest.max(coverage((px as f32, py as f32), a, b, half));
                }
            }
            // Always spans: a row crosses a dense curve in several places,
            // and the `draw_iter` that `fill_coverage_row` would batch them
            // into costs a window set-up per pixel on many displays.
            let cov = |px: i32| row[column(px)];
            let bg = |px: i32| background(Point::new(px, py));
            fill_coverage_spans(py, x0, x1, color, bg, fg, aa, target, cov)?;
            // At most `i32::MAX`, see `clip_box`.
            from = x1 + 1;
        }
    }
    Ok(())
}

/// Coverage of a pixel at `dist` from the center by a disc of `radius`
/// (unit-slope ramp across the edge).
fn outer_coverage(dist: f32, radius: f32) -> f32 {
    (radius + 0.5 - dist).clamp(0.0, 1.0)
}

/// Coverage of a pixel at `dist` from the center by the outside of a hole
/// of `radius`. A non-positive radius means no hole.
fn inner_coverage(dist: f32, radius: f32) -> f32 {
    if radius <= 0.0 {
        1.0
    } else {
        (dist - radius + 0.5).clamp(0.0, 1.0)
    }
}

/// Draw every pixel of the clipped box around `center` (half-extent
/// `reach`) whose coverage, given by `cov(dx, dy)` for the offset from
/// `center`, is positive. Each pixel is written at most once.
fn fill_coverage<C, D, F>(
    center: (f32, f32),
    reach: f32,
    color: C,
    aa: &AntiAlias<C>,
    target: &mut D,
    cov: F,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
    F: Fn(f32, f32) -> f32,
{
    if !(center.0.is_finite() && center.1.is_finite() && reach.is_finite()) || reach <= 0.0 {
        return Ok(());
    }
    let bg = (aa.to_rgb)(aa.background);
    let fg = (aa.to_rgb)(color);
    let (clip_x0, clip_y0, clip_x1, clip_y1) = clip_box(target.bounding_box());
    let pad = reach + 1.0;
    let (x0, x1) = clip_range(center.0, center.0, pad, clip_x0, clip_x1);
    let (y0, y1) = clip_range(center.1, center.1, pad, clip_y0, clip_y1);

    let at = |px: i32, py: i32| cov(px as f32 - center.0, py as f32 - center.1);
    // Consecutive rows whose covered pixels are the same single stretch
    // `start..end` form a rectangle that is drawn in one call; a small disc
    // (a scatter marker) takes a few. A row scanned ahead that does not
    // continue the rectangle is kept for the next round.
    let mut ahead: Option<RowShape> = None;
    let mut py = y0;
    while py <= y1 {
        let shape = ahead
            .take()
            .unwrap_or_else(|| row_shape(x0, x1, |px| at(px, py)));
        match shape {
            RowShape::Empty => py += 1,
            RowShape::Several => {
                // One call per stretch, unless the run emitter needs fewer
                // (a ring row of partial pixels only is one `draw_iter`
                // across the hole).
                let (runs, stretches) = row_calls(x0, x1, |px| at(px, py));
                if stretches < runs {
                    fill_coverage_spans(
                        py,
                        x0,
                        x1,
                        color,
                        |_| bg,
                        fg,
                        aa,
                        target,
                        |px| at(px, py),
                    )?;
                } else {
                    fill_coverage_row(py, x0, x1, color, |_| bg, fg, aa, target, |px| at(px, py))?;
                }
                py += 1;
            }
            RowShape::One {
                start,
                end,
                mut partial,
            } => {
                let top = py;
                py += 1;
                while py <= y1 {
                    match row_shape(x0, x1, |px| at(px, py)) {
                        RowShape::One {
                            start: s,
                            end: e,
                            partial: p,
                        } if s == start && e == end => {
                            partial |= p;
                            py += 1;
                        }
                        other => {
                            ahead = Some(other);
                            break;
                        }
                    }
                }
                let area = Rectangle::new(
                    Point::new(start, top),
                    Size::new((end - start) as u32, (py - top) as u32),
                );
                if partial {
                    let colors = (top..py).flat_map(|y| {
                        (start..end).map(move |x| {
                            let c = at(x, y);
                            if c >= 1.0 {
                                color
                            } else {
                                (aa.from_rgb)(blend(bg, fg, c))
                            }
                        })
                    });
                    target.fill_contiguous(&area, colors)?;
                } else {
                    target.fill_solid(&area, color)?;
                }
            }
        }
    }
    Ok(())
}

/// Where the covered pixels (coverage `> 0`) of a row lie.
#[derive(Clone, Copy)]
enum RowShape {
    /// No covered pixel.
    Empty,
    /// One stretch of covered pixels, columns `start..end`; `partial` when
    /// any of them is not fully covered.
    One { start: i32, end: i32, partial: bool },
    /// Two or more stretches separated by uncovered pixels.
    Several,
}

/// Classify the row `x0..=x1` from its per-pixel coverage `cov(x)`
/// (never NaN).
fn row_shape<F: FnMut(i32) -> f32>(x0: i32, x1: i32, mut cov: F) -> RowShape {
    let mut px = x0;
    while px <= x1 && cov(px) <= 0.0 {
        px += 1;
    }
    if px > x1 {
        return RowShape::Empty;
    }
    let start = px;
    let mut partial = false;
    while px <= x1 {
        let c = cov(px);
        if c <= 0.0 {
            break;
        }
        partial |= c < 1.0;
        px += 1;
    }
    let end = px;
    while px <= x1 {
        if cov(px) > 0.0 {
            return RowShape::Several;
        }
        px += 1;
    }
    RowShape::One {
        start,
        end,
        partial,
    }
}

/// The calls [`fill_coverage_row`] and [`fill_coverage_spans`] make for
/// the row `x0..=x1` with per-pixel coverage `cov(x)` (never NaN), in
/// that order.
fn row_calls<F: FnMut(i32) -> f32>(x0: i32, x1: i32, mut cov: F) -> (usize, usize) {
    let (mut runs, mut stretches) = (0, 0);
    // `prev` is the coverage class of the previous pixel: 0 uncovered,
    // 1 partial, 2 full. A partial batch of the run emitter only ends at a
    // full pixel, so it reaches over uncovered gaps.
    let mut prev = 0u8;
    let mut in_batch = false;
    for px in x0..=x1 {
        let c = cov(px);
        let class = if c <= 0.0 {
            0
        } else if c >= 1.0 {
            2
        } else {
            1
        };
        if class != 0 && prev == 0 {
            stretches += 1;
        }
        match class {
            2 => {
                if prev != 2 {
                    runs += 1;
                }
                in_batch = false;
            }
            1 if !in_batch => {
                runs += 1;
                in_batch = true;
            }
            _ => {}
        }
        prev = class;
    }
    (runs, stretches)
}

/// Draw one pixel row `y`, columns `x0..=x1` (already clipped), from the
/// per-pixel coverage `cov(x)`, with one call per stretch of covered
/// pixels.
///
/// Pixels with coverage `<= 0` are skipped and split the row into
/// stretches of covered pixels (one per row for a disc, at most two for a
/// ring or a sector). A stretch of only fully covered pixels is sent as
/// one `fill_solid` in `color`; any other stretch as one `fill_contiguous`
/// of a one-pixel-high rectangle, fully covered pixels in `color` and
/// partially covered ones blended from `bg(x)` towards `fg`. That is the
/// color [`fill_coverage_row`] gives each pixel, in at most as many calls:
/// an anti-aliased disc row such as partial, full run, partial becomes
/// one call instead of three. The coverage of each pixel of a mixed
/// stretch is evaluated twice (to find the stretch, then for its colors),
/// so no buffer is needed. Expects `cov` never to be NaN.
#[allow(clippy::too_many_arguments)]
fn fill_coverage_spans<C, D, B, F>(
    y: i32,
    x0: i32,
    x1: i32,
    color: C,
    mut bg: B,
    fg: Rgb888,
    aa: &AntiAlias<C>,
    target: &mut D,
    mut cov: F,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
    B: FnMut(i32) -> Rgb888,
    F: FnMut(i32) -> f32,
{
    let from_rgb = aa.from_rgb;
    let mut px = x0;
    while px <= x1 {
        let c = cov(px);
        if c <= 0.0 {
            px += 1;
            continue;
        }
        let start = px;
        let mut partial = c < 1.0;
        px += 1;
        while px <= x1 {
            let c = cov(px);
            if c <= 0.0 {
                break;
            }
            partial |= c < 1.0;
            px += 1;
        }
        // `px` is one past the stretch: an uncovered pixel (skipped below)
        // or past `x1`.
        let span = Rectangle::new(Point::new(start, y), Size::new((px - start) as u32, 1));
        if partial {
            let colors = (start..px).map(|x| {
                let c = cov(x);
                if c >= 1.0 {
                    color
                } else {
                    from_rgb(blend(bg(x), fg, c))
                }
            });
            target.fill_contiguous(&span, colors)?;
        } else {
            target.fill_solid(&span, color)?;
        }
        // `px` may be `i32::MAX` here, see `clip_box`.
        px = px.saturating_add(1);
    }
    Ok(())
}

/// Draw one pixel row `y`, columns `x0..=x1` (already clipped), from the
/// per-pixel coverage `cov(x)`.
///
/// Pixels with coverage `<= 0` are skipped. Each run of fully covered
/// pixels (coverage `>= 1`) is sent as a single `fill_solid` of a
/// one-pixel-high rectangle in `color`. Partially covered pixels are
/// blended from `bg(x)` towards `fg` (the RGB forms of the background and of
/// `color`) and sent through `draw_iter`, one call for each stretch of the
/// row between full runs. Each pixel is written at most once, with the
/// same color a per-pixel loop would give.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_coverage_row<C, D, B, F>(
    y: i32,
    x0: i32,
    x1: i32,
    color: C,
    mut bg: B,
    fg: Rgb888,
    aa: &AntiAlias<C>,
    target: &mut D,
    mut cov: F,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
    B: FnMut(i32) -> Rgb888,
    F: FnMut(i32) -> f32,
{
    let from_rgb = aa.from_rgb;
    let mut px = x0;
    while px <= x1 {
        let c = cov(px);
        if c <= 0.0 {
            px += 1;
            continue;
        }
        if c >= 1.0 {
            let start = px;
            px += 1;
            while px <= x1 && cov(px) >= 1.0 {
                px += 1;
            }
            let run = Rectangle::new(Point::new(start, y), Size::new((px - start) as u32, 1));
            target.fill_solid(&run, color)?;
            continue;
        }
        // A partial pixel: batch it with the following partial (or empty)
        // pixels up to the next fully covered one, which is left for the
        // outer loop. Coverage is evaluated again inside the iterator, so
        // the batch carries no pixel of its own.
        target.draw_iter(core::iter::from_fn(|| {
            while px <= x1 {
                let c = cov(px);
                if c >= 1.0 {
                    return None;
                }
                let x = px;
                px += 1;
                if c > 0.0 {
                    return Some(Pixel(Point::new(x, y), from_rgb(blend(bg(x), fg, c))));
                }
            }
            None
        }))?;
    }
    Ok(())
}

/// Draw an anti-aliased filled disc.
///
/// `center` is in screen coordinates, where integer values are pixel
/// centers. Pixels fully inside get `color` exactly; edge pixels are
/// blended against `aa.background` with coverage
/// `(radius + 0.5 - distance).clamp(0, 1)`, so the summed coverage is
/// about π·radius². Pixels are clipped to `target.bounding_box()` and each
/// is written at most once.
pub fn fill_aa_circle<C, D>(
    center: (f32, f32),
    radius: f32,
    color: C,
    aa: &AntiAlias<C>,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    fill_coverage(center, radius, color, aa, target, |dx, dy| {
        outer_coverage(sqrt(dx * dx + dy * dy), radius)
    })
}

/// Draw an anti-aliased ring (annulus) between `inner_radius` and
/// `outer_radius`.
///
/// Use it for a circle outline of stroke width `w` (radii `r ± w/2`) or
/// for the edge band of a donut. Coverage is the minimum of the outer
/// edge coverage `(outer_radius + 0.5 - d)` and the inner edge coverage
/// `(d - inner_radius + 0.5)`, each clamped to `[0, 1]`; an
/// `inner_radius` of zero or less draws a filled disc. The hole is left
/// untouched. Coordinates, blending and clipping are as for
/// [`fill_aa_circle`].
pub fn draw_aa_ring<C, D>(
    center: (f32, f32),
    outer_radius: f32,
    inner_radius: f32,
    color: C,
    aa: &AntiAlias<C>,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    fill_coverage(center, outer_radius, color, aa, target, |dx, dy| {
        let d = sqrt(dx * dx + dy * dy);
        outer_coverage(d, outer_radius).min(inner_coverage(d, inner_radius))
    })
}

/// Unit direction of `angle` in screen coordinates (y pointing down).
fn screen_direction(angle: f32) -> (f32, f32) {
    let x = f32::from_number(Math::cos(angle.to_number()));
    let y = -f32::from_number(Math::sin(angle.to_number()));
    // Renormalise: the approximate backends are a little off unit length.
    let len = sqrt(x * x + y * y);
    if len <= f32::EPSILON {
        (1.0, 0.0)
    } else {
        (x / len, y / len)
    }
}

/// Draw an anti-aliased annular sector (a pie slice, or a donut slice
/// when `inner_radius > 0`).
///
/// Angles are in radians, counter-clockwise from +x with screen y flipped
/// (`angle = atan2(-dy, dx)`), the convention of the pie chart. The slice
/// sweeps counter-clockwise from `start_angle` to `end_angle`; an
/// `end_angle` below `start_angle` wraps past 0 (so `start = 3π/2`,
/// `end = π/4` covers the quadrant around 0), however many turns below it
/// is. A sweep of 2π or more is a full disc or ring with no angular edges;
/// equal angles draw nothing.
///
/// The angles are `f32`, whose spacing grows with their size: from about
/// 10,000 radians (spacing 0.001) a slice is inexact, with edges a fifth of
/// a pixel or more off at a radius of 200, and from millions of radians it is
/// visibly wrong or empty at any size.
///
/// Radial edges are covered as in [`draw_aa_ring`]. Each angular edge
/// gets coverage `(s + 0.5).clamp(0, 1)` from the signed distance `s` to
/// the line of its boundary ray (positive on the slice side); the two are
/// intersected (min) for sweeps up to π and united (max) for larger
/// sweeps, and the result is combined with the radial coverage by min.
///
/// Both lines also run on past the center, so the narrow side of a slice or
/// opening below π/3 is ended at the tip: its coverage is at most
/// `(t + 1).clamp(0, 1)`, with `t` the pixel's projection on the direction
/// of that side. A thin slice reaches no pixel a whole pixel or more behind
/// its tip, and the rest of the disc has no gap there.
/// Coordinates, blending and clipping are as for [`fill_aa_circle`].
#[allow(clippy::too_many_arguments)]
pub fn fill_aa_sector<C, D>(
    center: (f32, f32),
    outer_radius: f32,
    inner_radius: f32,
    start_angle: f32,
    end_angle: f32,
    color: C,
    aa: &AntiAlias<C>,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    use core::f32::consts::{PI, TAU};

    let mut sweep = end_angle - start_angle;
    if !sweep.is_finite() {
        return Ok(());
    }
    if sweep < 0.0 {
        // Wrap past 0. Up to 64 turns by repeated addition, which fixes the
        // exact rounding of these everyday sweeps.
        let mut turns = 0;
        while sweep < 0.0 && turns < 64 {
            sweep += TAU;
            turns += 1;
        }
        // Further turns go in one remainder, so no angle makes a long loop.
        if sweep < 0.0 {
            sweep = (end_angle - start_angle) % TAU;
            if sweep < 0.0 {
                sweep += TAU;
            }
        }
    }
    if sweep >= TAU {
        return draw_aa_ring(center, outer_radius, inner_radius, color, aa, target);
    }
    if sweep <= 0.0 {
        return Ok(());
    }

    let (sx, sy) = screen_direction(start_angle);
    let (ex, ey) = screen_direction(start_angle + sweep);
    let union = sweep > PI;
    // The sum of the two ray directions points into the narrow side, the
    // slice or the opening. From π/3 on, the edge coverages alone end that
    // side at the tip, and the zero vector leaves them as they are.
    let (mx, my) = if sweep.min(TAU - sweep) < PI / 3.0 {
        let (x, y) = (sx + ex, sy + ey);
        let len = sqrt(x * x + y * y);
        (x / len, y / len)
    } else {
        (0.0, 0.0)
    };

    fill_coverage(center, outer_radius, color, aa, target, |dx, dy| {
        let d = sqrt(dx * dx + dy * dy);
        let radial = outer_coverage(d, outer_radius).min(inner_coverage(d, inner_radius));
        if radial <= 0.0 {
            return 0.0;
        }
        // Signed distances to the boundary lines, positive on the slice
        // side: counter-clockwise (on screen) of the start ray and
        // clockwise of the end ray. With y pointing down these are the
        // 2D cross products below.
        let s_start = dx * sy - dy * sx;
        let s_end = dy * ex - dx * ey;
        let c_start = (s_start + 0.5).clamp(0.0, 1.0);
        let c_end = (s_end + 0.5).clamp(0.0, 1.0);
        // The same limit on both sides of the split, so that a slice and
        // the rest of the disc still add up.
        let tip = (dx * mx + dy * my + 1.0).clamp(0.0, 1.0);
        let angular = if union {
            c_start.max(c_end).max(1.0 - tip)
        } else {
            c_start.min(c_end).min(tip)
        };
        radial.min(angular)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_basics() {
        // The default math backend (micromath) approximates sqrt to within
        // a few percent; AA coverage only needs sub-pixel accuracy.
        let d1 = distance_to_segment((0.0, 1.0), (0.0, 0.0), (10.0, 0.0));
        assert!((d1 - 1.0).abs() < 0.05, "{d1}");
        let d2 = distance_to_segment((-3.0, 4.0), (0.0, 0.0), (10.0, 0.0));
        assert!((d2 - 5.0).abs() < 0.25, "{d2}");
    }

    #[test]
    fn coverage_is_clamped() {
        let a = (0.0, 0.0);
        let b = (10.0, 0.0);
        assert_eq!(coverage((5.0, 0.0), a, b, 1.0), 1.0);
        assert_eq!(coverage((5.0, 10.0), a, b, 1.0), 0.0);
        let edge = coverage((5.0, 1.2), a, b, 1.0);
        assert!(edge > 0.0 && edge < 1.0);
    }

    #[test]
    fn blend_endpoints() {
        let bg = Rgb888::new(0, 0, 0);
        let fg = Rgb888::new(200, 100, 50);
        assert_eq!(blend(bg, fg, 0.0), bg);
        assert_eq!(blend(bg, fg, 1.0), fg);
    }

    use core::f32::consts::{FRAC_PI_2, PI, TAU};
    use embedded_graphics::mock_display::MockDisplay;

    const BG: Rgb888 = Rgb888::BLACK;
    const FG: Rgb888 = Rgb888::WHITE;

    fn display() -> MockDisplay<Rgb888> {
        MockDisplay::new()
    }

    fn at(d: &MockDisplay<Rgb888>, x: i32, y: i32) -> Option<Rgb888> {
        d.get_pixel(Point::new(x, y))
    }

    /// Summed coverage of white-on-black output, in pixels.
    fn coverage_sum(d: &MockDisplay<Rgb888>) -> f32 {
        let mut sum = 0.0;
        for y in 0..64 {
            for x in 0..64 {
                if let Some(c) = at(d, x, y) {
                    sum += c.r() as f32 / 255.0;
                }
            }
        }
        sum
    }

    fn is_partial(c: Option<Rgb888>) -> bool {
        matches!(c, Some(c) if c.r() > 0 && c.r() < 255)
    }

    #[test]
    fn circle_interior_edge_and_outside() {
        let mut d = display();
        let aa = AntiAlias::over(BG);
        fill_aa_circle((32.0, 32.0), 10.0, FG, &aa, &mut d).unwrap();
        // Interior is exactly the color.
        assert_eq!(at(&d, 32, 32), Some(FG));
        assert_eq!(at(&d, 38, 35), Some(FG));
        // Well outside is untouched.
        assert_eq!(at(&d, 32, 45), None);
        assert_eq!(at(&d, 42, 42), None);
        assert_eq!(at(&d, 0, 0), None);
        // On the diagonal edge (distance ~10.0 + fraction) coverage is partial.
        assert!(is_partial(at(&d, 39, 39)), "{:?}", at(&d, 39, 39));
        // Exactly on the radius: half coverage.
        let c = at(&d, 42, 32).unwrap();
        assert!((c.r() as i32 - 128).abs() <= 2, "{c:?}");
    }

    #[test]
    fn circle_summed_coverage_is_area() {
        for &(cx, cy, r) in &[(32.0, 32.0, 20.0), (31.3, 32.7, 12.5), (32.5, 32.5, 6.0)] {
            let mut d = display();
            fill_aa_circle((cx, cy), r, FG, &AntiAlias::over(BG), &mut d).unwrap();
            let area = PI * r * r;
            let sum = coverage_sum(&d);
            assert!((sum - area).abs() / area < 0.02, "r={r}: {sum} vs {area}");
        }
    }

    #[test]
    fn circle_is_clipped_to_target() {
        // Partly off-screen: MockDisplay panics on out-of-bounds drawing.
        let mut d = display();
        fill_aa_circle((2.0, 60.0), 10.0, FG, &AntiAlias::over(BG), &mut d).unwrap();
        assert_eq!(at(&d, 0, 63), Some(FG));
    }

    #[test]
    fn ring_hole_band_and_area() {
        let mut d = display();
        draw_aa_ring((32.0, 32.0), 20.0, 15.0, FG, &AntiAlias::over(BG), &mut d).unwrap();
        // Hole and far outside are untouched.
        assert_eq!(at(&d, 32, 32), None);
        assert_eq!(at(&d, 40, 32), None);
        assert_eq!(at(&d, 32, 55), None);
        // Middle of the band is solid.
        assert_eq!(at(&d, 32 + 17, 32), Some(FG));
        assert_eq!(at(&d, 32, 32 - 18), Some(FG));
        // Both edges are partial.
        assert!(is_partial(at(&d, 32 + 20, 32)));
        assert!(is_partial(at(&d, 32 - 15, 32)));
        let area = PI * (20.0 * 20.0 - 15.0 * 15.0);
        let sum = coverage_sum(&d);
        assert!((sum - area).abs() / area < 0.03, "{sum} vs {area}");
    }

    #[test]
    fn ring_without_hole_is_a_disc() {
        let mut a = display();
        let mut b = display();
        let aa = AntiAlias::over(BG);
        draw_aa_ring((30.4, 33.2), 9.0, 0.0, FG, &aa, &mut a).unwrap();
        fill_aa_circle((30.4, 33.2), 9.0, FG, &aa, &mut b).unwrap();
        a.assert_eq(&b);
    }

    #[test]
    fn sector_first_quadrant_only() {
        let mut d = display();
        let aa = AntiAlias::over(BG);
        fill_aa_sector((32.0, 32.0), 20.0, 0.0, 0.0, FRAC_PI_2, FG, &aa, &mut d).unwrap();
        // Inside the quadrant (up and to the right on screen).
        assert_eq!(at(&d, 40, 24), Some(FG));
        assert_eq!(at(&d, 45, 28), Some(FG));
        // The other quadrants are untouched (beyond the half-pixel ramp).
        for y in 0..64 {
            for x in 0..64 {
                let (dx, dy) = (x - 32, y - 32);
                if dx <= -1 || dy >= 1 {
                    assert_eq!(at(&d, x, y), None, "({x}, {y})");
                }
            }
        }
        // Pixels on the boundary rays are half covered.
        let c = at(&d, 40, 32).unwrap();
        assert!((c.r() as i32 - 128).abs() <= 2, "{c:?}");
        let c = at(&d, 32, 24).unwrap();
        assert!((c.r() as i32 - 128).abs() <= 2, "{c:?}");
        let area = PI * 400.0 / 4.0;
        let sum = coverage_sum(&d);
        assert!((sum - area).abs() / area < 0.03, "{sum} vs {area}");
    }

    #[test]
    fn sector_diagonal_edge_is_partial() {
        let mut d = display();
        let aa = AntiAlias::over(BG);
        let a = PI / 6.0;
        fill_aa_sector((32.0, 32.0), 25.0, 0.0, a, 2.0 * a, FG, &aa, &mut d).unwrap();
        // Point near (but not on) the start ray at 30 degrees.
        let (x, y) = (32 + 17, 32 - 10); // angle ~30.5 degrees
        assert!(is_partial(at(&d, x, y)), "{:?}", at(&d, x, y));
        // Far from both rays, inside: solid.
        assert_eq!(at(&d, 32 + 14, 32 - 14), Some(FG));
    }

    #[test]
    fn sector_wraps_past_zero() {
        // From -45 degrees (as 7π/4) to +45 degrees: the wedge around +x.
        let mut d = display();
        let aa = AntiAlias::over(BG);
        fill_aa_sector(
            (32.0, 32.0),
            20.0,
            0.0,
            7.0 * PI / 4.0,
            PI / 4.0,
            FG,
            &aa,
            &mut d,
        )
        .unwrap();
        assert_eq!(at(&d, 45, 32), Some(FG));
        assert_eq!(at(&d, 19, 32), None);
        assert_eq!(at(&d, 32, 20), None);
        assert_eq!(at(&d, 32, 44), None);
        let area = PI * 400.0 / 4.0;
        let sum = coverage_sum(&d);
        assert!((sum - area).abs() / area < 0.03, "{sum} vs {area}");
    }

    #[test]
    fn sector_larger_than_pi() {
        // Three quadrants: everything except the lower-right one on screen.
        let mut d = display();
        let aa = AntiAlias::over(BG);
        fill_aa_sector(
            (32.0, 32.0),
            20.0,
            0.0,
            0.0,
            3.0 * FRAC_PI_2,
            FG,
            &aa,
            &mut d,
        )
        .unwrap();
        assert_eq!(at(&d, 40, 24), Some(FG));
        assert_eq!(at(&d, 24, 24), Some(FG));
        assert_eq!(at(&d, 24, 40), Some(FG));
        assert_eq!(at(&d, 40, 40), None);
        let area = PI * 400.0 * 0.75;
        let sum = coverage_sum(&d);
        assert!((sum - area).abs() / area < 0.03, "{sum} vs {area}");
    }

    #[test]
    fn sector_full_sweep_and_empty() {
        let aa = AntiAlias::over(BG);
        let mut a = display();
        let mut b = display();
        fill_aa_sector((32.0, 32.0), 15.0, 5.0, 1.0, 1.0 + TAU, FG, &aa, &mut a).unwrap();
        draw_aa_ring((32.0, 32.0), 15.0, 5.0, FG, &aa, &mut b).unwrap();
        a.assert_eq(&b);

        let mut e = display();
        fill_aa_sector((32.0, 32.0), 15.0, 0.0, 1.0, 1.0, FG, &aa, &mut e).unwrap();
        e.assert_eq(&display());
    }

    #[test]
    fn sector_halves_sum_to_disc() {
        // Adjacent sectors share an edge: their coverages add up to one.
        let aa = AntiAlias::over(BG);
        let mut a = display();
        let mut b = display();
        fill_aa_sector((32.0, 32.0), 20.0, 0.0, 0.3, 2.0, FG, &aa, &mut a).unwrap();
        fill_aa_sector((32.0, 32.0), 20.0, 0.0, 2.0, 0.3, FG, &aa, &mut b).unwrap();
        let area = PI * 400.0;
        let sum = coverage_sum(&a) + coverage_sum(&b);
        assert!((sum - area).abs() / area < 0.02, "{sum} vs {area}");
    }

    #[test]
    fn donut_sector_leaves_hole() {
        let mut d = display();
        let aa = AntiAlias::over(BG);
        fill_aa_sector((32.0, 32.0), 20.0, 10.0, 0.0, FRAC_PI_2, FG, &aa, &mut d).unwrap();
        assert_eq!(at(&d, 34, 30), None);
        assert_eq!(at(&d, 43, 21), Some(FG));
        assert!(is_partial(at(&d, 32 + 10, 32 - 1)) || is_partial(at(&d, 32 + 10, 32 - 2)));
    }

    #[test]
    fn with_background_changes_blend_target() {
        let red = Rgb888::new(200, 0, 0);
        let aa = AntiAlias::over(BG).with_background(red);
        assert_eq!(aa.background, red);
        let mut d = display();
        fill_aa_circle((32.0, 32.0), 10.0, FG, &aa, &mut d).unwrap();
        // Half coverage blends white with red, not with black.
        let c = at(&d, 42, 32).unwrap();
        assert!((c.r() as i32 - 228).abs() <= 2, "{c:?}");
        assert!((c.g() as i32 - 128).abs() <= 2, "{c:?}");
        // Interior is still exactly the color.
        assert_eq!(at(&d, 32, 32), Some(FG));
    }

    /// The former per-pixel loop of `fill_coverage`: one `draw_iter` call
    /// per covered pixel of the clipped box.
    fn per_pixel_reference<F: Fn(f32, f32) -> f32>(
        center: (f32, f32),
        reach: f32,
        color: Rgb888,
        aa: &AntiAlias<Rgb888>,
        target: &mut MockDisplay<Rgb888>,
        cov: F,
    ) {
        let (bg, fg) = ((aa.to_rgb)(aa.background), (aa.to_rgb)(color));
        let pad = reach + 1.0;
        let x0 = ((center.0 - pad) as i32).max(0);
        let x1 = ((center.0 + pad) as i32 + 1).min(63);
        let y0 = ((center.1 - pad) as i32).max(0);
        let y1 = ((center.1 + pad) as i32 + 1).min(63);
        for py in y0..=y1 {
            for px in x0..=x1 {
                let c = cov(px as f32 - center.0, py as f32 - center.1);
                if c <= 0.0 {
                    continue;
                }
                let c = if c >= 1.0 {
                    color
                } else {
                    (aa.from_rgb)(blend(bg, fg, c))
                };
                target
                    .draw_iter(core::iter::once(Pixel(Point::new(px, py), c)))
                    .unwrap();
            }
        }
    }

    #[test]
    fn row_spans_match_per_pixel_loop() {
        let color = Rgb888::new(200, 90, 30);
        let aa = AntiAlias::over(Rgb888::new(10, 20, 250));
        // (center, outer radius, inner radius, start angle, end angle)
        type Case = ((f32, f32), f32, f32, f32, f32);
        let cases: [Case; 5] = [
            ((31.3, 30.6), 20.2, 0.0, 0.0, TAU),
            ((32.0, 32.0), 25.0, 11.5, 0.0, TAU),
            ((30.5, 33.2), 22.0, 0.0, 0.4, 2.1),
            ((33.0, 29.0), 24.0, 8.0, 1.0, 1.0 + 1.3 * PI),
            ((3.0, 60.0), 18.0, 0.0, 0.0, TAU), // clipped
        ];
        for (center, outer, inner, start, end) in cases {
            let mut spans = display();
            fill_aa_sector(center, outer, inner, start, end, color, &aa, &mut spans).unwrap();

            let mut sweep = end - start;
            if sweep < 0.0 {
                sweep += TAU;
            }
            let (sx, sy) = screen_direction(start);
            let (ex, ey) = screen_direction(start + sweep);
            let mut reference = display();
            per_pixel_reference(center, outer, color, &aa, &mut reference, |dx, dy| {
                let d = sqrt(dx * dx + dy * dy);
                let radial = outer_coverage(d, outer).min(inner_coverage(d, inner));
                if sweep >= TAU || radial <= 0.0 {
                    return radial;
                }
                let c_start = (dx * sy - dy * sx + 0.5).clamp(0.0, 1.0);
                let c_end = (dy * ex - dx * ey + 0.5).clamp(0.0, 1.0);
                let angular = if sweep > PI {
                    c_start.max(c_end)
                } else {
                    c_start.min(c_end)
                };
                radial.min(angular)
            });
            spans.assert_eq(&reference);
        }
    }

    /// Small discs and rings (scatter markers and their borders), whose
    /// rows merge into rectangles, at whole, half and arbitrary centres,
    /// and clipped at every edge, match the former per-pixel loop.
    #[test]
    fn small_marker_rectangles_match_per_pixel_loop() {
        let color = Rgb888::new(200, 90, 30);
        let aa = AntiAlias::over(Rgb888::new(10, 20, 250));
        let centres = [
            (20.0, 20.0),
            (19.5, 19.5),
            (21.3, 18.7),
            (0.5, 30.0),
            (63.0, 1.5),
            (30.2, 63.4),
        ];
        for center in centres {
            for outer in [0.5f32, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 6.0] {
                for inner in [0.0f32, outer - 1.0, outer * 0.5] {
                    let mut spans = display();
                    draw_aa_ring(center, outer, inner, color, &aa, &mut spans).unwrap();
                    let mut reference = display();
                    per_pixel_reference(center, outer, color, &aa, &mut reference, |dx, dy| {
                        let d = sqrt(dx * dx + dy * dy);
                        outer_coverage(d, outer).min(inner_coverage(d, inner))
                    });
                    spans.assert_eq(&reference);
                }
            }
        }
    }
}
