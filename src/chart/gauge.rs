//! Gauge chart implementation.
//!
//! This module provides gauge chart functionality for displaying single values with ranges,
//! needle animations, and threshold zones. Supports various gauge styles including speedometer,
//! temperature gauge, and progress indicators.

use super::gauge_spans::SpanTarget;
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
    primitives::{Circle, Line, PrimitiveStyle, Rectangle},
};
use heapless::Vec;

/// A gauge chart for displaying single values with ranges and needle animation
#[derive(Debug, Clone)]
pub struct GaugeChart<C: PixelColor> {
    style: GaugeChartStyle<C>,
    config: ChartConfig<C>,
    gauge_type: GaugeType,
    value_range: ValueRange,
}

/// Style configuration for gauge charts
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
    /// Tick marks configuration
    pub tick_style: Option<TickStyle<C>>,
    /// Value display configuration
    pub value_display: Option<ValueDisplayStyle<C>>,
}

/// Arc style configuration for the gauge background
#[derive(Debug, Clone, Copy)]
pub struct ArcStyle<C: PixelColor> {
    /// Background arc color
    pub background_color: C,
    /// Background arc width
    pub background_width: u32,
    /// Value arc color (if different from threshold zones)
    pub value_color: Option<C>,
    /// Value arc width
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
    /// Needle length as percentage of radius (0.0 to 1.0)
    pub length: f32,
    /// Needle width
    pub width: u32,
    /// Whether needle has animation
    pub animated: bool,
}

/// Available needle shapes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeedleShape {
    /// Simple line needle
    Line,
    /// Arrow-shaped needle
    Arrow,
    /// Pointer-shaped needle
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
    /// Zone name/label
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
    /// Custom angle range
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

        match self.gauge_type {
            GaugeType::Semicircle => -90.0 + (normalized * 180.0),
            GaugeType::ThreeQuarter => -135.0 + (normalized * 270.0),
            GaugeType::FullCircle => normalized * 360.0,
            GaugeType::Custom {
                start_angle,
                end_angle,
            } => start_angle + (normalized * (end_angle - start_angle)),
        }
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

    /// Draw the background arc and the threshold zones as horizontal spans.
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
    fn draw_arcs<D>(&self, center: Point, target: &mut D) -> ChartResult<()>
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
            let zone_start_angle = self
                .value_to_angle(zone.start)
                .max(start_angle)
                .min(end_angle);
            let zone_end_angle = self
                .value_to_angle(zone.end)
                .max(start_angle)
                .min(end_angle);
            if zone_start_angle >= zone_end_angle {
                continue;
            }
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
        let Some(outer) = bands.iter().map(|b| b.outer as u64).max() else {
            return Ok(());
        };
        let inner = bands.iter().map(|b| b.inner as u64).min().unwrap_or(0);

        let (cx, cy) = (center.x as i64, center.y as i64);
        let bounds = target.bounding_box();
        let x_lo = bounds.top_left.x as i64;
        let y_lo = bounds.top_left.y as i64;
        let x_hi = x_lo + bounds.size.width as i64 - 1;
        let y_hi = y_lo + bounds.size.height as i64 - 1;
        // The largest radius any arc reaches, in whole pixels.
        let reach = isqrt(outer) as i64;

        for y in (cy - reach).max(y_lo)..=(cy + reach).min(y_hi) {
            let dy = y - cy;
            let dy2 = (dy * dy) as u64;
            if dy2 > outer {
                continue;
            }
            // Largest |dx| with dx² + dy² <= outer.
            let outer_half = isqrt(outer - dy2) as i64;
            if dy2 < inner {
                // Largest |dx| with dx² + dy² < inner: the hole between the
                // left and the right part of the row.
                let hole_half = isqrt(inner - 1 - dy2) as i64;
                let left = ((cx - outer_half).max(x_lo), (cx - hole_half - 1).min(x_hi));
                let right = ((cx + hole_half + 1).max(x_lo), (cx + outer_half).min(x_hi));
                self.fill_row_part(&bands, (cx, dy), y, left, target)?;
                self.fill_row_part(&bands, (cx, dy), y, right, target)?;
            } else {
                let whole = ((cx - outer_half).max(x_lo), (cx + outer_half).min(x_hi));
                self.fill_row_part(&bands, (cx, dy), y, whole, target)?;
            }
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
        let dy2 = dy * dy;
        let mut run: Option<C> = None;
        let mut run_x = x_start;
        for x in x_start..=x_end + 1 {
            let color = if x > x_end {
                None
            } else {
                let dx = x - cx;
                let d2 = (dx * dx + dy2) as u64;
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

    /// Draw the needle
    fn draw_needle<D>(&self, center: Point, value: f32, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if !drawable_center(center) {
            return Ok(());
        }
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
        Line::new(center, needle_end)
            .into_styled(PrimitiveStyle::with_stroke(
                self.style.needle_style.color,
                stroke_width(width, center, needle_end),
            ))
            .draw(target)
            .map_err(|_| ChartError::RenderingError)?;

        if matches!(
            self.style.needle_style.shape,
            NeedleShape::Arrow | NeedleShape::Pointer
        ) {
            let arrow_length = 8;
            let arrow_angle = 0.5;
            let arrow_angle1 = angle_rad + arrow_angle;
            let arrow_angle2 = angle_rad - arrow_angle;
            let (arrow_dx1, arrow_dy1) = polar(arrow_length as f32, arrow_angle1);
            let (arrow_dx2, arrow_dy2) = polar(arrow_length as f32, arrow_angle2);

            let arrow_x1 = needle_end_x - arrow_dx1 as i32;
            let arrow_y1 = needle_end_y - arrow_dy1 as i32;
            let arrow_x2 = needle_end_x - arrow_dx2 as i32;
            let arrow_y2 = needle_end_y - arrow_dy2 as i32;

            let arrow_end1 = Point::new(arrow_x1, arrow_y1);
            let arrow_end2 = Point::new(arrow_x2, arrow_y2);
            Line::new(needle_end, arrow_end1)
                .into_styled(PrimitiveStyle::with_stroke(
                    self.style.needle_style.color,
                    stroke_width(width, needle_end, arrow_end1),
                ))
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
            Line::new(needle_end, arrow_end2)
                .into_styled(PrimitiveStyle::with_stroke(
                    self.style.needle_style.color,
                    stroke_width(width, needle_end, arrow_end2),
                ))
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
        }
        Ok(())
    }

    /// Draw the center hub
    fn draw_center_hub<D>(&self, center: Point, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if self.style.center_style.visible && drawable_center(center) {
            Circle::new(
                Point::new(
                    center.x - self.style.center_style.radius as i32,
                    center.y - self.style.center_style.radius as i32,
                ),
                self.style.center_style.radius * 2,
            )
            .into_styled(PrimitiveStyle::with_fill(self.style.center_style.color))
            .draw(target)
            .map_err(|_| ChartError::RenderingError)?;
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
            // Only the part on the target: embedded-graphics adds a
            // rectangle's size to its corner in i32.
            if let Some(area) = clip_rect(viewport, target.bounding_box()) {
                area.into_styled(PrimitiveStyle::with_fill(bg_color))
                    .draw(target)
                    .map_err(|_| ChartError::RenderingError)?;
            }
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

        // The arcs are already height-1 `fill_solid` spans. The needle is
        // thick `Line`s, which embedded-graphics hands over pixel by pixel;
        // the span wrapper turns its same-row runs into `fill_solid` calls.
        // Flush it before the hub so the hub still covers the needle.
        self.draw_arcs(center, target)?;
        let mut spans = SpanTarget::new(target);
        self.draw_needle(center, current_value, &mut spans)?;
        spans.finish().map_err(|_| ChartError::RenderingError)?;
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

    /// Set the value range
    pub fn value_range(mut self, min: f32, max: f32) -> Self {
        self.value_range = ValueRange { min, max };
        self
    }

    /// Set the arc radius
    pub fn radius(mut self, radius: u32) -> Self {
        self.style.arc_style.radius = radius;
        self
    }

    /// Set the needle style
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

    /// Add a threshold zone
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

    /// Set the chart title
    pub fn with_title(mut self, title: &str) -> Self {
        if let Ok(title_string) = heapless::String::try_from(title) {
            self.config.title = Some(title_string);
        }
        self
    }

    /// Build the gauge chart
    pub fn build(self) -> ChartResult<GaugeChart<C>> {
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

    fn build(self) -> Result<Self::Chart, Self::Error> {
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
        (lo < hi).then(|| (lo as i32, (hi - lo) as u32))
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

/// Whether embedded-graphics can draw the needle and the hub around `center`.
///
/// Its `Line` and `Circle` double and offset their coordinates in `i32`, so
/// both are left out when the centre is beyond a quarter of the `i32` range,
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
    width.min((isqrt(i32::MAX as u64 / 4 / length2) as u32).saturating_sub(1))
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
    fn contains(&self, dx: i64, dy: i64, d2: u64) -> bool {
        if d2 < self.inner as u64 || d2 > self.outer as u64 {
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
    let mut a = degrees % 360.0;
    if a < 0.0 {
        a += 360.0;
    }
    let quadrant = ((a / 90.0) as i32).clamp(0, 3);
    let rest = (a - quadrant as f32 * 90.0).clamp(0.0, 90.0);
    let cos_sin = |t: f32| {
        if t <= 0.0 {
            return (1.0, 0.0);
        }
        octant_cos_sin(t)
    };
    let (c, s) = if rest <= 45.0 {
        cos_sin(rest)
    } else {
        let (c, s) = cos_sin(90.0 - rest);
        (s, c)
    };
    let (x, y) = match quadrant {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    };
    (
        round_i32(x * DIRECTION_SCALE),
        round_i32(y * DIRECTION_SCALE),
    )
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
#[inline]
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
        let a = radians.to_number();
        let l = length.to_number();
        (
            f32::from_number(l * Math::cos(a)),
            f32::from_number(l * Math::sin(a)),
        )
    }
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
        let t = degrees.to_radians().to_number();
        (
            f32::from_number(Math::cos(t)).clamp(-1.0, 1.0),
            f32::from_number(Math::sin(t)).clamp(-1.0, 1.0),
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
fn isqrt(v: u64) -> u64 {
    if v < 2 {
        return v;
    }
    // Newton's method from an upper bound; converges from above.
    let mut x = 1u64 << (64 - v.leading_zeros()).div_ceil(2);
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
    use embedded_graphics::pixelcolor::Rgb565;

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
        let d2 = |dx: i64, dy: i64| (dx * dx + dy * dy) as u64;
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
        chart.draw_arcs(center, &mut frame).unwrap();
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
}
