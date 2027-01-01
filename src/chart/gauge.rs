//! Gauge chart implementation.
//!
//! This module provides gauge chart functionality for displaying a single value with a
//! value range and threshold zones. Supports various gauge styles including speedometer,
//! temperature gauge, and progress indicators.
//!
//! There is no needle animation API: to animate the needle, the caller draws a new
//! value in each frame (see [`GaugeChart`]).

use super::gauge_spans::{BandCache, RowRects, SpanTarget, BAND_ROWS, MAX_BAND_WIDTH};
use crate::chart::traits::{Chart, ChartBuilder, ChartConfig};
use crate::data::DataPoint;
use crate::error::{ChartError, ChartResult};
#[cfg(not(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
)))]
use crate::math::{Math, NumericConversion};
use embedded_graphics::{
    draw_target::DrawTarget,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use heapless::Vec;

/// A gauge chart for displaying a single value with a value range and threshold zones
///
/// It shows the `y` of the first point of its data, or 0 if there is none. If
/// that is NaN, no needle is drawn.
///
/// It draws a background arc, the threshold zones on it, the needle and the center
/// hub. No tick marks, value text, labels or title are drawn, although there are types
/// to describe some of them.
///
/// There is no needle animation API: each call to `draw` shows the value it is given.
/// To animate the needle, draw a new value in each frame. `draw` does not erase the
/// previous needle, so clear the target between frames or pass a config with a
/// background color.
#[derive(Debug, Clone)]
pub struct GaugeChart<C: PixelColor> {
    style: GaugeChartStyle<C>,
    config: ChartConfig<C>,
    gauge_type: GaugeType,
    value_range: ValueRange,
}

/// Style configuration for gauge charts
///
/// [`GaugeChartBuilder`] sets parts of it: the radius, the needle (except
/// [`NeedleStyle::animated`]) and the threshold zones. It has no method for the other
/// settings, and [`GaugeChart::style`] only reads them.
#[derive(Debug, Clone)]
pub struct GaugeChartStyle<C: PixelColor> {
    /// Arc configuration for the gauge background
    pub arc_style: ArcStyle<C>,
    /// Needle configuration
    pub needle_style: NeedleStyle<C>,
    /// Threshold zones with colors
    pub threshold_zones: Vec<ThresholdZone<C>, 8>,
    /// Center hub style
    pub center_style: CenterStyle<C>,
    /// Tick marks configuration. Has no effect: no tick marks are drawn, whether it
    /// is `Some` or `None`.
    pub tick_style: Option<TickStyle<C>>,
    /// Value display configuration. Has no effect: the value is not drawn as text,
    /// whether it is `Some` or `None`.
    pub value_display: Option<ValueDisplayStyle<C>>,
}

/// Arc style configuration for the gauge background
#[derive(Debug, Clone, Copy)]
pub struct ArcStyle<C: PixelColor> {
    /// Background arc color
    pub background_color: C,
    /// Background arc width
    pub background_width: u32,
    /// Value arc color. Has no effect: no value arc is drawn.
    pub value_color: Option<C>,
    /// Width of the threshold zone arcs
    pub value_width: u32,
    /// Arc radius
    pub radius: u32,
}

/// Needle style configuration
#[derive(Debug, Clone, Copy)]
pub struct NeedleStyle<C: PixelColor> {
    /// Needle shape
    pub shape: NeedleShape,
    /// Needle color
    pub color: C,
    /// Needle length as a fraction of the radius (0.0 to 1.0).
    /// [`GaugeChartBuilder::needle_style`] clamps it to that range. The drawn needle
    /// is at most 16384 pixels long.
    pub length: f32,
    /// Needle width
    pub width: u32,
    /// Has no effect: the needle is not animated, whatever this says (see
    /// [`GaugeChart`]).
    pub animated: bool,
}

/// Available needle shapes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeedleShape {
    /// Simple line needle
    Line,
    /// Line needle with an arrow head
    Arrow,
    /// Draws the same as [`NeedleShape::Arrow`]
    Pointer,
}

/// Threshold zone configuration
#[derive(Debug, Clone)]
pub struct ThresholdZone<C: PixelColor> {
    /// Start value of the zone
    pub start: f32,
    /// End value of the zone
    pub end: f32,
    /// Color for this zone
    pub color: C,
    /// Zone name. Has no effect: it is not drawn.
    pub label: Option<heapless::String<16>>,
}

/// Center hub style
#[derive(Debug, Clone, Copy)]
pub struct CenterStyle<C: PixelColor> {
    /// Center hub color
    pub color: C,
    /// Center hub radius
    pub radius: u32,
    /// Whether to show center hub
    pub visible: bool,
}

/// Tick marks style
///
/// Has no effect: the gauge draws no tick marks.
#[derive(Debug, Clone, Copy)]
pub struct TickStyle<C: PixelColor> {
    /// Major tick color
    pub major_color: C,
    /// Minor tick color
    pub minor_color: C,
    /// Major tick length
    pub major_length: u32,
    /// Minor tick length
    pub minor_length: u32,
    /// Major tick width
    pub major_width: u32,
    /// Minor tick width
    pub minor_width: u32,
    /// Number of major ticks
    pub major_count: u32,
    /// Number of minor ticks between major ticks
    pub minor_count: u32,
}

/// Value display style
///
/// Has no effect, none of its fields: the gauge does not draw its value as text.
#[derive(Debug, Clone)]
pub struct ValueDisplayStyle<C: PixelColor> {
    /// Text color
    pub color: C,
    /// Font size (if supported)
    pub font_size: u32,
    /// Position relative to center
    pub position: ValueDisplayPosition,
    /// Number format
    pub format: ValueFormat,
    /// Whether to show units
    pub show_units: bool,
    /// Units text
    pub units: Option<heapless::String<8>>,
}

/// Value display position
///
/// Has no effect: see [`ValueDisplayStyle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueDisplayPosition {
    /// Center of the gauge
    Center,
    /// Below the center
    Below,
    /// Above the center
    Above,
}

/// Value format options
///
/// Has no effect: see [`ValueDisplayStyle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueFormat {
    /// Integer format
    Integer,
    /// One decimal place
    OneDecimal,
    /// Two decimal places
    TwoDecimal,
    /// Percentage
    Percentage,
}

/// Gauge type configuration
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GaugeType {
    /// Semicircle gauge (180 degrees)
    Semicircle,
    /// Three-quarter circle gauge (270 degrees)
    ThreeQuarter,
    /// Full circle gauge (360 degrees)
    FullCircle,
    /// Custom angle range, in degrees clockwise from the positive x axis (to the
    /// right).
    ///
    /// Both angles must be finite. Keep them within -36,000 to 36,000: there the
    /// needle is placed to within about 1.5 px at the default radius (the
    /// `fixed-point` backend is less accurate at any angle).
    /// [`GaugeChartBuilder::build`] does not check them, and larger ones can be
    /// drawn wrong.
    ///
    /// A sweep of more than 1800 degrees draws the background arc as an exact
    /// ring.
    Custom {
        /// Start angle in degrees
        start_angle: f32,
        /// End angle in degrees
        end_angle: f32,
    },
}

/// Value range for the gauge
#[derive(Debug, Clone, Copy)]
pub struct ValueRange {
    /// Minimum value
    pub min: f32,
    /// Maximum value
    pub max: f32,
}

impl<C: PixelColor> GaugeChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new gauge chart with default styling
    pub fn new() -> Self {
        Self {
            style: GaugeChartStyle::default(),
            config: ChartConfig::default(),
            gauge_type: GaugeType::Semicircle,
            value_range: ValueRange {
                min: 0.0,
                max: 100.0,
            },
        }
    }

    /// Create a builder for configuring the gauge chart
    pub fn builder() -> GaugeChartBuilder<C> {
        GaugeChartBuilder::new()
    }

    /// Get the gauge type
    pub fn gauge_type(&self) -> GaugeType {
        self.gauge_type
    }

    /// Get the value range
    pub fn value_range(&self) -> ValueRange {
        self.value_range
    }

    /// Get the current gauge chart style
    pub fn style(&self) -> &GaugeChartStyle<C> {
        &self.style
    }

    /// Get the chart configuration
    pub fn config(&self) -> &ChartConfig<C> {
        &self.config
    }

    /// Calculate the angle for a given value
    fn value_to_angle(&self, value: f32) -> f32 {
        let normalized =
            (value - self.value_range.min) / (self.value_range.max - self.value_range.min);
        let normalized = normalized.clamp(0.0, 1.0);

        let (start_angle, end_angle) = self.get_angle_range();
        start_angle + (normalized * (end_angle - start_angle))
    }

    /// The start and end angles of `zone` within the gauge's range; `None` if
    /// it covers nothing or has a NaN bound.
    #[inline(never)]
    fn zone_angles(&self, zone: &ThresholdZone<C>) -> Option<(f32, f32)> {
        if has_nan_bound(zone) {
            return None;
        }
        let (start_angle, end_angle) = self.get_angle_range();
        let within = |value: f32| self.value_to_angle(value).max(start_angle).min(end_angle);
        let (from, to) = (within(zone.start), within(zone.end));
        if from >= to {
            return None;
        }
        Some((from, to))
    }

    /// Get the start and end angles for the gauge type
    fn get_angle_range(&self) -> (f32, f32) {
        match self.gauge_type {
            GaugeType::Semicircle => (-90.0, 90.0),
            GaugeType::ThreeQuarter => (-135.0, 135.0),
            GaugeType::FullCircle => (0.0, 360.0),
            GaugeType::Custom {
                start_angle,
                end_angle,
            } => (start_angle, end_angle),
        }
    }

    /// Draw the background arc and the threshold zones.
    ///
    /// The arcs are the thick line segments of 0.4.0: 60 for the background,
    /// one per 3 degrees or more for each zone, the zones over the background
    /// and a later zone over an earlier one. [`Self::draw_arc_segments`]
    /// writes exactly their pixels as runs. A gauge whose segments
    /// embedded-graphics cannot stroke (see [`Self::segments_drawable`]) gets
    /// the exact ring of [`Self::draw_arcs_ring`] instead.
    fn draw_arcs<D>(&self, center: Point, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let bounds = target.bounding_box();
        if bounds.size.width == 0 || bounds.size.height == 0 {
            return Ok(());
        }
        if self.segments_drawable(center, bounds) {
            self.draw_arc_segments(center, target)
        } else {
            self.draw_arcs_ring(center, target)
        }
    }

    /// Stroke `index` of the arcs: 0 is the background, `n` is zone `n - 1`.
    ///
    /// `None` for a zone that does not exist or is empty.
    #[inline(never)]
    fn arc_stroke(&self, index: usize) -> Option<ArcStroke> {
        let (start_angle, end_angle) = self.get_angle_range();
        if index == 0 {
            let segments = 60;
            return Some(ArcStroke {
                start: start_angle,
                step: (end_angle - start_angle) / segments as f32,
                segments,
                width: self.style.arc_style.background_width,
                background: true,
            });
        }
        let zone = self.style.threshold_zones.get(index - 1)?;
        let (zone_start_angle, zone_end_angle) = self.zone_angles(zone)?;
        let segments = ((zone_end_angle - zone_start_angle).abs() / 3.0).max(1.0) as u32;
        Some(ArcStroke {
            start: zone_start_angle,
            step: (zone_end_angle - zone_start_angle) / segments as f32,
            segments,
            width: self.style.arc_style.value_width,
            background: false,
        })
    }

    /// Colour of stroke `index` (see [`Self::arc_stroke`]).
    #[inline]
    fn arc_color(&self, index: u8) -> C {
        match index {
            0 => self.style.arc_style.background_color,
            n => self.style.threshold_zones[n as usize - 1].color,
        }
    }

    /// The stroke colours by index, as a [`BandCache`] asks for them.
    ///
    /// One closure type for every use, so that the cache's generic code is
    /// compiled once per draw target.
    #[inline]
    fn palette(&self) -> impl Fn(u8) -> C + '_ {
        move |index| self.arc_color(index)
    }

    /// Whether the arcs can be drawn as the line segments of 0.4.0.
    ///
    /// Not so where a segment would span more than [`MAX_SEGMENT_STEP`] and
    /// cut across the dial, nor where that drawing overflowed in
    /// embedded-graphics or took unbounded time: a centre near the `i32`
    /// limits, a radius above
    /// [`MAX_SEGMENT_RADIUS`], angles that are not finite or beyond
    /// [`MAX_SEGMENT_ANGLE`], more than [`MAX_ARC_SEGMENTS`] segments, or a
    /// stroke width times segment length beyond what a thick `Line` can
    /// square in `i32`. A target wider than the span cache's 8192 columns is
    /// excluded as well, and so is a build without any math backend, whose
    /// sine and cosine are constants.
    #[inline(never)]
    fn segments_drawable(&self, center: Point, bounds: Rectangle) -> bool {
        if !HAS_MATH_BACKEND {
            return false;
        }
        let radius = self.style.arc_style.radius;
        let (start_angle, end_angle) = self.get_angle_range();
        // False for NaN and infinities as well.
        let angle_ok = |a: f32| a.abs() <= MAX_SEGMENT_ANGLE;
        if !drawable_center(center)
            || radius > MAX_SEGMENT_RADIUS
            || bounds.size.width > MAX_BAND_WIDTH
            || !angle_ok(start_angle)
            || !angle_ok(end_angle)
        {
            return false;
        }
        let mut total = 0u32;
        for index in 0..=self.style.threshold_zones.len() {
            if let Some(stroke) = self.arc_stroke(index) {
                // A chord is at most the diameter and at most the arc length;
                // the end points are truncated to whole pixels.
                // `(width + 1) * chord` is above the limit exactly if `width`
                // is not below the limit divided by `chord`.
                let chord = (radius as f32 * stroke.step.abs().to_radians().min(2.0)) as u32 + 3;
                if !stroke.step.is_finite()
                    || stroke.step.abs() > MAX_SEGMENT_STEP
                    || stroke.width >= MAX_STROKE_PRODUCT / chord
                {
                    return false;
                }
                total = total.saturating_add(stroke.segments);
            }
        }
        total <= MAX_ARC_SEGMENTS
    }

    /// Draw the arcs as the thick line segments of 0.4.0, written as runs.
    ///
    /// The target's rows are taken in bands of [`BAND_ROWS`]. For each band
    /// the part of every segment that reaches it is rasterised as
    /// embedded-graphics does (see [`ThickLine`]), in the original order,
    /// into a [`BandCache`], which keeps the last colour of each pixel and
    /// writes the band as `fill_solid` and `fill_contiguous` runs. The
    /// pixels are therefore those of the `Line`s, whatever the geometry, and
    /// none goes through `draw_iter`.
    #[inline(never)]
    fn draw_arc_segments<D>(&self, center: Point, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // Taken here rather than passed in, so that the caller's frame does
        // not hold a copy. Not empty: checked by `draw_arcs`.
        let bounds = target.bounding_box();
        let radius = self.style.arc_style.radius;
        let strokes = self.style.threshold_zones.len();
        // Columns and rows of the target, inclusive. The width is at most
        // `MAX_BAND_WIDTH` here.
        let columns = (
            bounds.top_left.x,
            bounds
                .top_left
                .x
                .saturating_add(bounds.size.width as i32 - 1),
        );
        let y_lo = bounds.top_left.y;
        let y_hi = y_lo.saturating_add((bounds.size.height - 1).min(i32::MAX as u32) as i32);

        // The rows the arcs can reach, from the gauge's geometry alone so
        // that the bands do not depend on where the target cuts the gauge.
        // No overflow: the centre is within a quarter of the `i32` range and
        // radius and widths are limited by `segments_drawable`.
        let width = self
            .style
            .arc_style
            .background_width
            .max(self.style.arc_style.value_width) as i32;
        // A local of its own: inside `ArcPoints` the compiler builds it twice
        // and copies it.
        let mut offsets = [ArcPoints::EMPTY; MAX_ARC_POINTS];
        let mut points = ArcPoints {
            center,
            radius,
            offsets: &mut offsets,
        };
        let (mut first, mut last);
        if ACCURATE_TRIG {
            let reach = (radius + radius / 16) as i32 + width + 4;
            first = center.y - reach;
            last = center.y + reach;
        } else {
            // The backend's sine and cosine may leave the circle: take the
            // rows from the end points themselves.
            first = i32::MAX;
            last = i32::MIN;
            let mut slot = 0;
            for index in 0..=strokes {
                if let Some(stroke) = self.arc_stroke(index) {
                    for k in 0..=stroke.segments {
                        let y = points.get(&stroke, k, slot).y;
                        first = first.min(y - width - 2);
                        last = last.max(y + width + 2);
                        slot += 1;
                    }
                }
            }
        }
        if first > last || last < y_lo || first > y_hi {
            return Ok(());
        }
        // Skip the bands above the target.
        if first < y_lo {
            // In `u32`, which holds the distance between any two rows: a
            // 64-bit division is a kilobyte of code on a Cortex-M0.
            let rows = BAND_ROWS as u32;
            first = first.wrapping_add((y_lo.wrapping_sub(first) as u32 / rows * rows) as i32);
        }
        let last = last.min(y_hi);

        let mut cache = BandCache::new();
        let mut top = first;
        while top <= last {
            let band = ArcBandRows {
                top,
                rows: (
                    top.max(y_lo),
                    top.saturating_add(BAND_ROWS as i32 - 1).min(last),
                ),
                columns,
            };
            let mut slot = 0;
            for index in 0..=strokes {
                self.arc_stroke_band(index, &band, (&mut points, &mut slot), &mut cache, target)?;
            }
            // Runs on the band's last row are kept back, to grow into the
            // next band where its first rows repeat them.
            cache
                .flush_band(band.origin(), &self.palette(), target)
                .map_err(|_| ChartError::RenderingError)?;
            let Some(next) = top.checked_add(BAND_ROWS as i32) else {
                break;
            };
            top = next;
        }
        cache
            .finish(&self.palette(), target)
            .map_err(|_| ChartError::RenderingError)
    }

    /// Put the pixels of stroke `index` that fall into `band` into `cache`.
    ///
    /// `slot` is the place of the stroke's first point in `points`; it is
    /// moved on to the next stroke's.
    ///
    /// Inlined into [`Self::draw_arc_segments`]: as a frame of its own it
    /// would sit with its saved registers and arguments between the band
    /// cache and the rasteriser, at the deepest point of the gauge's stack.
    #[inline(always)]
    fn arc_stroke_band<D>(
        &self,
        index: usize,
        band: &ArcBandRows,
        (points, slot): (&mut ArcPoints, &mut u32),
        cache: &mut BandCache,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let Some(mut stroke) = self.arc_stroke(index) else {
            return Ok(());
        };
        // Places of the stroke's first and last point. Merging the segments
        // below changes the last point's number, not its place.
        let first_slot = *slot;
        let last_slot = first_slot + stroke.segments;
        *slot = last_slot + 1;
        if stroke.width == 0 {
            return Ok(());
        }
        let ArcPoints { center, radius, .. } = *points;
        // On a small ring a zone about a pixel long has several segments, each
        // shorter than a pixel: draw it as one, for `across_the_ring` to turn.
        if !stroke.background && radius < 24 && (2..=20).contains(&stroke.segments) {
            let a = points.get(&stroke, 0, first_slot);
            let b = points.get(&stroke, stroke.segments, last_slot);
            if a == b || across_the_ring(center, a, b) != b {
                stroke.step *= stroke.segments as f32;
                stroke.segments = 1;
            }
        }
        let segment_margin = stroke_reach(stroke.width);
        // Segments are skipped a group at a time where the trigonometry is
        // good enough to bound a group by its two ends: the arc between them
        // bulges by less than radius / 16 over at most 30 degrees.
        let group = stroke.group();
        let group_margin = segment_margin + 2 + (radius / 16) as i32;

        let mut mask = [0u32; BAND_ROWS];
        let mut i = 0;
        let mut a = points.get(&stroke, 0, first_slot);
        while i < stroke.segments {
            let j = (i + group).min(stroke.segments);
            let last = j == stroke.segments;
            let mut b = points.get(&stroke, j, if last { last_slot } else { first_slot + j });
            if stroke.segments == 1 {
                b = across_the_ring(center, a, b);
            }
            if j - i == 1 || band.reached(a, b, group_margin) {
                let mut p = a;
                for k in i + 1..=j {
                    let q = if k == j {
                        b
                    } else {
                        points.get(&stroke, k, first_slot + k)
                    };
                    if band.reached(p, q, segment_margin) {
                        self.arc_segment_band(
                            (p, q),
                            stroke.width,
                            index as u8,
                            band,
                            (&mut mask, &mut *cache),
                            target,
                        )?;
                    }
                    p = q;
                }
            }
            a = b;
            i = j;
        }
        Ok(())
    }

    /// Put the pixels of the thick line `p`-`q` that fall into `band` into
    /// `cache`.
    ///
    /// embedded-graphics hands out a thick line's pixels in an order that
    /// leaves gaps in a row until the line is complete. They are collected
    /// in `mask` (all zero on entry and on return), [`MASK_COLUMNS`] columns
    /// wide, and reach the cache as whole runs, which keeps its rows short.
    /// A line wider than the mask is rasterised once per [`MASK_COLUMNS`]
    /// columns it covers.
    #[inline]
    fn arc_segment_band<D>(
        &self,
        (p, q): (Point, Point),
        width: u32,
        index: u8,
        band: &ArcBandRows,
        (mask, cache): (&mut [u32; BAND_ROWS], &mut BandCache),
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let width = stroke_width(width, p, q);
        // The cache column where the line's pixels are expected to start.
        // Not relied on: a pass reports pixels on either side of its columns.
        let start = (p.x.min(q.x) - (width as i32 + 1) / 2 - 1).max(band.columns.0);
        let start = (start.wrapping_sub(band.columns.0) as u32).min(MAX_BAND_WIDTH) as i32;
        let mut left = start;
        let mut before = false;
        loop {
            let (lower, higher) = segment_mask((p, q), width, band, left, mask);
            self.mask_to_cache(left, index, band, (mask, &mut *cache), target)?;
            // The columns from the start rightwards first, then leftwards.
            if left == start {
                before = lower;
            }
            if left >= start && higher {
                left += MASK_COLUMNS as i32;
            } else if left >= start && before {
                left = start - MASK_COLUMNS as i32;
            } else if left < start && lower {
                left -= MASK_COLUMNS as i32;
            } else {
                return Ok(());
            }
        }
    }

    /// Move the row runs of `mask`, whose bit 0 is cache column `left`,
    /// into `cache` with colour index `index`, leaving `mask` all zero.
    ///
    /// Not inlined: it runs between two rasterisations, so its frame does
    /// not add to the stack under [`segment_mask`].
    #[inline(never)]
    fn mask_to_cache<D>(
        &self,
        left: i32,
        index: u8,
        band: &ArcBandRows,
        (mask, cache): (&mut [u32; BAND_ROWS], &mut BandCache),
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        for (row, bits) in mask.iter_mut().enumerate() {
            while let Some((from, len)) = take_run(bits) {
                // A pass left of the start only sets bits at or after
                // column 0 of the cache.
                let column = (left + from as i32) as u32;
                cache
                    .set(
                        row,
                        (column, column + len - 1),
                        index,
                        band.origin(),
                        &self.palette(),
                        target,
                    )
                    .map_err(|_| ChartError::RenderingError)?;
            }
        }
        Ok(())
    }

    /// Draw the background arc and the threshold zones as the exact ring, in
    /// horizontal spans: the drawing for gauges outside
    /// [`Self::segments_drawable`].
    ///
    /// Walks the rows of the gauge's annulus once. A pixel belongs to an arc
    /// when its centre lies `radius - width / 2` to `radius + width / 2` from
    /// the gauge's centre (an integer test on squared distances) and its
    /// direction lies between the arc's start and end edges, which is decided
    /// with integer cross products against edge vectors computed once per arc;
    /// no trigonometry or square root runs per pixel. Zones are drawn over the
    /// background and a later zone over an earlier one, as when each arc was
    /// drawn over the previous one. A run of one colour in a row is one
    /// [`DrawTarget::fill_solid`] call of height 1.
    #[inline(never)]
    fn draw_arcs_ring<D>(&self, center: Point, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let (start_angle, end_angle) = self.get_angle_range();
        let radius = self.style.arc_style.radius;

        // Index 0 is the background; zones follow in drawing order.
        let mut bands: Vec<ArcBand<C>, 9> = Vec::new();
        // The background arc spans the gauge's range in either direction.
        if let Some(band) = ArcBand::new(
            start_angle.min(end_angle),
            start_angle.max(end_angle),
            radius,
            self.style.arc_style.background_width,
            self.style.arc_style.background_color,
        ) {
            let _ = bands.push(band);
        }
        for zone in &self.style.threshold_zones {
            let Some((zone_start_angle, zone_end_angle)) = self.zone_angles(zone) else {
                continue;
            };
            if let Some(band) = ArcBand::new(
                zone_start_angle,
                zone_end_angle,
                radius,
                self.style.arc_style.value_width,
                zone.color,
            ) {
                // At most 8 zones plus the background: always fits.
                let _ = bands.push(band);
            }
        }
        // Squared distances, at most `MAX_RING_RADIUS` squared: in `u32`,
        // so that the square roots below divide in 32 bits.
        let Some(outer) = bands.iter().map(|b| b.outer).max() else {
            return Ok(());
        };
        let inner = bands.iter().map(|b| b.inner).min().unwrap_or(0);

        let bands = bands.as_slice();
        let (cx, cy) = (center.x as i64, center.y as i64);
        let bounds = target.bounding_box();
        let x_lo = bounds.top_left.x as i64;
        let y_lo = bounds.top_left.y as i64;
        let x_hi = x_lo + bounds.size.width as i64 - 1;
        let y_hi = y_lo + bounds.size.height as i64 - 1;
        // The largest radius any arc reaches, in whole pixels.
        let reach = isqrt_u32(outer) as i64;

        for y in (cy - reach).max(y_lo)..=(cy + reach).min(y_hi) {
            let dy = y - cy;
            // `|dy| <= reach`, so the square is at most `outer`.
            let dy2 = (dy * dy) as u32;
            if dy2 > outer {
                continue;
            }
            // Largest |dx| with dx² + dy² <= outer.
            let outer_half = isqrt_u32(outer - dy2) as i64;
            let mut from = (cx - outer_half).max(x_lo);
            if dy2 < inner {
                // Largest |dx| with dx² + dy² < inner: the hole between the
                // left and the right part of the row.
                let hole_half = isqrt_u32(inner - 1 - dy2) as i64;
                let left = (from, (cx - hole_half - 1).min(x_hi));
                self.fill_row_part(bands, (cx, dy), y, left, target)?;
                from = (cx + hole_half + 1).max(x_lo);
            }
            let right = (from, (cx + outer_half).min(x_hi));
            self.fill_row_part(bands, (cx, dy), y, right, target)?;
        }
        Ok(())
    }

    /// Fill pixels `x_start..=x_end` of row `y` (`dy` rows from the centre
    /// row; `cx` is the centre column) with the topmost band covering each
    /// pixel, one `fill_solid` per run of one colour.
    fn fill_row_part<D>(
        &self,
        bands: &[ArcBand<C>],
        (cx, dy): (i64, i64),
        y: i64,
        (x_start, x_end): (i64, i64),
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // The row part is inside the largest ring, so squares fit in `u32`.
        let dy2 = (dy as i32 * dy as i32) as u32;
        let mut run: Option<C> = None;
        let mut run_x = x_start;
        for x in x_start..=x_end + 1 {
            let color = if x > x_end {
                None
            } else {
                let dx = x - cx;
                let d2 = (dx as i32 * dx as i32) as u32 + dy2;
                bands
                    .iter()
                    .rev()
                    .find(|b| b.contains(dx, dy, d2))
                    .map(|b| b.color)
            };
            if color != run {
                if let Some(c) = run {
                    let area = Rectangle::new(
                        Point::new(run_x as i32, y as i32),
                        Size::new((x - run_x) as u32, 1),
                    );
                    target
                        .fill_solid(&area, c)
                        .map_err(|_| ChartError::RenderingError)?;
                }
                run = color;
                run_x = x;
            }
        }
        Ok(())
    }

    /// Draw the needle: one thick line, plus two for the arrow head of the
    /// `Arrow` and `Pointer` shapes, all in the needle colour.
    #[inline(never)]
    fn draw_needle<D>(&self, center: Point, value: f32, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if !drawable_center(center) {
            return Ok(());
        }
        let (strokes, count) = self.needle_strokes(center, value);
        self.draw_needle_strokes(&strokes[..count], target)
    }

    /// The needle's thick lines (start, end, stroke width) and how many of
    /// the three there are. `center` is drawable.
    fn needle_strokes(&self, center: Point, value: f32) -> ([(Point, Point, u32); 3], usize) {
        let angle = self.value_to_angle(value);
        let angle_rad = angle.to_radians();
        let needle_length = ((self.style.arc_style.radius as f32 * self.style.needle_style.length)
            as u32)
            .min(MAX_NEEDLE_LENGTH);
        let (needle_dx, needle_dy) = polar(needle_length as f32, angle_rad);
        let needle_end_x = center.x + needle_dx as i32;
        let needle_end_y = center.y + needle_dy as i32;

        let needle_end = Point::new(needle_end_x, needle_end_y);
        let width = self.style.needle_style.width;
        let mut strokes = [(center, needle_end, stroke_width(width, center, needle_end)); 3];
        let mut count = 1;

        if matches!(
            self.style.needle_style.shape,
            NeedleShape::Arrow | NeedleShape::Pointer
        ) {
            const ARROW_LENGTH: f32 = 8.0;
            for (stroke, arrow_angle) in strokes[1..].iter_mut().zip([0.5, -0.5]) {
                let (dx, dy) = polar(ARROW_LENGTH, angle_rad + arrow_angle);
                let end = needle_end - Point::new(dx as i32, dy as i32);
                *stroke = (needle_end, end, stroke_width(width, needle_end, end));
            }
            count = 3;
        }
        (strokes, count)
    }

    /// Draw the thick lines `strokes` (start, end, stroke width) in the
    /// needle colour.
    ///
    /// The lines have one colour, so only the union of their pixels matters,
    /// not the order. The target's rows are taken in bands of [`BAND_ROWS`]
    /// as for the arcs: each line that reaches a band is rasterised by a
    /// [`ThickLine`] into a bit mask of [`MASK_COLUMNS`] columns (48 bytes),
    /// as often as the band needs columns, and the mask's row runs go to a
    /// [`RowRects`], which writes a run with the same columns on consecutive
    /// rows as one rectangle. A needle longer than [`MAX_NEEDLE_MASK_EXTENT`]
    /// in either direction, which would be rasterised too often, is drawn
    /// through a [`SpanTarget`] instead, with the same pixels.
    #[inline(never)]
    fn draw_needle_strokes<D>(
        &self,
        strokes: &[(Point, Point, u32)],
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let color = self.style.needle_style.color;
        let bounds = target.bounding_box();
        if bounds.size.width == 0 || bounds.size.height == 0 {
            return Ok(());
        }
        // A thick line stays within its width of the line through its ends.
        // No overflow: the strokes start near a drawable centre and are at
        // most `MAX_NEEDLE_LENGTH` long, their widths limited by
        // `stroke_width`.
        let margin = strokes.iter().map(|s| s.2).max().unwrap_or(0) as i32 + 2;
        let (mut x_min, mut x_max, mut y_min, mut y_max) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for &(p, q, _) in strokes {
            x_min = x_min.min(p.x.min(q.x) - margin);
            x_max = x_max.max(p.x.max(q.x) + margin);
            y_min = y_min.min(p.y.min(q.y) - margin);
            y_max = y_max.max(p.y.max(q.y) + margin);
        }
        if i64::from(x_max) - i64::from(x_min) > MAX_NEEDLE_MASK_EXTENT
            || i64::from(y_max) - i64::from(y_min) > MAX_NEEDLE_MASK_EXTENT
            || bounds.size.width > MAX_BAND_WIDTH
        {
            return Self::draw_needle_spans(strokes, color, target);
        }

        let columns = (
            bounds.top_left.x,
            bounds
                .top_left
                .x
                .saturating_add(bounds.size.width as i32 - 1),
        );
        let y_lo = bounds.top_left.y;
        let y_hi = y_lo.saturating_add((bounds.size.height - 1).min(i32::MAX as u32) as i32);
        if y_max < y_lo || y_min > y_hi || x_max < columns.0 || x_min > columns.1 {
            return Ok(());
        }
        let last = y_max.min(y_hi);
        let mut rects = RowRects::new(color);
        let mut mask = [0u32; BAND_ROWS];
        let mut top = y_min.max(y_lo);
        while top <= last {
            let band = ArcBandRows {
                top,
                rows: (top, top.saturating_add(BAND_ROWS as i32 - 1).min(last)),
                columns,
            };
            self.needle_band(strokes, margin, &band, &mut mask, &mut rects, target)?;
            let Some(next) = top.checked_add(BAND_ROWS as i32) else {
                break;
            };
            top = next;
        }
        rects.finish(target).map_err(|_| ChartError::RenderingError)
    }

    /// Draw the thick lines `strokes` in `color` through a [`SpanTarget`]:
    /// the needles [`Self::draw_needle_strokes`] does not rasterise into a
    /// mask. Not inlined, so that the span target and the styled lines take
    /// no room in the frame of the mask path.
    #[inline(never)]
    fn draw_needle_spans<D>(
        strokes: &[(Point, Point, u32)],
        color: C,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let mut spans = SpanTarget::new(target);
        for &(p, q, width) in strokes {
            let mut line = ThickLine::new(p, q, width);
            while let Some(mut parallel) = line.parallel() {
                spans
                    .draw_iter(core::iter::from_fn(|| {
                        line.pixel(&mut parallel).map(|at| Pixel(at, color))
                    }))
                    .map_err(|_| ChartError::RenderingError)?;
            }
        }
        spans.finish().map_err(|_| ChartError::RenderingError)
    }

    /// Hand the pixels of `strokes` that fall into `band` to `rects` as row
    /// runs. `mask` is all zero on entry and on return.
    fn needle_band<D>(
        &self,
        strokes: &[(Point, Point, u32)],
        margin: i32,
        band: &ArcBandRows,
        mask: &mut [u32; BAND_ROWS],
        rects: &mut RowRects<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // The column where the band's pixels are expected to start: the
        // lowest column of the lines through the strokes' ends on the band's
        // rows. Not relied on: a pass reports pixels on either side of its
        // columns.
        let mut guess = i64::MAX;
        for &(p, q, _) in strokes {
            let (a, b) = if p.y <= q.y { (p, q) } else { (q, p) };
            let from = i64::from(a.y).max(i64::from(band.rows.0 - margin));
            let to = i64::from(b.y).min(i64::from(band.rows.1 + margin));
            if from > to {
                continue;
            }
            // In `i32`: the strokes span at most `MAX_NEEDLE_MASK_EXTENT`
            // either way here, and `y` lies between their ends.
            let x_at = |y: i64| {
                let dy = b.y - a.y;
                if dy == 0 {
                    i64::from(a.x.min(b.x))
                } else {
                    i64::from(a.x + (b.x - a.x) * (y as i32 - a.y) / dy)
                }
            };
            guess = guess.min(x_at(from)).min(x_at(to));
        }
        if guess == i64::MAX {
            return Ok(());
        }
        let start = (guess - i64::from(margin) - i64::from(band.columns.0))
            .clamp(0, i64::from(MAX_BAND_WIDTH)) as i32;
        let mut left = start;
        let mut before = false;
        loop {
            let (mut lower, mut higher) = (false, false);
            for &(p, q, width) in strokes {
                if width > 0 && band.reached(p, q, margin) {
                    let (l, h) = segment_mask((p, q), width, band, left, mask);
                    lower |= l;
                    higher |= h;
                }
            }
            for (row, bits) in mask.iter_mut().enumerate() {
                while let Some((from, len)) = take_run(bits) {
                    // Inside the target's columns, which fit in `i32`.
                    let x = band.columns.0 + left + from as i32;
                    rects
                        .push(x, len, band.top + row as i32, target)
                        .map_err(|_| ChartError::RenderingError)?;
                }
            }
            // The columns from the start rightwards first, then leftwards.
            if left == start {
                before = lower;
            }
            if left >= start && higher {
                left += MASK_COLUMNS as i32;
            } else if left >= start && before {
                left = start - MASK_COLUMNS as i32;
            } else if left < start && lower {
                left -= MASK_COLUMNS as i32;
            } else {
                return Ok(());
            }
        }
    }

    /// Draw the center hub.
    ///
    /// It covers the pixels of a filled embedded-graphics `Circle`, written
    /// as one rectangle per row width, each across both halves. They
    /// overlap in one colour.
    #[inline(never)]
    fn draw_center_hub<D>(&self, center: Point, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if self.style.center_style.visible && drawable_center(center) {
            // The pixels of an embedded-graphics `Circle`: those whose doubled
            // offset from the centre has a square below `limit`.
            let radius = self.style.center_style.radius.min(MAX_HUB_RADIUS) as i32;
            let limit = 4 * radius * radius - if radius <= 2 { radius } else { 0 };
            let inside =
                |half: i32, rows: i32| (2 * half - 1).pow(2) + (2 * rows - 1).pow(2) < limit;
            // One rectangle per width, the widest first: half the columns
            // and half the rows it covers.
            let (mut half, mut rows) = (radius, 0);
            while half > 0 {
                let before = rows;
                while rows < radius && inside(half, rows + 1) {
                    rows += 1;
                }
                if rows > before {
                    target
                        .fill_solid(
                            &Rectangle::new(
                                center - Point::new(half, rows),
                                Size::new(2 * half as u32, 2 * rows as u32),
                            ),
                            self.style.center_style.color,
                        )
                        .map_err(|_| ChartError::RenderingError)?;
                }
                half -= 1;
            }
        }
        Ok(())
    }
}

impl<C: PixelColor> Default for GaugeChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor> Chart<C> for GaugeChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Data = crate::data::series::StaticDataSeries<crate::data::point::Point2D, 1>;
    type Config = ChartConfig<C>;

    fn draw<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if let Some(bg_color) = config.background_color {
            draw_background(viewport, bg_color, target)?;
        }

        // The centre of the viewport inside the margins, in i64 and clamped:
        // the viewport may sit at the i32 limits and a margin is any u32.
        let margins = &config.margins;
        let middle = |origin: i32, size: u32, before: u32, after: u32| {
            let inner = (size as i64 - before as i64 - after as i64).max(0);
            (origin as i64 + before as i64 + inner / 2).clamp(i32::MIN as i64, i32::MAX as i64)
                as i32
        };
        let center = Point::new(
            middle(
                viewport.top_left.x,
                viewport.size.width,
                margins.left,
                margins.right,
            ),
            middle(
                viewport.top_left.y,
                viewport.size.height,
                margins.top,
                margins.bottom,
            ),
        );

        let current_value = if let Some(point) = data.iter().next() {
            point.y()
        } else {
            0.0
        };

        // The arcs, the needle and the hub are each written as rectangles
        // (`fill_solid`, and `fill_contiguous` where arc colours touch), in
        // this order, each over the one before.
        self.draw_arcs(center, target)?;
        // NaN has no place on the dial: under `fixed-point` it would point to
        // the middle, and elsewhere a wide needle would show around the hub.
        if !current_value.is_nan() {
            self.draw_needle(center, current_value, target)?;
        }
        self.draw_center_hub(center, target)?;

        Ok(())
    }
}

impl<C: PixelColor> Default for GaugeChartStyle<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        let mut threshold_zones = Vec::new();
        let _ = threshold_zones.push(ThresholdZone {
            start: 0.0,
            end: 30.0,
            color: embedded_graphics::pixelcolor::Rgb565::GREEN.into(),
            label: None,
        });
        let _ = threshold_zones.push(ThresholdZone {
            start: 30.0,
            end: 70.0,
            color: embedded_graphics::pixelcolor::Rgb565::YELLOW.into(),
            label: None,
        });
        let _ = threshold_zones.push(ThresholdZone {
            start: 70.0,
            end: 100.0,
            color: embedded_graphics::pixelcolor::Rgb565::RED.into(),
            label: None,
        });

        Self {
            arc_style: ArcStyle {
                background_color: embedded_graphics::pixelcolor::Rgb565::CSS_GRAY.into(),
                background_width: 8,
                value_color: None,
                value_width: 8,
                radius: 80,
            },
            needle_style: NeedleStyle {
                shape: NeedleShape::Arrow,
                color: embedded_graphics::pixelcolor::Rgb565::BLACK.into(),
                length: 0.8,
                width: 2,
                animated: true,
            },
            threshold_zones,
            center_style: CenterStyle {
                color: embedded_graphics::pixelcolor::Rgb565::BLACK.into(),
                radius: 5,
                visible: true,
            },
            tick_style: Some(TickStyle {
                major_color: embedded_graphics::pixelcolor::Rgb565::BLACK.into(),
                minor_color: embedded_graphics::pixelcolor::Rgb565::CSS_GRAY.into(),
                major_length: 10,
                minor_length: 5,
                major_width: 2,
                minor_width: 1,
                major_count: 10,
                minor_count: 5,
            }),
            value_display: Some(ValueDisplayStyle {
                color: embedded_graphics::pixelcolor::Rgb565::BLACK.into(),
                font_size: 12,
                position: ValueDisplayPosition::Below,
                format: ValueFormat::Integer,
                show_units: false,
                units: None,
            }),
        }
    }
}

/// Builder for gauge charts
#[derive(Debug)]
pub struct GaugeChartBuilder<C: PixelColor> {
    style: GaugeChartStyle<C>,
    config: ChartConfig<C>,
    gauge_type: GaugeType,
    value_range: ValueRange,
}

impl<C: PixelColor> GaugeChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new gauge chart builder
    pub fn new() -> Self {
        Self {
            style: GaugeChartStyle::default(),
            config: ChartConfig::default(),
            gauge_type: GaugeType::Semicircle,
            value_range: ValueRange {
                min: 0.0,
                max: 100.0,
            },
        }
    }

    /// Set the gauge type
    pub fn gauge_type(mut self, gauge_type: GaugeType) -> Self {
        self.gauge_type = gauge_type;
        self
    }

    /// Set the value range: `min` is shown where the gauge's arc starts, `max`
    /// where it ends, and the values between them proportionally. A value
    /// outside the range is shown at the nearer end. The default is 0 to 100.
    ///
    /// `min` may be greater than `max`. The dial then runs backwards: `min` is
    /// still at the start and `max` at the end, a value above `min` is shown at
    /// the start and one below `max` at the end. Threshold zones are placed by
    /// the same mapping, and on the preset gauge types a zone is drawn only if
    /// its `start` comes before its `end` on the dial. In a reversed range give
    /// the larger value as `start`; the default zones, which ascend from 0 to
    /// 100, are not drawn.
    ///
    /// [`build`](Self::build) returns [`ChartError::InvalidConfiguration`] if
    /// `min` or `max` is NaN or infinite, if the two are equal, or if they are
    /// so far apart that `max - min` overflows an `f32` (as in
    /// `f32::MIN..f32::MAX`), in either order.
    pub fn value_range(mut self, min: f32, max: f32) -> Self {
        self.value_range = ValueRange { min, max };
        self
    }

    /// Set the arc radius, in pixels. The default is 80.
    ///
    /// The radius is used as it is, not fitted to the viewport: a gauge that is
    /// larger than its viewport draws outside it.
    pub fn radius(mut self, radius: u32) -> Self {
        self.style.arc_style.radius = radius;
        self
    }

    /// Set the needle style.
    ///
    /// `length` is a fraction of the radius and is clamped to 0.0 to 1.0. A NaN length
    /// draws the same as 0, where the head of an [`NeedleShape::Arrow`] can still show
    /// around the hub. A needle is at most 16384 pixels long, and a very long one is
    /// drawn thinner than `width`, or not at all beyond about 11,500 pixels.
    pub fn needle_style(mut self, shape: NeedleShape, color: C, length: f32, width: u32) -> Self {
        self.style.needle_style = NeedleStyle {
            shape,
            color,
            length: length.clamp(0.0, 1.0),
            width,
            animated: self.style.needle_style.animated,
        };
        self
    }

    /// Remove all threshold zones added so far, including the three default
    /// zones.
    ///
    /// Zones added afterwards with
    /// [`add_threshold_zone`](Self::add_threshold_zone) are kept. With no
    /// zones the gauge shows its background arc, needle and hub.
    pub fn clear_threshold_zones(mut self) -> Self {
        self.style.threshold_zones.clear();
        self
    }

    /// Add a threshold zone: an arc in `color` from the value `start` to the value
    /// `end`. Zones are drawn over the background arc, a later one over an earlier one.
    ///
    /// A zone whose `start` or `end` is NaN is not drawn. It still counts towards
    /// the 8 zones.
    ///
    /// The gauge holds at most 8 zones, **including the three default zones**: green
    /// from 0 to 30, yellow from 30 to 70 and red from 70 to 100. A further zone is
    /// ignored without an error, so only five can be added to the defaults. Call
    /// [`clear_threshold_zones`](Self::clear_threshold_zones) first to remove the
    /// defaults and have all 8.
    ///
    /// The default zones keep these values whatever
    /// [`value_range`](Self::value_range) is: in a range of 0 to 200 they cover the
    /// first half of the dial.
    ///
    /// A zone whose `start` is above its `end`, or equal to it, draws nothing. In a
    /// reversed value range the order is the other way round (see
    /// [`value_range`](Self::value_range)). A [`GaugeType::Custom`] gauge whose
    /// `start_angle` is greater than its `end_angle` draws no zones at all.
    pub fn add_threshold_zone(mut self, start: f32, end: f32, color: C) -> Self {
        if self.style.threshold_zones.len() < 8 {
            let _ = self.style.threshold_zones.push(ThresholdZone {
                start,
                end,
                color,
                label: None,
            });
        }
        self
    }

    /// Set the chart title, replacing an earlier one.
    ///
    /// The title holds at most 64 bytes of UTF-8. A longer one is cut to its
    /// longest prefix of at most 64 bytes that ends between two characters.
    ///
    /// The gauge stores the title in its [`ChartConfig`] but does not draw
    /// it.
    pub fn with_title(mut self, title: &str) -> Self {
        self.config.title = Some(shortened_title(title));
        self
    }

    /// Build the gauge chart
    ///
    /// # Errors
    ///
    /// [`ChartError::InvalidConfiguration`] if the value range or its span is
    /// not finite, or the range is empty (see
    /// [`value_range`](Self::value_range)).
    // Inlined so that a caller with a constant range keeps no second copy
    // of the chart on its stack: the check then compiles away.
    #[inline(always)]
    pub fn build(self) -> ChartResult<GaugeChart<C>> {
        check_value_range(self.value_range)?;
        Ok(GaugeChart {
            style: self.style,
            config: self.config,
            gauge_type: self.gauge_type,
            value_range: self.value_range,
        })
    }
}

impl<C: PixelColor> ChartBuilder<C> for GaugeChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Chart = GaugeChart<C>;
    type Error = ChartError;

    #[inline(always)]
    fn build(self) -> Result<Self::Chart, Self::Error> {
        check_value_range(self.value_range)?;
        Ok(GaugeChart {
            style: self.style,
            config: self.config,
            gauge_type: self.gauge_type,
            value_range: self.value_range,
        })
    }
}

impl<C: PixelColor> Default for GaugeChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a zone has a bound that is not a number, and so is not drawn.
/// Clamping such a bound's angle to the arc would turn it into the arc's start.
fn has_nan_bound<C: PixelColor>(zone: &ThresholdZone<C>) -> bool {
    zone.start.is_nan() || zone.end.is_nan()
}

/// Rejects a value range that is empty, or whose span is not finite: the
/// check behind both `build` functions.
fn check_value_range(ValueRange { min, max }: ValueRange) -> ChartResult<()> {
    if !(max - min).is_finite() || min == max {
        return Err(ChartError::InvalidConfiguration);
    }
    Ok(())
}

/// The longest prefix of `title` that fits the title buffer and ends at a
/// character boundary.
fn shortened_title(title: &str) -> heapless::String<64> {
    let mut shortened = heapless::String::new();
    for c in title.chars() {
        // Fails, leaving the string as it was, when `c` does not fit.
        if shortened.push(c).is_err() {
            break;
        }
    }
    shortened
}

/// Largest radius whose arcs are drawn as line segments (2^14): keeps the
/// fixed-point backends' products in range.
const MAX_SEGMENT_RADIUS: u32 = 1 << 14;

/// Largest start or end angle, in degrees, whose arcs are drawn as line
/// segments (100 turns).
const MAX_SEGMENT_ANGLE: f32 = 36_000.0;

/// Largest angle, in degrees, that one line segment of an arc spans: the
/// background's 60 segments reach it at a sweep of 1800 degrees.
const MAX_SEGMENT_STEP: f32 = 30.0;

/// Most line segments of one gauge: the background's 60 and eight zones of
/// a whole turn each.
const MAX_ARC_SEGMENTS: u32 = 60 + 8 * 120;

/// Arc end points an [`ArcPoints`] keeps on a ring of radius 127 or less, 2
/// bytes each; half as many, of 4 bytes, on a larger one. The default gauge has
/// 124 (61 of the background and 63 of its three zones).
const MAX_ARC_POINTS: usize = 256;

/// Columns of the mask that collects one line segment's pixels.
const MASK_COLUMNS: u32 = 32;

/// Largest height or width, in pixels, of the box around the needle's
/// strokes (grown by their width) that is drawn through the band mask.
const MAX_NEEDLE_MASK_EXTENT: i64 = 32 * BAND_ROWS as i64;

/// Largest `(width + 1) * length` of a thick `Line`: embedded-graphics squares
/// twice that product in `i32` (see [`stroke_width`]).
const MAX_STROKE_PRODUCT: u32 = 23_170;

/// Whether a math backend is enabled. Without one the sine and cosine of
/// [`crate::math::Math`] are the constants 0 and 1.
const HAS_MATH_BACKEND: bool = cfg!(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
));

/// Whether the active backend's sine and cosine stay within 1/128 of the
/// true values, so that points computed with them lie on the circle to
/// within `radius / 64` pixels. Not so for the `fixed-point` and
/// `cordic-math` backends.
const ACCURATE_TRIG: bool = cfg!(any(
    feature = "floating-point",
    feature = "libm-math",
    not(any(feature = "fixed-point", feature = "cordic-math"))
));

/// Fill the part of `viewport` on the target with `color`.
///
/// Not inlined, so that the rectangles take no room in the frame of
/// [`GaugeChart`]'s `draw`, which stays on the stack under the arcs.
#[inline(never)]
fn draw_background<C, D>(viewport: Rectangle, color: C, target: &mut D) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    // Only the part on the target: embedded-graphics adds a rectangle's size
    // to its corner in i32.
    if let Some(area) = clip_rect(viewport, target.bounding_box()) {
        area.into_styled(PrimitiveStyle::with_fill(color))
            .draw(target)
            .map_err(|_| ChartError::RenderingError)?;
    }
    Ok(())
}

/// One stroke of the arcs: `segments` thick lines between the points at
/// `start + k * step` degrees.
#[derive(Debug, Clone, Copy)]
struct ArcStroke {
    start: f32,
    step: f32,
    segments: u32,
    width: u32,
    /// The background arc; a zone otherwise. The two round their points
    /// differently under the fixed-point backends.
    background: bool,
}

impl ArcStroke {
    /// End point `k` (0 to `segments`) on the circle of `radius` around
    /// `center`.
    ///
    /// Not inlined: the sine and cosine would be copied to each of its
    /// callers. It runs between two rasterisations, so its frame does not
    /// add to the deepest stack.
    #[inline(never)]
    fn point(&self, center: Point, radius: u32, k: u32) -> Point {
        let (dx, dy) = arc_offset(
            radius,
            (self.start + (k as f32 * self.step)).to_radians(),
            self.background,
        );
        Point::new(center.x + dx, center.y + dy)
    }

    /// How many segments are skipped together when their two outer end
    /// points are far from a band: as many as span at most 30 degrees, and
    /// one where the trigonometry is too coarse to bound the points between.
    #[inline]
    fn group(&self) -> u32 {
        if !ACCURATE_TRIG {
            return 1;
        }
        // `step` is finite; a tiny or zero step gives the upper limit.
        ((30.0 / self.step.abs()) as u32).clamp(1, 16)
    }
}

/// The end points of a gauge's arcs, kept from band to band: each costs a
/// sine and a cosine, in software on a Cortex-M.
///
/// The points of all strokes are numbered through in drawing order (their
/// slots) and computed when first asked for. Those that find no room (see
/// [`MAX_ARC_POINTS`]), or are too far out for the type they are kept in, are
/// computed every time.
struct ArcPoints<'a> {
    center: Point,
    radius: u32,
    /// Offsets from the centre by slot, [`Self::EMPTY`] where not known: x and
    /// y as the two `i8` halves of one entry where the radius fits in `i8`, as
    /// two entries otherwise.
    offsets: &'a mut [i16; MAX_ARC_POINTS],
}

impl ArcPoints<'_> {
    /// Not the (first) entry of an offset that is kept.
    const EMPTY: i16 = i16::MIN;

    /// End point `k` of `stroke`, which is the one with number `slot`.
    ///
    /// Not inlined, as [`ArcStroke::point`].
    #[inline(never)]
    fn get(&mut self, stroke: &ArcStroke, k: u32, slot: u32) -> Point {
        let near = self.radius <= i8::MAX as u32;
        let at = if near { slot } else { slot * 2 } as usize;
        if let Some(&kept) = self.offsets.get(at) {
            if kept != Self::EMPTY {
                let (x, y) = if near {
                    let [x, y] = kept.to_le_bytes();
                    (i32::from(x as i8), i32::from(y as i8))
                } else {
                    // `at` is even here and the table's length is, too.
                    let y = self.offsets.get(at + 1).copied().unwrap_or(0);
                    (kept.into(), y.into())
                };
                return self.center + Point::new(x, y);
            }
        }
        let point = stroke.point(self.center, self.radius, k);
        let offset = point - self.center;
        // Were the first entry `EMPTY` itself, the point would be computed
        // again.
        if near {
            if let (Some(kept), Ok(x), Ok(y)) = (
                self.offsets.get_mut(at),
                i8::try_from(offset.x),
                i8::try_from(offset.y),
            ) {
                *kept = i16::from_le_bytes([x as u8, y as u8]);
            }
        } else if let (Some([kept_x, kept_y]), Ok(x), Ok(y)) = (
            self.offsets.get_mut(at..at + 2),
            i16::try_from(offset.x),
            i16::try_from(offset.y),
        ) {
            (*kept_x, *kept_y) = (x, y);
        }
        point
    }
}

/// `b`, moved where the segment `a`-`b` of a zone about a pixel long would be
/// stroked along the ring instead of across it.
///
/// Rounded to whole pixels such a segment has no length, which
/// embedded-graphics strokes as a horizontal line, or it is a step in the
/// wrong direction. It must be upright left and right of `center` and
/// horizontal above and below. Diagonal and longer segments are kept.
fn across_the_ring(center: Point, a: Point, b: Point) -> Point {
    let (step, out) = (b - a, a - center);
    if out.x.abs() > out.y.abs() {
        if step.y == 0 && step.x.abs() <= 1 {
            return Point::new(a.x, a.y + 1);
        }
    } else if step.x == 0 && step.y.abs() == 1 {
        return a;
    }
    b
}

/// The first bit and the length of the lowest run of ones in `bits`, which
/// are cleared; `None` if there are none.
#[inline]
fn take_run(bits: &mut u32) -> Option<(u32, u32)> {
    if *bits == 0 {
        return None;
    }
    let from = bits.trailing_zeros();
    // Adding the lowest one carries through its run.
    let above = bits.wrapping_add(1 << from);
    let len = above.trailing_zeros() - from;
    *bits &= above;
    Some((from, len))
}

/// The rows and columns one [`BandCache`] band covers on the target.
struct ArcBandRows {
    /// Row 0 of the band.
    top: i32,
    /// First and last row of the band on the target.
    rows: (i32, i32),
    /// First and last column of the target.
    columns: (i32, i32),
}

impl ArcBandRows {
    /// Target position of the cache's column 0, row 0.
    #[inline]
    fn origin(&self) -> Point {
        Point::new(self.columns.0, self.top)
    }

    /// Whether the box around `a` and `b`, grown by `margin`, reaches the
    /// band.
    #[inline]
    fn reached(&self, a: Point, b: Point, margin: i32) -> bool {
        a.y.min(b.y) - margin <= self.rows.1
            && a.y.max(b.y) + margin >= self.rows.0
            && a.x.min(b.x) - margin <= self.columns.1
            && a.x.max(b.x) + margin >= self.columns.0
    }
}

/// The pixels of a thick embedded-graphics `Line`, one parallel at a time.
///
/// The same integer walk as embedded-graphics' own thick-line iterator, so
/// the same pixels in the same order, with two differences: the caller sees
/// each parallel's start, so it can leave out the ones that miss a band, and
/// the line chart stays the only user of the library's iterator, which
/// compilers optimising for size otherwise stop inlining there.
struct ThickLine {
    /// Steps along the line: along its longer axis and across it.
    along: (Point, Point),
    /// Steps from parallel to parallel, likewise.
    across: (Point, Point),
    /// Larger and smaller of the line's height and width.
    delta: (i32, i32),
    /// Pixels of a full parallel.
    length: u32,
    /// Accumulated thickness, and the square it must not exceed.
    thickness: (i32, i32),
    /// Whether the left side's parallels start with a falling error.
    flip: bool,
    /// Whether the left side's extra pixels are moved to the other side of
    /// the step they belong to; the right side's are when this is not set.
    mirror: bool,
    /// The parallels left (0) and right (1) of the line.
    sides: [ThickSide; 2],
    /// The side the next parallel is on.
    next: usize,
}

/// One side of a [`ThickLine`].
#[derive(Clone, Copy)]
struct ThickSide {
    /// Start of the next parallel and the error of the walk across the line,
    /// its sign reversed on the right side.
    at: Point,
    error: i32,
    /// Error the next parallel starts with.
    start_error: i32,
}

/// One parallel of a [`ThickLine`]: its next pixel, its error and the pixels
/// left.
#[derive(Clone, Copy)]
struct Parallel {
    at: Point,
    error: i32,
    left: u32,
}

impl ThickLine {
    /// The line from `p` to `q`; `width` is limited by [`stroke_width`].
    fn new(p: Point, q: Point, width: u32) -> Self {
        let mut d = q - p;
        let length = d.x.abs().max(d.y.abs()) as u32 + 1;
        if d == Point::zero() {
            // Stroked as a horizontal line of one pixel.
            d.x = 1;
        }
        let steps = |d: Point| {
            let x = Point::new(if d.x >= 0 { 1 } else { -1 }, 0);
            let y = Point::new(0, if d.y >= 0 { 1 } else { -1 });
            if d.y.abs() >= d.x.abs() {
                (y, x)
            } else {
                (x, y)
            }
        };
        let along = steps(d);
        let across = steps(Point::new(d.y, -d.x));
        let delta = (d.x.abs().max(d.y.abs()), d.x.abs().min(d.y.abs()));
        let side = ThickSide {
            at: p,
            error: 0,
            start_error: 0,
        };
        let mut line = Self {
            along,
            across,
            delta,
            length,
            thickness: (
                delta.0 + delta.1,
                (width as i32 * 2).pow(2) * (d.x * d.x + d.y * d.y),
            ),
            flip: across.1 == -along.0,
            mirror: if across.0.x != 0 {
                across.0.x == across.1.y
            } else {
                across.0.y == -across.1.x
            },
            sides: [side; 2],
            next: 1,
        };
        // The line itself is the first parallel on the right.
        line.advance(0);
        line
    }

    /// Next parallel on `side`, and whether it is one pixel short.
    fn advance(&mut self, side: usize) -> (Point, i32, bool) {
        let (major, minor) = self.delta;
        let right = side == 1;
        let (long, short) = if right {
            (-self.across.0, -self.across.1)
        } else {
            self.across
        };
        let s = &mut self.sides[side];
        loop {
            let mut at = s.at;
            if s.error <= major - i32::from(right) {
                s.at += long;
                s.error += 2 * minor;
                return (at, s.start_error, false);
            }
            s.at += short;
            s.error -= 2 * major;
            if self.mirror != right {
                at += short - long;
            }
            if self.flip != right {
                let before = s.start_error;
                s.start_error -= 2 * minor;
                if s.start_error <= -major {
                    s.start_error += 2 * major;
                    return (at, before, true);
                }
            } else {
                s.start_error += 2 * minor;
                if s.start_error > major {
                    s.start_error -= 2 * major;
                    return (at, s.start_error, true);
                }
            }
        }
    }

    /// The next parallel, alternating between the sides.
    fn parallel(&mut self) -> Option<Parallel> {
        if self.thickness.0.pow(2) > self.thickness.1 {
            return None;
        }
        let (at, error, short) = self.advance(self.next);
        self.next ^= 1;
        self.thickness.0 += 2 * if short { self.delta.1 } else { self.delta.0 };
        Some(Parallel {
            at,
            error,
            left: self.length - u32::from(short),
        })
    }

    /// The next pixel of `parallel`.
    #[inline(always)]
    fn pixel(&self, parallel: &mut Parallel) -> Option<Point> {
        parallel.left = parallel.left.checked_sub(1)?;
        if parallel.error > self.delta.0 {
            parallel.at += self.along.1;
            parallel.error -= 2 * self.delta.0;
        }
        let at = parallel.at;
        parallel.at += self.along.0;
        parallel.error += 2 * self.delta.1;
        Some(at)
    }
}

/// Set the bits of `mask` for the pixels of the thick `line` that fall into
/// `band` and into the [`MASK_COLUMNS`] cache columns from `left`: bit `n`
/// of entry `r` is column `left + n` of the band's row `r`.
///
/// Returns whether the line has pixels in the band to the left of these
/// columns and to their right.
#[inline(never)]
fn segment_mask(
    (p, q): (Point, Point),
    width: u32,
    band: &ArcBandRows,
    left: i32,
    mask: &mut [u32; BAND_ROWS],
) -> (bool, bool) {
    let (mut lower, mut higher) = (false, false);
    let mut line = ThickLine::new(p, q, width);
    let down = q.y >= p.y;
    // Rows a parallel covers after its first, at most.
    let height = (q.y - p.y).abs() + 1;
    while let Some(mut parallel) = line.parallel() {
        // Leave out the parallels that end before the band, and stop at the
        // first pixel behind it.
        let y = parallel.at.y;
        if (down && y + height < band.rows.0) || (!down && y - height > band.rows.1) {
            continue;
        }
        while let Some(at) = line.pixel(&mut parallel) {
            if at.y < band.rows.0 || at.y > band.rows.1 {
                if (at.y > band.rows.1) == down {
                    break;
                }
            } else if at.x >= band.columns.0 && at.x <= band.columns.1 {
                // Cache columns are below `MAX_BAND_WIDTH`.
                let column = at.x.wrapping_sub(band.columns.0) - left;
                if column < 0 {
                    lower = true;
                } else if column >= MASK_COLUMNS as i32 {
                    higher = true;
                } else {
                    mask[(at.y - band.top) as usize] |= 1 << column;
                }
            }
        }
    }
    (lower, higher)
}

/// Offset of an arc end point from the centre, in whole pixels, as 0.4.0
/// computed it: the background multiplies in `f32`, the zones in the math
/// backend's [`Number`](crate::math::Number), then both truncate.
///
/// Under `integer-math` both use an `f32` product of a correctly rounded
/// sine and cosine, which is what `libm-math` gives (that backend's own
/// `Number` product was scaled by 1000 once too often and its `sin`/`cos`
/// are piecewise linear).
#[inline]
fn arc_offset(radius: u32, radians: f32, background: bool) -> (i32, i32) {
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    {
        let _ = background;
        let (sin, cos) = sin_cos_rounded(radians);
        ((radius as f32 * cos) as i32, (radius as f32 * sin) as i32)
    }

    #[cfg(not(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    )))]
    {
        // Only `I16F16` tells the two apart: elsewhere the products are the
        // same `f32` ones.
        let fixed = cfg!(all(
            feature = "fixed-point",
            not(any(feature = "floating-point", feature = "libm-math"))
        ));
        if background && fixed {
            let (cos, sin) = cos_sin(radians);
            // The radius is at most `MAX_SEGMENT_RADIUS`, exact in `I16F16`.
            let r = radius as f32;
            (
                (r * f32::from_number(cos)) as i32,
                (r * f32::from_number(sin)) as i32,
            )
        } else {
            let (dx, dy) = polar(radius as f32, radians);
            (dx as i32, dy as i32)
        }
    }
}

/// `(sin, cos)` of `radians`, each the `f32` nearest to the true value, for
/// angles up to [`MAX_SEGMENT_ANGLE`].
///
/// Computed in 64-bit fixed point, which on a Cortex-M takes a fraction of
/// the instructions of software `f64`: the angle is reduced to `[-π/4, π/4]`
/// by quarter turns and two Taylor polynomials (error below 1e-13) are
/// evaluated there. An angle below 2^-40, whose bits the fixed point does not
/// hold, is its own sine.
#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
fn sin_cos_rounded(radians: f32) -> (f32, f32) {
    /// 1 and π/2, scaled by 2^63.
    const ONE: u64 = 1 << 63;
    const FRAC_PI_2: u64 = 0xc90f_daa2_2168_c235;
    /// 1/3!, 1/5! ... 1/13! and 1/2!, 1/4! ... 1/14!, scaled by 2^63.
    const SIN: [u64; 6] = inverse_factorials(3);
    const COS: [u64; 7] = inverse_factorials(2);

    const fn inverse_factorials<const N: usize>(first: u64) -> [u64; N] {
        let mut terms = [0; N];
        let (mut factorial, mut next, mut i) = (1, 2, 0);
        while i < N {
            while next <= first + 2 * i as u64 {
                factorial *= next;
                next += 1;
            }
            terms[i] = (ONE + factorial / 2) / factorial;
            i += 1;
        }
        terms
    }

    /// `a * b / 2^64`, at most 3 too small.
    #[inline(always)]
    fn mul(a: u64, b: u64) -> u64 {
        let (a1, a0) = (a >> 32, a & 0xffff_ffff);
        let (b1, b0) = (b >> 32, b & 0xffff_ffff);
        a1 * b1 + ((a1 * b0) >> 32) + ((a0 * b1) >> 32)
    }

    /// `1 - y2 * (terms[0] - y2 * (terms[1] - ...))`, scaled by 2^63; `y2` is
    /// scaled by 2^64.
    #[inline(always)]
    fn series(y2: u64, terms: &[u64]) -> u64 {
        ONE - terms.iter().rev().fold(0, |sum, term| mul(y2, term - sum))
    }

    let x = radians.abs();
    let shift = (x.to_bits() >> 23) as i32 - (150 - 63);
    if shift < 0 {
        return (radians, 1.0);
    }
    // The nearest quarter turn; either one does for an angle halfway.
    let turns = (x * core::f32::consts::FRAC_2_PI + 0.5) as u32;
    // Whole multiples of 2 drop out of both terms, their difference is small.
    let bits = u64::from(x.to_bits() & 0x007f_ffff | 0x0080_0000);
    let y =
        (bits.wrapping_shl(shift as u32)).wrapping_sub(FRAC_PI_2.wrapping_mul(turns.into())) as i64;

    let size = y.unsigned_abs() << 1;
    let y2 = mul(size, size);
    let unit = |value: u64, negative: bool| {
        let value = value as f32 * (1.0 / ONE as f32);
        if negative {
            -value
        } else {
            value
        }
    };
    let (sin, cos) = (mul(size, series(y2, &SIN)), series(y2, &COS));
    // sin(y) and cos(y) turned by quarter turns: they swap at every one.
    let (sin, sin_down, cos, cos_down) = if turns & 1 == 0 {
        (sin, y < 0, cos, false)
    } else {
        (cos, false, sin, y >= 0)
    };
    let back = turns & 2 != 0;
    (
        unit(sin, (sin_down != back) != (radians < 0.0)),
        unit(cos, cos_down != back),
    )
}

/// Fixed-point scale of the arc edge vectors (2^20).
///
/// Large enough to place an edge within a millionth of a radian, small enough
/// that an approximate `cos`/`sin` near zero (an edge on an axis) rounds to
/// exactly zero, so pixels on that axis count as on the edge.
const DIRECTION_SCALE: f32 = (1u32 << 20) as f32;

/// Largest ring radius in pixels (2^15), beyond any display; keeps squared
/// distances within `u32`.
const MAX_RING_RADIUS: u64 = 1 << 15;

/// Longest needle in pixels (2^14): half the largest ring, so that the
/// fixed-point backends' products stay in range.
const MAX_NEEDLE_LENGTH: u32 = 1 << 14;

/// The part of `area` inside `bounds`, computed in `i64`; `None` if empty.
///
/// The far edges are kept at or below `i32::MAX`, so the result's corner
/// plus its size does not overflow.
fn clip_rect(area: Rectangle, bounds: Rectangle) -> Option<Rectangle> {
    let span = |a: i32, a_len: u32, b: i32, b_len: u32| {
        let lo = (a as i64).max(b as i64);
        let hi = (a as i64 + a_len as i64)
            .min(b as i64 + b_len as i64)
            .min(i32::MAX as i64);
        (lo < hi).then_some((lo as i32, (hi - lo) as u32))
    };
    let (x, width) = span(
        area.top_left.x,
        area.size.width,
        bounds.top_left.x,
        bounds.size.width,
    )?;
    let (y, height) = span(
        area.top_left.y,
        area.size.height,
        bounds.top_left.y,
        bounds.size.height,
    )?;
    Some(Rectangle::new(Point::new(x, y), Size::new(width, height)))
}

/// Largest hub radius in pixels: squares of twice it fit in `i32`.
const MAX_HUB_RADIUS: u32 = 1 << 13;

/// Whether embedded-graphics can draw the needle and the hub around `center`.
///
/// Its `Line` doubles and offsets coordinates in `i32`, as its `Circle` does,
/// whose pixels the hub has. Both are left out when the centre is beyond a quarter of the `i32` range,
/// far from any display.
fn drawable_center(center: Point) -> bool {
    const LIMIT: u32 = i32::MAX as u32 / 4;
    center.x.unsigned_abs() <= LIMIT && center.y.unsigned_abs() <= LIMIT
}

/// `width`, limited to what embedded-graphics can stroke from `start` to
/// `end`: its thick line squares up to `2 * (width + 1) * length` in `i32`.
///
/// 0 (nothing is drawn) for a line longer than about 11,500 px.
fn stroke_width(width: u32, start: Point, end: Point) -> u32 {
    let dx = end.x as i64 - start.x as i64;
    let dy = end.y as i64 - start.y as i64;
    // A zero-length line is stroked as a line of length 1.
    let length2 = ((dx * dx + dy * dy) as u64).max(1);
    // Divided in `u32`: a longer line gets no width at all.
    const LIMIT: u32 = i32::MAX as u32 / 4;
    if length2 > LIMIT as u64 {
        return 0;
    }
    // The usual stroke is far below the limit: no square root for it.
    // `width + 1 <= isqrt(LIMIT / length2)` when its square times `length2`
    // is at most `LIMIT`.
    let wide = width as u64 + 1;
    if wide <= 0xffff && wide * wide * length2 <= LIMIT as u64 {
        return width;
    }
    width.min(isqrt_u32(LIMIT / length2 as u32).saturating_sub(1))
}

/// How far, at most, the pixels of a thick line of `width` lie outside the
/// box around its ends.
///
/// Half the width, plus the rounding of the parallels: it adds up to more
/// than a pixel or two on short lines hundreds of pixels wide.
#[inline]
fn stroke_reach(width: u32) -> i32 {
    (width / 2 + width / 16 + 2) as i32
}

/// One ring section for the span fill: its radial limits and its edges as
/// integer direction vectors (screen orientation: y down, angles clockwise).
#[derive(Debug, Clone, Copy)]
struct ArcBand<C> {
    /// Smallest squared distance from the centre inside the ring.
    inner: u32,
    /// Largest squared distance from the centre inside the ring.
    outer: u32,
    /// Start edge direction (x, y), scaled by [`DIRECTION_SCALE`].
    start: (i32, i32),
    /// End edge direction, likewise.
    end: (i32, i32),
    kind: BandKind,
    color: C,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BandKind {
    /// A whole turn or more: every direction.
    Full,
    /// At most a half turn: inside both edge half-planes.
    Narrow,
    /// More than a half turn: inside either edge half-plane.
    Wide,
}

impl<C: Copy> ArcBand<C> {
    /// The ring of `width` pixels centred on `radius`, from `start` to `end`
    /// degrees (`start < end`); `None` if it covers nothing.
    fn new(start: f32, end: f32, radius: u32, width: u32, color: C) -> Option<Self> {
        let sweep = end - start;
        if width == 0 || !sweep.is_finite() || sweep <= 0.0 {
            return None;
        }
        // Pixels whose centre is `radius - width / 2` to `radius + width / 2`
        // from the gauge's centre.
        // Clamped so that squares, their sums and the cross products in
        // `contains` stay far from overflow.
        let half = (width / 2) as u64;
        let first = (radius as u64).saturating_sub(half).min(MAX_RING_RADIUS);
        let last = (radius as u64 + (width as u64 - half)).min(MAX_RING_RADIUS);
        let inner = (first * first) as u32;
        let outer = (last * last) as u32;
        let (start_dir, end_dir, kind) = if sweep >= 360.0 {
            ((0, 0), (0, 0), BandKind::Full)
        } else {
            let kind = if sweep <= 180.0 {
                BandKind::Narrow
            } else {
                BandKind::Wide
            };
            (direction(start), direction(end), kind)
        };
        Some(Self {
            inner,
            outer,
            start: start_dir,
            end: end_dir,
            kind,
            color,
        })
    }

    /// Whether the pixel at offset (`dx`, `dy`) from the centre, at squared
    /// distance `d2`, lies in this band, edges included.
    #[inline]
    fn contains(&self, dx: i64, dy: i64, d2: u32) -> bool {
        if d2 < self.inner || d2 > self.outer {
            return false;
        }
        if self.kind == BandKind::Full {
            return true;
        }
        // cross(start, p) >= 0: p is at or clockwise (on screen) of the start.
        let after_start = self.start.0 as i64 * dy - self.start.1 as i64 * dx >= 0;
        // cross(p, end) >= 0: p is at or anticlockwise of the end.
        let before_end = dx * self.end.1 as i64 - dy * self.end.0 as i64 >= 0;
        if self.kind == BandKind::Narrow {
            after_start && before_end
        } else {
            after_start || before_end
        }
    }
}

/// Unit direction of `degrees` (screen orientation, y down), scaled by
/// [`DIRECTION_SCALE`] and rounded to integers.
///
/// The angle is reduced to `[0, 45]` degrees by quadrant and octant symmetry
/// before the [`crate::math::Math`] backend's `cos`/`sin` are called, where every backend
/// is accurate; an angle on an axis gives an exact axis vector.
fn direction(degrees: f32) -> (i32, i32) {
    let mut a = rem_360(degrees);
    if a < 0.0 {
        a += 360.0;
    }
    let quadrant = ((a / 90.0) as i32).clamp(0, 3);
    let rest = (a - quadrant as f32 * 90.0).clamp(0.0, 90.0);
    let near_next = rest > 45.0;
    let octant = if near_next { 90.0 - rest } else { rest };
    let (c, s) = if octant <= 0.0 {
        (1.0, 0.0)
    } else {
        octant_cos_sin(octant)
    };
    // Rounded before the signs are put in: rounding is symmetric.
    let (c, s) = (
        round_i32(c * DIRECTION_SCALE),
        round_i32(s * DIRECTION_SCALE),
    );
    let (c, s) = if near_next { (s, c) } else { (c, s) };
    match quadrant {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    }
}

/// `degrees % 360.0` for finite `degrees`, to the bit; NaN otherwise.
///
/// The operator links the compiler's `fmodf` and, for it, a 64-bit division:
/// about 1.5 KB on a Cortex-M0. Every step here is exact: `step` is 360
/// times a power of two, and a subtraction of two floats within a factor of
/// two of each other does not round.
fn rem_360(degrees: f32) -> f32 {
    if !degrees.is_finite() {
        return f32::NAN;
    }
    let mut rest = degrees.abs();
    if rest >= 360.0 {
        let mut step = 360.0;
        while step <= rest * 0.5 {
            step *= 2.0;
        }
        while step >= 360.0 {
            if rest >= step {
                rest -= step;
            }
            step *= 0.5;
        }
    }
    if degrees.is_sign_negative() {
        -rest
    } else {
        rest
    }
}

/// Offset `(length * cos, length * sin)` of a point `length` pixels from the
/// centre at `radians` (screen orientation, y down).
///
/// The `integer-math` backend cannot do this with [`crate::math::Math`]: its [`Number`](crate::math::Number)
/// is an `i32` scaled by 1000, so the product of two `Number`s is scaled by
/// 10^6 and `from_number` only removes 1000 of it (the needle ended about
/// 1000 times too far out and overflowed), and its `sin`/`cos` are a
/// piecewise-linear approximation (off by up to 0.21). That backend goes
/// through [`direction`] instead. Every other backend keeps the `Number`
/// multiply, so its output is unchanged.
///
/// Not inlined: the needle and the arcs share it.
#[inline(never)]
fn polar(length: f32, radians: f32) -> (f32, f32) {
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    {
        let (x, y) = direction(radians.to_degrees());
        (
            length * (x as f32 / DIRECTION_SCALE),
            length * (y as f32 / DIRECTION_SCALE),
        )
    }

    #[cfg(not(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    )))]
    {
        let (cos, sin) = cos_sin(radians);
        let l = length.to_number();
        (f32::from_number(l * cos), f32::from_number(l * sin))
    }
}

/// Cosine and sine of `radians` in the math backend's
/// [`Number`](crate::math::Number).
///
/// Not inlined under the fixed-point backends, where the conversion and the
/// two calls are several hundred bytes, which every caller would get.
#[cfg(not(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
)))]
#[cfg_attr(any(feature = "floating-point", feature = "libm-math"), inline)]
#[cfg_attr(
    not(any(feature = "floating-point", feature = "libm-math")),
    inline(never)
)]
fn cos_sin(radians: f32) -> (crate::math::Number, crate::math::Number) {
    let a = radians.to_number();
    (Math::cos(a), Math::sin(a))
}

/// `(cos, sin)` of `degrees` in `[0, 45]`.
///
/// Uses the [`crate::math::Math`] backend, except under `integer-math`, whose
/// piecewise-linear `sin`/`cos` are too coarse for a gauge: there a Taylor
/// polynomial in `f32` (error below 1e-6 on this range) is used instead.
#[inline]
fn octant_cos_sin(degrees: f32) -> (f32, f32) {
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    {
        let t = degrees.to_radians();
        let t2 = t * t;
        let s = t * (1.0 - t2 / 6.0 * (1.0 - t2 / 20.0 * (1.0 - t2 / 42.0)));
        let c = 1.0 - t2 / 2.0 * (1.0 - t2 / 12.0 * (1.0 - t2 / 30.0 * (1.0 - t2 / 56.0)));
        (c.clamp(-1.0, 1.0), s.clamp(-1.0, 1.0))
    }

    #[cfg(not(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    )))]
    {
        let (cos, sin) = cos_sin(degrees.to_radians());
        (
            f32::from_number(cos).clamp(-1.0, 1.0),
            f32::from_number(sin).clamp(-1.0, 1.0),
        )
    }
}

/// Round half away from zero (no `f32::round` in `core`).
fn round_i32(v: f32) -> i32 {
    if v >= 0.0 {
        (v + 0.5) as i32
    } else {
        (v - 0.5) as i32
    }
}

/// Integer square root: the largest `n` with `n * n <= v`.
///
/// Only the tests ask for 64 bits: every value the gauge needs fits in
/// `u32` and goes to [`isqrt_u32`] directly, which divides in 32 bits (a
/// 64-bit division is a kilobyte of code on a Cortex-M0). A larger value is
/// done digit by digit, with shifts and subtractions only.
#[cfg(test)]
fn isqrt(v: u64) -> u64 {
    if let Ok(v) = u32::try_from(v) {
        return isqrt_u32(v) as u64;
    }
    let mut rest = v;
    let mut root = 0;
    // The highest power of four at or below `v`.
    let mut bit = 1u64 << ((63 - v.leading_zeros()) & !1);
    while bit != 0 {
        if rest >= root + bit {
            rest -= root + bit;
            root = (root >> 1) + bit;
        } else {
            root >>= 1;
        }
        bit >>= 2;
    }
    root
}

/// Integer square root: the largest `n` with `n * n <= v`.
fn isqrt_u32(v: u32) -> u32 {
    if v < 2 {
        return v;
    }
    // Newton's method from an upper bound; converges from above.
    let mut x = 1u32 << (32 - v.leading_zeros()).div_ceil(2);
    loop {
        let next = (x + v / x) / 2;
        if next >= x {
            return x;
        }
        x = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{
        pixelcolor::Rgb565,
        primitives::{Circle, Line},
    };

    /// A [`ThickLine`] has the pixels of the styled `Line`, in its order.
    fn check_thick_line(p: Point, q: Point, width: u32) {
        let style = PrimitiveStyle::with_stroke(Rgb565::RED, width);
        let mut expected = Line::new(p, q).into_styled(style).pixels();
        let mut line = ThickLine::new(p, q, width);
        while let Some(mut parallel) = line.parallel() {
            while let Some(at) = line.pixel(&mut parallel) {
                let next = expected.next().map(|pixel| pixel.0);
                assert_eq!(Some(at), next, "{p:?}-{q:?} width {width}");
            }
        }
        assert_eq!(expected.next(), None, "{p:?}-{q:?} width {width}");
    }

    #[test]
    fn test_thick_line_matches_embedded_graphics() {
        let p = Point::new(3, -5);
        for dx in -12..=12 {
            for dy in -12..=12 {
                for width in 0..=20 {
                    check_thick_line(p, p + Point::new(dx, dy), width);
                }
            }
        }
        // Long lines, up to the widest stroke the gauge asks for.
        for d in [(500, 3), (-499, 250), (77, -900), (-640, -641), (0, 1000)] {
            let q = p + Point::new(d.0, d.1);
            for width in [1, 2, 7, 1000] {
                check_thick_line(p, q, stroke_width(width, p, q));
            }
        }
        check_thick_line(p, p, stroke_width(u32::MAX, p, p).min(3000));
    }

    #[test]
    fn test_gauge_chart_creation() {
        let chart: GaugeChart<Rgb565> = GaugeChart::new();
        assert_eq!(chart.gauge_type(), GaugeType::Semicircle);
        assert_eq!(chart.value_range().min, 0.0);
        assert_eq!(chart.value_range().max, 100.0);
    }

    #[test]
    fn test_gauge_chart_builder() {
        let chart: GaugeChart<Rgb565> = GaugeChart::builder()
            .gauge_type(GaugeType::ThreeQuarter)
            .value_range(0.0, 200.0)
            .radius(100)
            .needle_style(NeedleShape::Arrow, Rgb565::RED, 0.9, 3)
            .with_title("Test Gauge")
            .build()
            .unwrap();

        assert_eq!(chart.gauge_type(), GaugeType::ThreeQuarter);
        assert_eq!(chart.value_range().min, 0.0);
        assert_eq!(chart.value_range().max, 200.0);
        assert_eq!(chart.style().arc_style.radius, 100);
    }

    #[test]
    fn test_value_to_angle_conversion() {
        let chart = GaugeChart::<Rgb565>::builder()
            .gauge_type(GaugeType::Semicircle)
            .value_range(0.0, 100.0)
            .build()
            .unwrap();

        assert_eq!(chart.value_to_angle(0.0), -90.0);
        assert_eq!(chart.value_to_angle(50.0), 0.0);
        assert_eq!(chart.value_to_angle(100.0), 90.0);
    }

    #[test]
    fn test_isqrt() {
        for v in 0u64..20_000 {
            let n = isqrt(v);
            assert!(n * n <= v && (n + 1) * (n + 1) > v, "v={v}");
        }
        assert_eq!(isqrt(u64::MAX), u32::MAX as u64);
    }

    /// To the bit, sign of zero included, and NaN where `%` gives NaN.
    #[test]
    fn test_rem_360_is_the_remainder() {
        let check = |v: f32| {
            for v in [v, -v] {
                let (got, want) = (rem_360(v), v % 360.0);
                assert!(
                    got.to_bits() == want.to_bits() || got.is_nan() && want.is_nan(),
                    "{v:e}: {got:e} instead of {want:e}"
                );
            }
        };
        for i in 0..20_000 {
            check(i as f32 * 0.37);
            check(i as f32 * 90.0);
        }
        for bits in (0..=f32::INFINITY.to_bits()).step_by(99_991) {
            check(f32::from_bits(bits));
        }
        for v in [
            359.999_97,
            360.0,
            720.0,
            1440.0,
            f32::MAX,
            f32::INFINITY,
            f32::NAN,
        ] {
            check(v);
        }
    }

    /// The limit is `isqrt(LIMIT / length²) - 1`, also for lines so long that
    /// their squared length does not fit in `u32`.
    #[test]
    fn test_stroke_width_limit() {
        for length in [
            0i32,
            1,
            7,
            100,
            5000,
            23_170,
            23_171,
            46_341,
            65_536,
            1 << 30,
        ] {
            let length2 = (length as u64 * length as u64).max(1);
            let limit = isqrt(i32::MAX as u64 / 4 / length2).saturating_sub(1) as u32;
            for width in [0, 1, 8, limit.saturating_sub(1), limit, limit + 1, u32::MAX] {
                assert_eq!(
                    stroke_width(width, Point::zero(), Point::new(0, length)),
                    width.min(limit),
                    "length {length} width {width}"
                );
            }
        }
    }

    /// Only a segment without length, or one pixel in the wrong direction, is
    /// turned, and a segment without length on a diagonal is kept.
    #[test]
    fn test_across_the_ring_keeps_diagonal_and_longer_segments() {
        let center = Point::new(100, 100);
        for (x, y) in [(50, 50), (-50, 50), (50, -50), (-50, -50)] {
            let a = center + Point::new(x, y);
            assert_eq!(across_the_ring(center, a, a), a);
        }
        let right = center + Point::new(80, 3);
        for (dx, dy, turned) in [
            (0, 0, true),
            (1, 0, true),
            (-1, 0, true),
            (2, 0, false),
            (0, 1, false),
        ] {
            let b = right + Point::new(dx, dy);
            let want = if turned { right + Point::new(0, 1) } else { b };
            assert_eq!(across_the_ring(center, right, b), want, "{dx} {dy}");
        }
        let below = center + Point::new(3, 80);
        for (dx, dy, turned) in [
            (0, 0, false),
            (0, 1, true),
            (0, -1, true),
            (0, 2, false),
            (1, 0, false),
        ] {
            let b = below + Point::new(dx, dy);
            let want = if turned { below } else { b };
            assert_eq!(across_the_ring(center, below, b), want, "{dx} {dy}");
        }
    }

    #[test]
    fn test_direction_on_axes_is_exact() {
        let one = DIRECTION_SCALE as i32;
        assert_eq!(direction(0.0), (one, 0));
        assert_eq!(direction(90.0), (0, one));
        assert_eq!(direction(-90.0), (0, -one));
        assert_eq!(direction(180.0), (-one, 0));
        assert_eq!(direction(270.0), (0, -one));
        assert_eq!(direction(360.0), (one, 0));
    }

    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    #[test]
    fn test_arc_band_containment() {
        let d2 = |dx: i64, dy: i64| (dx * dx + dy * dy) as u32;
        let at = |b: &ArcBand<()>, dx: i64, dy: i64| b.contains(dx, dy, d2(dx, dy));
        // Semicircle: the right half (y down), both edges included,
        // radii 36..=44.
        let semi = ArcBand::new(-90.0, 90.0, 40, 8, ()).unwrap();
        assert_eq!(semi.kind, BandKind::Narrow);
        assert!(at(&semi, 40, 0) && at(&semi, 0, -40) && at(&semi, 0, 40));
        assert!(at(&semi, 36, 0) && at(&semi, 44, 0));
        assert!(!at(&semi, 35, 0) && !at(&semi, 45, 0) && !at(&semi, -40, 0));
        assert!(!at(&semi, -1, -40) && !at(&semi, -1, 40));
        // Three quarters: everything but the left quarter (0 degrees points
        // right, 90 degrees down).
        let wide = ArcBand::new(-135.0, 135.0, 40, 8, ()).unwrap();
        assert_eq!(wide.kind, BandKind::Wide);
        assert!(at(&wide, 0, 40) && at(&wide, 0, -40) && at(&wide, 40, 0));
        assert!(at(&wide, -25, 30) && at(&wide, -25, -30));
        assert!(!at(&wide, -40, 0) && !at(&wide, -38, 10) && !at(&wide, -38, -10));
        // A whole turn is the whole ring; empty or zero-width arcs are none.
        let full = ArcBand::new(0.0, 360.0, 40, 8, ()).unwrap();
        assert_eq!(full.kind, BandKind::Full);
        assert!(at(&full, 0, 40) && at(&full, -28, -28));
        assert!(ArcBand::new(10.0, 10.0, 40, 8, ()).is_none());
        assert!(ArcBand::new(0.0, 90.0, 40, 0, ()).is_none());
    }

    /// Records the arcs' spans into a 96x96 frame; panics on `draw_iter`.
    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    struct SpanFrame {
        px: [[Option<Rgb565>; 96]; 96],
        fills: usize,
    }

    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    impl OriginDimensions for SpanFrame {
        fn size(&self) -> Size {
            Size::new(96, 96)
        }
    }

    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    impl DrawTarget for SpanFrame {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            panic!("arcs must be drawn with fill_solid");
        }

        fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
            assert_eq!(area.size.height, 1, "arcs are drawn as rows");
            self.fills += 1;
            for p in area.points() {
                assert!(self.px[p.y as usize][p.x as usize].is_none(), "overdraw");
                self.px[p.y as usize][p.x as usize] = Some(color);
            }
            Ok(())
        }
    }

    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    #[test]
    fn test_arcs_are_row_spans_on_the_ring() {
        let chart = GaugeChart::<Rgb565>::builder()
            .gauge_type(GaugeType::Semicircle)
            .radius(40)
            .build()
            .unwrap();
        let mut frame = SpanFrame {
            px: [[None; 96]; 96],
            fills: 0,
        };
        let center = Point::new(48, 48);
        chart.draw_arcs_ring(center, &mut frame).unwrap();
        // One span per row of the right half ring, a few more where zones meet.
        assert!(frame.fills > 80 && frame.fills < 110, "{}", frame.fills);
        let mut zones = [0usize; 3];
        for (y, row) in frame.px.iter().enumerate() {
            for (x, c) in row.iter().enumerate() {
                let (dx, dy) = (x as i64 - 48, y as i64 - 48);
                let d2 = dx * dx + dy * dy;
                let on_ring = (36 * 36..=44 * 44).contains(&d2) && dx >= 0;
                assert_eq!(c.is_some(), on_ring, "({dx}, {dy})");
                match *c {
                    Some(Rgb565::GREEN) => zones[0] += 1,
                    Some(Rgb565::YELLOW) => zones[1] += 1,
                    Some(Rgb565::RED) => zones[2] += 1,
                    Some(other) => panic!("unexpected colour {other:?}"),
                    None => {}
                }
            }
        }
        // The default zones cover 30%, 40% and 30% of the arc.
        assert!(zones.iter().all(|&n| n > 200), "{zones:?}");
        assert!(zones[0].abs_diff(zones[2]) < 20, "{zones:?}");
    }

    /// The arcs drawn as line segments, checked against the same thick
    /// `Line`s drawn one by one.
    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    mod arc_segments {
        use super::*;

        const SIDE: usize = 200;

        /// Frame that takes runs and pixels alike and counts the pixels
        /// that arrive through `draw_iter`.
        struct Frame {
            px: [[Option<Rgb565>; SIDE]; SIDE],
            /// Target position of `px[0][0]`.
            origin: Point,
            draw_iter_pixels: usize,
        }

        impl Frame {
            fn new(origin: Point) -> Self {
                Self {
                    px: [[None; SIDE]; SIDE],
                    origin,
                    draw_iter_pixels: 0,
                }
            }

            fn set(&mut self, p: Point, c: Rgb565) {
                let p = p - self.origin;
                if p.x >= 0 && p.y >= 0 && (p.x as usize) < SIDE && (p.y as usize) < SIDE {
                    self.px[p.y as usize][p.x as usize] = Some(c);
                }
            }

            fn lit(&self) -> usize {
                self.px.iter().flatten().filter(|c| c.is_some()).count()
            }
        }

        impl Dimensions for Frame {
            fn bounding_box(&self) -> Rectangle {
                Rectangle::new(self.origin, Size::new(SIDE as u32, SIDE as u32))
            }
        }

        impl DrawTarget for Frame {
            type Color = Rgb565;
            type Error = core::convert::Infallible;

            fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
            where
                I: IntoIterator<Item = Pixel<Rgb565>>,
            {
                for Pixel(p, c) in pixels {
                    self.draw_iter_pixels += 1;
                    self.set(p, c);
                }
                Ok(())
            }

            fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
            where
                I: IntoIterator<Item = Rgb565>,
            {
                // Runs never leave the target.
                assert_eq!(area.intersection(&self.bounding_box()), *area);
                let mut colors = colors.into_iter();
                for p in area.points() {
                    self.set(p, colors.next().expect("a colour for every pixel"));
                }
                assert!(colors.next().is_none());
                Ok(())
            }

            fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
                assert_eq!(area.intersection(&self.bounding_box()), *area);
                for p in area.points() {
                    self.set(p, color);
                }
                Ok(())
            }
        }

        fn chart(
            gauge_type: GaugeType,
            radius: u32,
            background_width: u32,
            value_width: u32,
        ) -> GaugeChart<Rgb565> {
            let mut chart = GaugeChart::<Rgb565>::builder()
                .gauge_type(gauge_type)
                .radius(radius)
                .add_threshold_zone(20.0, 45.0, Rgb565::CYAN)
                .add_threshold_zone(60.0, 61.0, Rgb565::MAGENTA)
                .build()
                .unwrap();
            chart.style.arc_style.background_width = background_width;
            chart.style.arc_style.value_width = value_width;
            chart
        }

        /// Draw the arcs of `chart` around `center` into a frame at `origin`
        /// and compare them with the strokes' `Line`s drawn in order.
        /// Returns the number of pixels drawn.
        fn compare(chart: &GaugeChart<Rgb565>, center: Point, origin: Point) -> usize {
            let mut got = Frame::new(origin);
            assert!(chart.segments_drawable(center, got.bounding_box()));
            chart.draw_arcs(center, &mut got).unwrap();
            assert_eq!(got.draw_iter_pixels, 0);

            let mut want = Frame::new(origin);
            let radius = chart.style.arc_style.radius;
            for index in 0..=chart.style.threshold_zones.len() {
                let Some(stroke) = chart.arc_stroke(index) else {
                    continue;
                };
                // A short zone about a pixel long on a small ring is one
                // segment from its first end point to its last.
                let mut segments = stroke.segments;
                let mut length = 1;
                if !stroke.background && radius < 24 && (2..=20).contains(&segments) {
                    let a = stroke.point(center, radius, 0);
                    let b = stroke.point(center, radius, segments);
                    if a == b || across_the_ring(center, a, b) != b {
                        (segments, length) = (1, segments);
                    }
                }
                for k in 0..segments {
                    let from = stroke.point(center, radius, k * length);
                    let mut to = stroke.point(center, radius, (k + 1) * length);
                    if segments == 1 {
                        to = across_the_ring(center, from, to);
                    }
                    Line::new(from, to)
                        .into_styled(PrimitiveStyle::with_stroke(
                            chart.arc_color(index as u8),
                            stroke.width,
                        ))
                        .draw(&mut want)
                        .unwrap();
                }
            }
            for (y, (g, w)) in got.px.iter().zip(want.px.iter()).enumerate() {
                for (x, (g, w)) in g.iter().zip(w.iter()).enumerate() {
                    assert_eq!(
                        g,
                        w,
                        "({x}, {y}): {:?} r={radius} widths {}/{} centre {center:?}",
                        chart.gauge_type,
                        chart.style.arc_style.background_width,
                        chart.style.arc_style.value_width,
                    );
                }
            }
            want.lit()
        }

        /// The needle's pixels are those of its `Line`s, on every side of
        /// the target, for every shape, width and direction, through the
        /// band mask and through the span wrapper used for long needles.
        #[test]
        fn test_needle_matches_lines() {
            let origin = Point::new(-30, 40);
            for (radius, length) in [(20, 0.8), (60, 0.9), (90, 1.0), (300, 0.5), (600, 0.8)] {
                for shape in [NeedleShape::Line, NeedleShape::Arrow, NeedleShape::Pointer] {
                    for width in [0, 1, 2, 3, 6, 12, 40] {
                        let chart = GaugeChart::<Rgb565>::builder()
                            .gauge_type(GaugeType::FullCircle)
                            .radius(radius)
                            .needle_style(shape, Rgb565::BLUE, length, width)
                            .build()
                            .unwrap();
                        for center in [
                            Point::new(70, 140),
                            Point::new(-25, 45),
                            Point::new(175, 230),
                        ] {
                            for step in 0..16 {
                                let value = step as f32 * 100.0 / 15.0;
                                let mut got = Frame::new(origin);
                                chart.draw_needle(center, value, &mut got).unwrap();
                                assert_eq!(got.draw_iter_pixels, 0);
                                let mut want = Frame::new(origin);
                                let (strokes, count) = chart.needle_strokes(center, value);
                                for &(p, q, w) in &strokes[..count] {
                                    Line::new(p, q)
                                        .into_styled(PrimitiveStyle::with_stroke(Rgb565::BLUE, w))
                                        .draw(&mut want)
                                        .unwrap();
                                }
                                assert!(
                                    got.px == want.px,
                                    "r={radius} {shape:?} width {width} centre {center:?} value {value}"
                                );
                            }
                        }
                    }
                }
            }
        }

        const TYPES: [GaugeType; 5] = [
            GaugeType::Semicircle,
            GaugeType::ThreeQuarter,
            GaugeType::FullCircle,
            GaugeType::Custom {
                start_angle: 30.0,
                end_angle: 400.0,
            },
            GaugeType::Custom {
                start_angle: 200.0,
                end_angle: -90.0,
            },
        ];

        /// Stroke widths from 1 to wider than the radius, even and odd, the
        /// zones narrower and wider than the background.
        #[test]
        fn test_arc_segments_match_lines_for_every_width() {
            let mut lit = 0;
            for gauge_type in TYPES {
                for (radius, background_width, value_width) in [
                    (60, 1, 1),
                    (60, 2, 5),
                    (60, 3, 2),
                    (61, 8, 8),
                    (60, 9, 13),
                    (60, 20, 7),
                    (40, 45, 31),
                    (10, 30, 30),
                    (0, 8, 8),
                    (60, 0, 8),
                    (60, 8, 0),
                ] {
                    let chart = chart(gauge_type, radius, background_width, value_width);
                    lit += compare(&chart, Point::new(100, 100), Point::zero());
                }
            }
            assert!(lit > 100_000, "{lit}");
        }

        /// Gauges larger than the frame: segments longer and wider than the
        /// 32-column mask, cut by every edge of the target, and a target
        /// away from the origin.
        #[test]
        fn test_arc_segments_match_lines_for_large_gauges() {
            let mut lit = 0;
            for gauge_type in TYPES {
                for (radius, width) in [(150, 8), (300, 8), (300, 45), (700, 20), (2000, 3)] {
                    let chart = chart(gauge_type, radius, width, width);
                    let r = radius as i32;
                    for center in [
                        Point::new(100, 100),
                        Point::new(100 - r, 100),
                        Point::new(100 + r, 90),
                        Point::new(110, 100 - r),
                        Point::new(90, 100 + r),
                        Point::new(100 - r * 7 / 10, 100 - r * 7 / 10),
                    ] {
                        lit += compare(&chart, center, Point::zero());
                    }
                    // The same piece of the gauge on a target elsewhere.
                    let far = Point::new(-70_000, 123_456);
                    lit += compare(&chart, far + Point::new(100 - r, 100), far);
                }
            }
            assert!(lit > 100_000, "{lit}");
        }

        /// Gauges so small that most segments are about a pixel long: only
        /// an arc drawn as a single segment is turned across the ring.
        #[test]
        fn test_arc_segments_match_lines_for_small_gauges() {
            for gauge_type in TYPES.into_iter().chain([GaugeType::Custom {
                start_angle: -16.0,
                end_angle: -3.0,
            }]) {
                for radius in 1..=24 {
                    let chart = chart(gauge_type, radius, 8, 8);
                    compare(&chart, Point::new(100, 100), Point::zero());
                }
            }
        }

        /// A short zone drawn as one segment keeps its own end also where the
        /// zones before it have used up the kept end points. The fixed-point
        /// backends are the ones where a point between its ends differs.
        #[test]
        fn test_short_zone_beyond_the_kept_points() {
            for (start, end) in [(121.0, 183.0), (177.0, 183.2)] {
                let mut chart = chart(GaugeType::FullCircle, 1, 8, 8);
                chart.value_range = ValueRange {
                    min: 0.0,
                    max: 360.0,
                };
                let zones = &mut chart.style.threshold_zones;
                zones.truncate(3);
                for (zone, (from, to)) in
                    zones
                        .iter_mut()
                        .zip([(0.0, 360.0), (0.0, 360.0), (start, end)])
                {
                    (zone.start, zone.end) = (from, to);
                }
                let points = (0..3).map(|n| chart.arc_stroke(n).unwrap().segments + 1);
                assert!(points.sum::<u32>() as usize > MAX_ARC_POINTS);
                compare(&chart, Point::new(100, 100), Point::zero());
            }
        }

        /// The widest stroke is the last whose width plus one, times the
        /// longest chord, is at most `MAX_STROKE_PRODUCT`: also for a chord
        /// that divides the limit (10) or the number after it (17).
        #[test]
        fn test_widest_stroke_for_a_chord() {
            for (radius, chord) in [(72, 10), (143, 17)] {
                let fits = |width| {
                    let mut chart = chart(GaugeType::FullCircle, radius, width, 1);
                    chart.style.threshold_zones.clear();
                    let bounds = Rectangle::new(Point::zero(), Size::new(320, 240));
                    chart.segments_drawable(Point::new(160, 120), bounds)
                };
                let widest = MAX_STROKE_PRODUCT / chord - 1;
                assert!(fits(widest), "chord {chord}");
                assert!(!fits(widest + 1), "chord {chord}");
            }
        }

        /// A zone that covers nothing does not hide the zones after it on the
        /// exact ring.
        #[test]
        fn test_ring_draws_the_zones_after_an_empty_one() {
            let mut chart = chart(GaugeType::FullCircle, 40, 8, 8);
            for start in [50.0, f32::NAN] {
                chart.style.threshold_zones[0].start = start;
                chart.style.threshold_zones[0].end = 50.0;
                let mut frame = Frame::new(Point::zero());
                chart
                    .draw_arcs_ring(Point::new(100, 100), &mut frame)
                    .unwrap();
                let cyan = |c: &&Option<Rgb565>| **c == Some(Rgb565::CYAN);
                assert!(frame.px.iter().flatten().filter(cyan).count() > 0);
            }
        }

        /// Up to 45 degrees a direction is the backend's cosine and sine,
        /// rounded, and from there to 90 degrees its mirror image.
        #[test]
        fn test_direction_is_the_rounded_octant() {
            for i in 1..=45 * 64 {
                let degrees = i as f32 / 64.0;
                let (c, s) = octant_cos_sin(degrees);
                let scaled = |v: f32| (v as f64 * DIRECTION_SCALE as f64).round() as i32;
                let (c, s) = (scaled(c), scaled(s));
                assert_eq!(direction(degrees), (c, s), "{degrees}");
                if degrees < 45.0 {
                    assert_eq!(direction(90.0 - degrees), (s, c), "90 - {degrees}");
                }
            }
        }

        /// Gauges whose segments embedded-graphics cannot stroke, or that
        /// would take unbounded time, get the ring instead.
        #[test]
        fn test_segments_drawable_limits() {
            let bounds = Rectangle::new(Point::zero(), Size::new(320, 240));
            let center = Point::new(160, 120);
            let ok = |chart: &GaugeChart<Rgb565>| chart.segments_drawable(center, bounds);
            assert!(ok(&chart(GaugeType::Semicircle, 100, 8, 8)));
            assert!(ok(&chart(GaugeType::FullCircle, MAX_SEGMENT_RADIUS, 1, 1)));
            // Radius, stroke width times segment length, angles.
            assert!(!ok(&chart(
                GaugeType::Semicircle,
                MAX_SEGMENT_RADIUS + 1,
                8,
                8
            )));
            assert!(!ok(&chart(GaugeType::Semicircle, u32::MAX, 8, 8)));
            assert!(!ok(&chart(GaugeType::Semicircle, 100, 5000, 8)));
            assert!(!ok(&chart(GaugeType::Semicircle, 100, 8, u32::MAX)));
            assert!(!ok(&chart(GaugeType::FullCircle, 8000, 30, 30)));
            for (start_angle, end_angle) in [
                (f32::NAN, 90.0),
                (0.0, f32::INFINITY),
                (-1.0e6, 1.0e6),
                // More zone segments than `MAX_ARC_SEGMENTS`.
                (0.0, 30_000.0),
            ] {
                let custom = GaugeType::Custom {
                    start_angle,
                    end_angle,
                };
                assert!(!ok(&chart(custom, 100, 8, 8)), "{start_angle}..{end_angle}");
            }
            // Centre near the `i32` limits, target wider than the cache.
            let small = chart(GaugeType::Semicircle, 100, 8, 8);
            assert!(!small.segments_drawable(Point::new(i32::MAX - 5, 0), bounds));
            let wide = Rectangle::new(Point::zero(), Size::new(MAX_BAND_WIDTH + 1, 240));
            assert!(!small.segments_drawable(center, wide));
        }

        /// What the group skipping in `arc_stroke_band` relies on: with
        /// accurate trigonometry an end point is within `radius / 64` pixels
        /// (and one for the truncation) of the true circle.
        #[test]
        fn test_arc_points_are_on_the_circle() {
            extern crate std;
            if !ACCURATE_TRIG {
                return;
            }
            for radius in [1u32, 80, 1000, MAX_SEGMENT_RADIUS] {
                let slack = (radius / 64) as f64 + 1.0;
                for background in [true, false] {
                    for step in -4000..=4000 {
                        let degrees = step as f32 * 0.37;
                        let (dx, dy) = arc_offset(radius, degrees.to_radians(), background);
                        let angle = (degrees as f64).to_radians();
                        let (x, y) = (radius as f64 * angle.cos(), radius as f64 * angle.sin());
                        assert!(
                            (dx as f64 - x).abs() <= slack && (dy as f64 - y).abs() <= slack,
                            "r={radius} {degrees} deg: ({dx}, {dy}), true ({x}, {y})"
                        );
                    }
                }
            }
        }

        /// [`ArcPoints`] gives the points of [`ArcStroke::point`] whether it
        /// has kept them or not, on both sides of the radius where an offset
        /// takes two entries and past the end of the table.
        #[test]
        fn test_arc_points_are_kept_unchanged() {
            let center = Point::new(-7, 300);
            for radius in [0, 28, 126, 127, 128, 129, 1000, MAX_SEGMENT_RADIUS] {
                let stroke = ArcStroke {
                    start: -90.0,
                    step: 1.25,
                    segments: 299,
                    width: 1,
                    background: true,
                };
                let mut offsets = [ArcPoints::EMPTY; MAX_ARC_POINTS];
                let mut points = ArcPoints {
                    center,
                    radius,
                    offsets: &mut offsets,
                };
                for pass in 0..3 {
                    for k in 0..=stroke.segments {
                        assert_eq!(
                            points.get(&stroke, k, k),
                            stroke.point(center, radius, k),
                            "radius {radius}, point {k}, pass {pass}"
                        );
                    }
                }
                // Every place is used, but for the backends whose points may
                // leave the circle.
                if ACCURATE_TRIG {
                    assert!(offsets.iter().all(|&kept| kept != ArcPoints::EMPTY));
                }
            }
        }

        /// What the segment skipping in `arc_stroke_band` relies on: a thick
        /// line stays within [`stroke_reach`] of the box around its ends.
        #[test]
        fn test_thick_line_stays_within_its_reach_of_its_ends() {
            let check = |p: Point, q: Point, width: u32| {
                let margin = stroke_reach(width);
                let style = PrimitiveStyle::with_stroke(Rgb565::RED, width);
                for Pixel(at, _) in Line::new(p, q).into_styled(style).pixels() {
                    assert!(
                        at.x >= p.x.min(q.x) - margin
                            && at.x <= p.x.max(q.x) + margin
                            && at.y >= p.y.min(q.y) - margin
                            && at.y <= p.y.max(q.y) + margin,
                        "{p:?}-{q:?} width {width}: pixel {at:?}"
                    );
                }
            };
            // The rounding is largest on short lines with wide strokes.
            for d in [(1, -3), (1, 3), (-1, 3), (3, 1), (-3, -1), (1, -2), (2, -5)] {
                for width in (1..=8000).step_by(389) {
                    let q = Point::new(d.0, d.1);
                    check(Point::zero(), q, stroke_width(width, Point::zero(), q));
                }
            }
            let mut seed = 12_345u32;
            let mut next = |n: u32| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) % n
            };
            for _ in 0..3000 {
                let p = Point::new(next(200) as i32, next(200) as i32);
                let q = match next(8) {
                    0 => p,
                    1 => p + Point::new(next(60) as i32 - 30, 0),
                    2 => p + Point::new(0, next(60) as i32 - 30),
                    _ => p + Point::new(next(120) as i32 - 60, next(120) as i32 - 60),
                };
                let width = next(50) + 1;
                check(p, q, width);
            }
        }

        /// `integer-math` end points are those of `libm-math`: an `f32`
        /// product of the `f32` nearest to the true sine and cosine.
        #[cfg(all(
            feature = "integer-math",
            not(any(
                feature = "floating-point",
                feature = "libm-math",
                feature = "fixed-point",
                feature = "cordic-math"
            ))
        ))]
        #[test]
        fn test_sin_cos_rounded_is_the_nearest_f32() {
            extern crate std;
            for step in -40_000..=40_000 {
                let radians = (step as f32 * 0.09).to_radians();
                let (sin, cos) = sin_cos_rounded(radians);
                let x = radians as f64;
                assert_eq!(sin, x.sin() as f32, "sin({radians})");
                assert_eq!(cos, x.cos() as f32, "cos({radians})");
            }
            // Up to the largest angle of an arc, and close to quarter turns,
            // where the sine or the cosine is tiny.
            for step in -40_000..=40_000 {
                let near_axis = (step / 101) as f32 * core::f32::consts::FRAC_PI_2;
                for radians in [(step as f32 * 0.9).to_radians(), near_axis] {
                    let (sin, cos) = sin_cos_rounded(radians);
                    let x = radians as f64;
                    assert_eq!(sin, x.sin() as f32, "sin({radians})");
                    assert_eq!(cos, x.cos() as f32, "cos({radians})");
                }
            }
            for radians in [1e-30, -1e-12, 1e-12, 1e-6] {
                assert_eq!(sin_cos_rounded(radians), (radians, 1.0));
            }
            // Exact where it matters most: the axes.
            assert_eq!(sin_cos_rounded(0.0), (0.0, 1.0));
        }
    }

    /// The needle tip matches an `f32` reference within 1 px (the
    /// `integer-math` backend used to scale it by 1000 and panic).
    ///
    /// Not run under `fixed-point`, whose `I16F16` products are left as they
    /// are here and miss the reference by up to 18 px at radius 300.
    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    #[cfg(not(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    )))]
    mod needle_end {
        use super::*;

        /// Records the farthest pixel from `centre` that was drawn.
        struct FarthestPixel {
            centre: Point,
            best: Option<(i64, Point)>,
        }

        impl OriginDimensions for FarthestPixel {
            fn size(&self) -> Size {
                Size::new(1024, 1024)
            }
        }

        impl DrawTarget for FarthestPixel {
            type Color = Rgb565;
            type Error = core::convert::Infallible;

            fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
            where
                I: IntoIterator<Item = Pixel<Rgb565>>,
            {
                for Pixel(p, _) in pixels {
                    let d = p - self.centre;
                    let d2 = d.x as i64 * d.x as i64 + d.y as i64 * d.y as i64;
                    if self.best.is_none_or(|(b, _)| d2 > b) {
                        self.best = Some((d2, p));
                    }
                }
                Ok(())
            }
        }

        /// The needle tip matches an `f32` reference within 1 px.
        #[test]
        fn test_needle_end_matches_f32_reference() {
            const TOL: i32 = 1;
            let centre = Point::new(512, 512);
            for gauge_type in [
                GaugeType::Semicircle,
                GaugeType::ThreeQuarter,
                GaugeType::FullCircle,
            ] {
                for radius in [20u32, 40, 100, 300] {
                    let chart = GaugeChart::<Rgb565>::builder()
                        .gauge_type(gauge_type)
                        .radius(radius)
                        .needle_style(NeedleShape::Line, Rgb565::BLUE, 0.8, 1)
                        .build()
                        .unwrap();
                    for step in 0..=20 {
                        let value = step as f32 * 5.0;
                        let mut frame = FarthestPixel { centre, best: None };
                        chart.draw_needle(centre, value, &mut frame).unwrap();
                        let (_, tip) = frame.best.unwrap();

                        let angle = chart.value_to_angle(value).to_radians();
                        let length = (radius as f32 * 0.8) as u32 as f32;
                        let want = Point::new(
                            centre.x + (length * angle.cos()) as i32,
                            centre.y + (length * angle.sin()) as i32,
                        );
                        let off = tip - want;
                        assert!(
                            off.x.abs() <= TOL && off.y.abs() <= TOL,
                            "{gauge_type:?} r={radius} v={value}: tip {tip:?}, want {want:?}"
                        );
                    }
                }
            }
        }
    }

    /// Records the calls and paints the pixels of a 96x96 frame.
    struct HubFrame {
        fills: std::vec::Vec<Rectangle>,
        pixels: std::vec::Vec<bool>,
    }

    impl HubFrame {
        const SIDE: u32 = 96;

        fn new() -> Self {
            Self {
                fills: std::vec::Vec::new(),
                pixels: std::vec![false; (Self::SIDE * Self::SIDE) as usize],
            }
        }
    }

    impl OriginDimensions for HubFrame {
        fn size(&self) -> Size {
            Size::new_equal(Self::SIDE)
        }
    }

    impl DrawTarget for HubFrame {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            for Pixel(p, _) in pixels {
                if self.bounding_box().contains(p) {
                    self.pixels[(p.y * Self::SIDE as i32 + p.x) as usize] = true;
                }
            }
            Ok(())
        }

        fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
            self.fills.push(*area);
            self.draw_iter(area.points().map(|p| Pixel(p, color)))
        }
    }

    /// The hub has the pixels of a filled `Circle`, for every radius and also
    /// across the edge of the target.
    #[test]
    fn test_hub_matches_embedded_graphics_circle() {
        for center in [Point::new(48, 48), Point::new(3, 90)] {
            for radius in 0..=40 {
                let mut chart = GaugeChart::<Rgb565>::new();
                chart.style.center_style.radius = radius;
                let mut hub = HubFrame::new();
                chart.draw_center_hub(center, &mut hub).unwrap();
                let mut circle = HubFrame::new();
                Circle::new(center - Point::new_equal(radius as i32), radius * 2)
                    .into_styled(PrimitiveStyle::with_fill(Rgb565::BLACK))
                    .draw(&mut circle)
                    .unwrap();
                assert!(hub.pixels == circle.pixels, "radius {radius} at {center}");
            }
        }
    }

    /// A hidden hub draws nothing, and the largest reaches 8192 pixels to
    /// each side, whatever its radius.
    #[test]
    fn test_hidden_and_largest_hub() {
        let mut chart = GaugeChart::<Rgb565>::new();
        chart.style.center_style.visible = false;
        let mut hub = HubFrame::new();
        chart.draw_center_hub(Point::new(48, 48), &mut hub).unwrap();
        assert!(hub.fills.is_empty());

        chart.style.center_style.visible = true;
        for radius in [MAX_HUB_RADIUS, MAX_HUB_RADIUS + 1, u32::MAX] {
            chart.style.center_style.radius = radius;
            let mut hub = HubFrame::new();
            let bounds = hub.bounding_box();
            // Only the hub's left edge is on the target.
            chart
                .draw_center_hub(Point::new(48 + 8192, 48), &mut hub.clipped(&bounds))
                .unwrap();
            let row = &hub.pixels[48 * 96..49 * 96];
            assert_eq!(row.iter().position(|&lit| lit), Some(48), "{radius}");
        }
    }

    /// The end of a zone does not pass the end of the dial where
    /// `start + (end - start)` rounds to more than `end`.
    #[test]
    fn test_zone_angles_stay_on_the_dial() {
        for i in 1..=1000 {
            let (start_angle, end_angle) = (i as f32 * -0.37, i as f32 * 0.11);
            let chart = GaugeChart::<Rgb565>::builder()
                .gauge_type(GaugeType::Custom {
                    start_angle,
                    end_angle,
                })
                .build()
                .unwrap();
            let (from, _) = chart.zone_angles(&chart.style.threshold_zones[0]).unwrap();
            let (_, to) = chart.zone_angles(&chart.style.threshold_zones[2]).unwrap();
            assert!(from >= start_angle && to <= end_angle, "{from}..{to}");
        }
    }

    /// The default hub, radius 5, is three rectangles, the widest first.
    #[test]
    fn test_default_hub_is_three_rectangles() {
        let mut hub = HubFrame::new();
        GaugeChart::<Rgb565>::new()
            .draw_center_hub(Point::new(48, 48), &mut hub)
            .unwrap();
        let rect = |x, y, w, h| Rectangle::new(Point::new(x, y), Size::new(w, h));
        assert_eq!(
            hub.fills,
            [rect(43, 46, 10, 4), rect(44, 44, 8, 8), rect(46, 43, 4, 10)]
        );
    }
}
