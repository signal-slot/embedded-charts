//! Box plot chart: min, quartiles, median and max per category.
//!
//! The chart is drawn vertically. Every category gets an evenly spaced slot;
//! the value axis maps the data range (or a fixed range) onto the viewport
//! after margins. Each category shows a box from `q1` to `q3`, a median line,
//! whiskers to `min` and `max`, and whisker caps. No axes or labels are drawn.
//!
//! A slot is the plot width divided by the number of categories, rounded down.
//! Pixels left over lie to the right of the last slot: no box or whisker is
//! drawn there, but a whisker cap wider than its slot can reach into them. The
//! bottom of the range is the last row of the plot area and the top is the
//! first. If all of an automatic range is one value `v`, the range `v` to
//! `v + 1` is drawn, which puts `v` on the last row. Nothing is drawn in row or
//! column `i32::MAX`.
//!
//! # Dark displays
//!
//! With the default colours only the median lines are visible on a black
//! one-bit display (a box one row high has none and vanishes), and the black
//! whiskers and caps are invisible on any black background. Set the box, median
//! and whisker colours for such a display.
//!
//! # Boxes one row high
//!
//! The median line is one row high and as wide as the box. Over a box that is
//! itself one row high it would leave nothing of the box, and with the default
//! white median on a white background the category would vanish. Such a row is
//! therefore drawn in the box colour only, without the median line. The row
//! still shows where the median is.
//!
//! This goes by the height of the box as drawn: `q1` and `q3` may be equal or
//! only round to the same row, the plot may be one row high, or a fixed
//! [`value_range`](BoxPlotChartBuilder::value_range) may have cut a taller box
//! down to the edge row. Boxes of two or more rows keep their median line. A
//! median that lies on another row than the box (possible only with unordered
//! public fields) is drawn too.
//!
//! # Whisker caps
//!
//! A cap is [`cap_width`](BoxPlotChartBuilder::cap_width) pixels wide, centred
//! on its whisker, and cut at the left and right edges of the plot area (the
//! viewport after margins), so it never reaches into the margins or past the
//! viewport. It is not limited to its category slot: a cap wider than the slot
//! overlaps the neighbouring slots.
//!
//! # Values outside a fixed range
//!
//! A range derived from the data holds every `min` and `max`. A `q1`, `median`
//! or `q3` outside the range drawn (possible only with unordered public fields)
//! is drawn on its edge. With a fixed
//! [`value_range`](BoxPlotChartBuilder::value_range), values outside it are
//! clipped, never drawn as if they lay on its edge:
//!
//! - a whisker is cut at the plot edge;
//! - a whisker cap is not drawn if its value (`min` or `max`) is outside;
//! - the box is cut at the plot edge;
//! - the median line is drawn only if the median is inside (and not over a box
//!   cut down to one row, see above);
//! - a category completely outside draws nothing but keeps its slot.
//!
//! Values exactly on the range limits count as inside. Nothing marks a clipped
//! value.
//!
//! # Statistics that are not finite
//!
//! The fields of [`BoxPlotStats`] are public, so they can hold NaN or infinity.
//! Such a category is not drawn and is left out of the automatic range, but
//! keeps its slot.
//!
//! All storage is `heapless` and only basic `f32` arithmetic is used, so the
//! module works without an allocator and with every math backend.
//!
//! # Quartile method
//!
//! [`BoxPlotStats::from_sorted`] uses linear interpolation between closest
//! ranks (the "type 7" method, as in NumPy's default and Excel's
//! `QUARTILE.INC`): the `p`-quantile of `n` sorted samples sits at position
//! `p * (n - 1)` and is interpolated between its two neighbours. `min` and
//! `max` are the first and last sample; whiskers always reach them.
//!
//! # Example
//!
//! ```
//! use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let mut data = BoxPlotData::<8>::new();
//! let mut samples = [4.0, 1.0, 3.0, 2.0, 5.0];
//! data.push(BoxPlotStats::from_samples(&mut samples).unwrap()).unwrap();
//! let chart: BoxPlotChart<Rgb565> = BoxPlotChart::builder().build().unwrap();
//! # let _ = (chart, data);
//! ```

use crate::chart::traits::{ChartConfig, Margins};
use crate::error::{ChartError, ChartResult};
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use heapless::Vec;

/// Five-number summary of one category.
///
/// The fields are public: the order that [`new`](Self::new) requires is not
/// checked again when a value is changed or built directly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxPlotStats {
    /// Smallest value (lower whisker end)
    pub min: f32,
    /// First quartile (box bottom)
    pub q1: f32,
    /// Median (line inside the box)
    pub median: f32,
    /// Third quartile (box top)
    pub q3: f32,
    /// Largest value (upper whisker end)
    pub max: f32,
}

impl BoxPlotStats {
    /// Create validated stats. Requires finite values with
    /// `min <= q1 <= median <= q3 <= max`, otherwise
    /// [`ChartError::InvalidData`] is returned.
    pub fn new(min: f32, q1: f32, median: f32, q3: f32, max: f32) -> ChartResult<Self> {
        let finite = f32::is_finite;
        if !(finite(min) && finite(q1) && finite(median) && finite(q3) && finite(max)) {
            return Err(ChartError::InvalidData);
        }
        if min <= q1 && q1 <= median && median <= q3 && q3 <= max {
            Ok(Self {
                min,
                q1,
                median,
                q3,
                max,
            })
        } else {
            Err(ChartError::InvalidData)
        }
    }

    /// Compute stats from an already ascending-sorted slice (see the module
    /// docs for the quartile method).
    ///
    /// Returns [`ChartError::InsufficientData`] for an empty slice and
    /// [`ChartError::InvalidData`] for non-finite or unsorted input.
    pub fn from_sorted(sorted: &[f32]) -> ChartResult<Self> {
        let n = sorted.len();
        if n == 0 {
            return Err(ChartError::InsufficientData);
        }
        let mut prev = sorted[0];
        for &v in sorted {
            if !v.is_finite() || v < prev {
                return Err(ChartError::InvalidData);
            }
            prev = v;
        }
        Self::summary(sorted)
    }

    /// The stats of finite, sorted, non-empty samples.
    fn summary(sorted: &[f32]) -> ChartResult<Self> {
        let n = sorted.len();
        Self::new(
            sorted[0],
            quantile(sorted, 0.25),
            quantile(sorted, 0.5),
            quantile(sorted, 0.75),
            sorted[n - 1],
        )
    }

    /// Sort `samples` in place (insertion sort, no allocation) and compute
    /// the stats from them. NaN or infinite samples yield
    /// [`ChartError::InvalidData`], and an empty slice
    /// [`ChartError::InsufficientData`]; the slice is then left as it was.
    pub fn from_samples(samples: &mut [f32]) -> ChartResult<Self> {
        if samples.iter().any(|v| !v.is_finite()) {
            return Err(ChartError::InvalidData);
        }
        for i in 1..samples.len() {
            let key = samples[i];
            let mut j = i;
            while j > 0 && samples[j - 1] > key {
                samples[j] = samples[j - 1];
                j -= 1;
            }
            samples[j] = key;
        }
        if samples.is_empty() {
            return Err(ChartError::InsufficientData);
        }
        Self::summary(samples)
    }
}

/// True if all five statistics are finite; only such a category is drawn.
fn is_usable(s: &BoxPlotStats) -> bool {
    [s.min, s.q1, s.median, s.q3, s.max]
        .iter()
        .all(|v| v.is_finite())
}

/// Linear-interpolation quantile of a non-empty sorted slice.
fn quantile(sorted: &[f32], p: f32) -> f32 {
    let pos = p * (sorted.len() - 1) as f32;
    let lo = pos as usize; // pos >= 0, truncation == floor
    let frac = pos - lo as f32;
    if lo + 1 >= sorted.len() {
        sorted[sorted.len() - 1]
    } else {
        let (a, b) = (sorted[lo], sorted[lo + 1]);
        let diff = b - a;
        if diff.is_finite() {
            a + diff * frac
        } else {
            // `a` and `b` have opposite signs, so neither term nor their sum
            // overflows.
            a * (1.0 - frac) + b * frac
        }
    }
}

/// Heapless collection of box plot stats, one per category.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxPlotData<const N: usize> {
    stats: Vec<BoxPlotStats, N>,
}

impl<const N: usize> BoxPlotData<N> {
    /// Create an empty data set.
    pub const fn new() -> Self {
        Self { stats: Vec::new() }
    }

    /// Append a category; [`ChartError::MemoryFull`] when full.
    pub fn push(&mut self, stats: BoxPlotStats) -> ChartResult<()> {
        self.stats.push(stats).map_err(|_| ChartError::MemoryFull)
    }

    /// Number of categories.
    pub fn len(&self) -> usize {
        self.stats.len()
    }

    /// True when there are no categories.
    pub fn is_empty(&self) -> bool {
        self.stats.is_empty()
    }

    /// Stats of category `index`.
    pub fn get(&self, index: usize) -> Option<&BoxPlotStats> {
        self.stats.get(index)
    }

    /// Iterate over the categories.
    pub fn iter(&self) -> core::slice::Iter<'_, BoxPlotStats> {
        self.stats.iter()
    }

    /// Remove all categories.
    pub fn clear(&mut self) {
        self.stats.clear();
    }
}

impl<const N: usize> Default for BoxPlotData<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// How the box width is chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoxWidth {
    /// Fixed width in pixels. A box is at least 1 pixel wide and at most the
    /// slot width minus [`spacing`](BoxPlotStyle::spacing).
    Fixed(u32),
    /// Fraction (0.0..=1.0) of the category slot width, rounded to the nearest
    /// pixel and then limited like [`Fixed`](Self::Fixed)
    Fraction(f32),
}

/// Visual style of a box plot.
///
/// The default is a steel blue box, a white median, black whiskers,
/// `Fraction(0.6)`, a cap width of 5 and a spacing of 2. A chart is configured
/// through [`BoxPlotChartBuilder`]; no method takes a `BoxPlotStyle`, and
/// [`BoxPlotChart::style`] only reads it.
#[derive(Debug, Clone, Copy)]
pub struct BoxPlotStyle<C: PixelColor> {
    /// Box fill colour
    pub box_color: C,
    /// Median line colour (the line is left out on a box one row high)
    pub median_color: C,
    /// Whisker and cap colour
    pub whisker_color: C,
    /// Box width
    pub box_width: BoxWidth,
    /// Whisker cap width in pixels (0 disables caps). A cap is centred on its
    /// whisker and cut at the edges of the plot area; it may be wider than its
    /// category slot and then overlaps the neighbouring slots.
    pub cap_width: u32,
    /// Pixels taken off the slot width to give the widest box allowed. It
    /// changes nothing while the requested width is no wider than that. A box
    /// stays at least 1 pixel wide, so the gap between boxes is smaller than
    /// this if the slot is not wider than it.
    pub spacing: u32,
}

impl<C: PixelColor + From<Rgb565>> Default for BoxPlotStyle<C> {
    fn default() -> Self {
        Self {
            box_color: Rgb565::CSS_STEEL_BLUE.into(),
            median_color: Rgb565::WHITE.into(),
            whisker_color: Rgb565::BLACK.into(),
            box_width: BoxWidth::Fraction(0.6),
            cap_width: 5,
            spacing: 2,
        }
    }
}

/// Vertical box plot chart.
#[derive(Debug, Clone)]
pub struct BoxPlotChart<C: PixelColor> {
    style: BoxPlotStyle<C>,
    config: ChartConfig<C>,
    value_range: Option<(f32, f32)>,
}

impl<C: PixelColor + From<Rgb565>> BoxPlotChart<C> {
    /// Create a chart with default style, margins of 10 pixels on every side,
    /// no background colour and the value range taken from the data.
    pub fn new() -> Self {
        Self {
            style: BoxPlotStyle::default(),
            config: ChartConfig::default(),
            value_range: None,
        }
    }

    /// Start building a chart.
    pub fn builder() -> BoxPlotChartBuilder<C> {
        BoxPlotChartBuilder::new()
    }

    /// Current style.
    pub fn style(&self) -> &BoxPlotStyle<C> {
        &self.style
    }

    /// Fixed value range, if any.
    pub fn value_range(&self) -> Option<(f32, f32)> {
        self.value_range
    }

    /// Draw `data` into `viewport` of `target`.
    ///
    /// A category with a NaN or infinite statistic (possible through the public
    /// fields of [`BoxPlotStats`]) is not drawn and does not count towards the
    /// automatic range, but keeps its slot.
    ///
    /// If the margins leave no plot area, only the background is painted and
    /// `Ok` is returned.
    ///
    /// Positions past `i32::MAX` cannot be drawn. If the last row of the plot
    /// area lies there, no box is drawn; a category whose centre lies there,
    /// and every later one, is left out.
    ///
    /// # Errors
    ///
    /// The first three are found before anything is painted.
    ///
    /// - [`ChartError::InsufficientData`]: `data` is empty.
    /// - [`ChartError::InvalidData`]: no category has five finite statistics.
    /// - [`ChartError::InvalidConfiguration`]: the plot area is narrower in
    ///   pixels than there are categories.
    /// - [`ChartError::RenderingError`]: `target` reported an error; part of
    ///   the chart may have been painted.
    pub fn draw<const N: usize, D>(
        &self,
        data: &BoxPlotData<N>,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        self.draw_stats(&data.stats, viewport, target)
    }

    /// [`draw`](Self::draw) without the capacity, so that data sets of several
    /// capacities share one copy of the code.
    fn draw_stats<D>(
        &self,
        data: &[BoxPlotStats],
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if data.is_empty() {
            return Err(ChartError::InsufficientData);
        }
        let Some(first) = data.iter().find(|s| is_usable(s)) else {
            return Err(ChartError::InvalidData);
        };
        let area = self.config.margins.apply_to(viewport);
        let no_area = area.size.width == 0 || area.size.height == 0;
        // Checked before painting, so that a failed call leaves the target as it was.
        let slot_w = area.size.width / data.len() as u32;
        if !no_area && slot_w == 0 {
            return Err(ChartError::InvalidConfiguration);
        }
        if let Some(bg) = self.config.background_color {
            fill(target, viewport.top_left, viewport.size, bg)?;
        }
        if no_area {
            return Ok(());
        }

        let (lo, mut hi) = match self.value_range {
            Some(r) => r,
            None => {
                let mut lo = first.min;
                let mut hi = first.max;
                for s in data.iter().filter(|s| is_usable(s)) {
                    if s.min < lo {
                        lo = s.min;
                    }
                    if s.max > hi {
                        hi = s.max;
                    }
                }
                (lo, hi)
            }
        };
        if hi <= lo {
            hi = lo + 1.0;
        }

        let h = area.size.height;
        // Rows are counted from the last one. If that is past `i32::MAX`, they
        // cannot be placed: nothing more to draw.
        let Some(bottom) = area.top_left.y.checked_add_unsigned(h - 1) else {
            return Ok(());
        };
        let span = (h - 1) as f32;
        // `hi - lo` overflows for a range wider than `f32::MAX`. Halving every
        // term keeps the ratio and brings the differences back in range.
        let range = hi - lo;
        let wide = !range.is_finite();
        let map_y = |v: f32| -> i32 {
            let t = if wide {
                (v * 0.5 - lo * 0.5) / (hi * 0.5 - lo * 0.5)
            } else {
                (v - lo) / range
            }
            .clamp(0.0, 1.0);
            // `span` rounds up in a plot of more than 2^24 rows. The offset can
            // pass `i32::MAX`; the result is a row of the plot all the same.
            bottom.wrapping_sub_unsigned(((t * span + 0.5) as u32).min(h - 1))
        };

        // Only a fixed range can leave values outside (see the module docs).
        // -1 below it, 1 above it, 0 inside.
        let side = |v: f32| match self.value_range {
            Some((lo, _)) if v < lo => -1i8,
            Some((_, hi)) if v > hi => 1,
            _ => 0,
        };
        // True if nothing between two values on these sides is inside the range.
        let outside = |a: i8, b: i8| a != 0 && a == b;
        // Rows from `from` down to, but without, `to`, and one more for `to`
        // itself if `with_to`; none if `to` is above `from`. In `u32`: a plot can
        // be more than `i32::MAX` rows high.
        let rows = |from: i32, to: i32, with_to: bool| {
            if to >= from {
                from.abs_diff(to) + u32::from(with_to)
            } else {
                0
            }
        };

        let max_box = slot_w.saturating_sub(self.style.spacing).max(1);
        let box_w = match self.style.box_width {
            BoxWidth::Fixed(px) => px,
            BoxWidth::Fraction(f) => (f * slot_w as f32 + 0.5) as u32,
        }
        .clamp(1, max_box);
        let cap_w = self.style.cap_width;

        for (i, s) in data.iter().enumerate() {
            if !is_usable(s) {
                continue;
            }
            // Past `i32::MAX`, as is every later box: they cannot be placed.
            let offset = i as u32 * slot_w + slot_w / 2;
            let Some(cx) = area.top_left.x.checked_add_unsigned(offset) else {
                break;
            };
            let [(y_max, max), (y_q3, q3), (y_med, median), (y_q1, q1), (y_min, min)] =
                [s.max, s.q3, s.median, s.q1, s.min].map(|v| (map_y(v), side(v)));
            let wc = self.style.whisker_color;
            // Whiskers (outside the box only). The row at a box end belongs to
            // the box, unless that end is beyond the range and the box stops
            // short of the edge row (or is not drawn at all).
            let upper = rows(y_max, y_q3, q3 < 0);
            if upper > 0 && !outside(q3, max) {
                fill(target, Point::new(cx, y_max), Size::new(1, upper), wc)?;
            }
            let lower = rows(y_q1, y_min, q1 > 0);
            if lower > 0 && !outside(min, q1) {
                let start = y_q1.saturating_add(i32::from(q1 <= 0));
                fill(target, Point::new(cx, start), Size::new(1, lower), wc)?;
            }
            // Caps
            // Cut at the plot edges: `offset` columns lie left of the whisker.
            let before = (cap_w / 2).min(offset);
            let w = before + (cap_w - cap_w / 2).min(area.size.width - offset);
            if w > 0 {
                let x = cx.wrapping_sub_unsigned(before);
                for (side, y) in [(max, y_max), (min, y_min)] {
                    if side == 0 {
                        fill(target, Point::new(x, y), Size::new(w, 1), wc)?;
                    }
                }
            }
            // Box and median (unordered quartiles still give a positive height)
            let bx = cx.saturating_sub((box_w / 2).min(i32::MAX as u32) as i32);
            let (box_top, box_bottom) = if y_q3 <= y_q1 {
                (y_q3, y_q1)
            } else {
                (y_q1, y_q3)
            };
            let box_drawn = !outside(q1, q3);
            if box_drawn {
                fill(
                    target,
                    Point::new(bx, box_top),
                    Size::new(box_w, box_top.abs_diff(box_bottom) + 1),
                    self.style.box_color,
                )?;
            }
            // The median line would hide all of a box one row high.
            let hides_box = box_drawn && box_top == box_bottom && y_med == box_top;
            if median == 0 && !hides_box {
                fill(
                    target,
                    Point::new(bx, y_med),
                    Size::new(box_w, 1),
                    self.style.median_color,
                )?;
            }
        }
        Ok(())
    }
}

/// The part of the `len` pixels from `start` that embedded-graphics can add up
/// in `i32`: it ends at `i32::MAX`, and one still too long starts no earlier
/// than the target, at `screen`.
fn fill_span(start: i32, len: u32, screen: i32) -> (i32, u32) {
    const MAX: u32 = i32::MAX as u32;
    let end = start.saturating_add_unsigned(len);
    let start = if len > MAX { start.max(screen) } else { start };
    if end <= start {
        return (start, 0);
    }
    (start, end.abs_diff(start).min(MAX))
}

fn fill<C: PixelColor, D: DrawTarget<Color = C>>(
    target: &mut D,
    top_left: Point,
    size: Size,
    color: C,
) -> ChartResult<()> {
    let screen = target.bounding_box().top_left;
    let (x, width) = fill_span(top_left.x, size.width, screen.x);
    let (y, height) = fill_span(top_left.y, size.height, screen.y);
    if width == 0 || height == 0 {
        return Ok(());
    }
    Rectangle::new(Point::new(x, y), Size::new(width, height))
        .into_styled(PrimitiveStyle::with_fill(color))
        .draw(target)
        .map_err(|_| ChartError::RenderingError)
}

impl<C: PixelColor + From<Rgb565>> Default for BoxPlotChart<C> {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for [`BoxPlotChart`].
#[derive(Debug, Clone)]
pub struct BoxPlotChartBuilder<C: PixelColor> {
    style: BoxPlotStyle<C>,
    config: ChartConfig<C>,
    value_range: Option<(f32, f32)>,
}

impl<C: PixelColor + From<Rgb565>> BoxPlotChartBuilder<C> {
    /// Create a builder with default style.
    pub fn new() -> Self {
        Self {
            style: BoxPlotStyle::default(),
            config: ChartConfig::default(),
            value_range: None,
        }
    }

    /// Set the box fill colour.
    pub fn box_color(mut self, color: C) -> Self {
        self.style.box_color = color;
        self
    }

    /// Set the median line colour.
    pub fn median_color(mut self, color: C) -> Self {
        self.style.median_color = color;
        self
    }

    /// Set the whisker and cap colour.
    pub fn whisker_color(mut self, color: C) -> Self {
        self.style.whisker_color = color;
        self
    }

    /// Use a fixed box width in pixels, limited as described for
    /// [`BoxWidth::Fixed`]. Replaces a width fraction.
    pub fn box_width_px(mut self, width: u32) -> Self {
        self.style.box_width = BoxWidth::Fixed(width);
        self
    }

    /// Use a box width relative to the category slot (0.0..=1.0), limited as
    /// described for [`BoxWidth::Fraction`]. Replaces a fixed width.
    pub fn box_width_fraction(mut self, fraction: f32) -> Self {
        self.style.box_width = BoxWidth::Fraction(fraction);
        self
    }

    /// Set the whisker cap width in pixels (0 disables caps).
    ///
    /// A cap is centred on its whisker and cut at the edges of the plot area
    /// (the viewport after margins). It is not limited to its category slot: a
    /// cap wider than the slot overlaps the neighbouring slots.
    pub fn cap_width(mut self, width: u32) -> Self {
        self.style.cap_width = width;
        self
    }

    /// Limit the box width to the slot width minus `spacing`; see
    /// [`BoxPlotStyle::spacing`].
    pub fn spacing(mut self, spacing: u32) -> Self {
        self.style.spacing = spacing;
        self
    }

    /// Use a fixed value range instead of deriving it from the data.
    ///
    /// Values outside it are clipped: whiskers and boxes are cut at the plot
    /// edge, a cap or median line whose value is outside is not drawn, and a
    /// category completely outside draws nothing but keeps its slot. Values on
    /// the limits are inside.
    pub fn value_range(mut self, min: f32, max: f32) -> Self {
        self.value_range = Some((min, max));
        self
    }

    /// Set the margins around the plot area (default: 10 pixels on every side).
    pub fn margins(mut self, margins: Margins) -> Self {
        self.config.margins = margins;
        self
    }

    /// Set the background colour, painted over the whole viewport, margins
    /// included. By default no background is painted.
    pub fn background_color(mut self, color: C) -> Self {
        self.config.background_color = Some(color);
        self
    }

    /// Build the chart. A fixed range must be finite with `min < max`
    /// ([`ChartError::InvalidRange`]); a fraction must lie in `0.0..=1.0`
    /// ([`ChartError::InvalidConfiguration`]).
    pub fn build(self) -> ChartResult<BoxPlotChart<C>> {
        if let Some((lo, hi)) = self.value_range {
            let finite = f32::is_finite;
            if !(finite(lo) && finite(hi) && lo < hi) {
                return Err(ChartError::InvalidRange);
            }
        }
        if let BoxWidth::Fraction(f) = self.style.box_width {
            if !(0.0..=1.0).contains(&f) {
                return Err(ChartError::InvalidConfiguration);
            }
        }
        Ok(BoxPlotChart {
            style: self.style,
            config: self.config,
            value_range: self.value_range,
        })
    }
}

impl<C: PixelColor + From<Rgb565>> Default for BoxPlotChartBuilder<C> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::mock_display::MockDisplay;

    const B: Rgb565 = Rgb565::BLUE;
    const M: Rgb565 = Rgb565::RED;
    const W: Rgb565 = Rgb565::BLACK;

    fn chart() -> BoxPlotChart<Rgb565> {
        BoxPlotChart::builder()
            .box_color(B)
            .median_color(M)
            .whisker_color(W)
            .box_width_px(5)
            .cap_width(3)
            .spacing(0)
            .value_range(0.0, 10.0)
            .margins(Margins::all(0))
            .build()
            .unwrap()
    }

    fn render<const N: usize>(data: &BoxPlotData<N>, w: u32) -> MockDisplay<Rgb565> {
        let mut d = MockDisplay::new();
        d.set_allow_overdraw(true);
        chart()
            .draw(
                data,
                Rectangle::new(Point::zero(), Size::new(w, 11)),
                &mut d,
            )
            .unwrap();
        d
    }

    fn row(d: &MockDisplay<Rgb565>, y: i32, w: i32) -> std::string::String {
        (0..w)
            .map(|x| match d.get_pixel(Point::new(x, y)) {
                None => '.',
                Some(c) if c == B => 'B',
                Some(c) if c == M => 'M',
                Some(_) => 'W',
            })
            .collect()
    }

    #[test]
    fn single_category_pixels() {
        let mut data = BoxPlotData::<4>::new();
        data.push(BoxPlotStats::new(1.0, 3.0, 5.0, 7.0, 9.0).unwrap())
            .unwrap();
        let d = render(&data, 11);
        let expected = [
            "...........",
            "....WWW....",
            ".....W.....",
            "...BBBBB...",
            "...BBBBB...",
            "...MMMMM...",
            "...BBBBB...",
            "...BBBBB...",
            ".....W.....",
            "....WWW....",
            "...........",
        ];
        for (y, e) in expected.iter().enumerate() {
            assert_eq!(row(&d, y as i32, 11), *e, "row {y}");
        }
    }

    #[test]
    fn two_categories_pixels() {
        let mut data = BoxPlotData::<4>::new();
        data.push(BoxPlotStats::new(1.0, 3.0, 5.0, 7.0, 9.0).unwrap())
            .unwrap();
        data.push(BoxPlotStats::new(0.0, 2.0, 4.0, 6.0, 10.0).unwrap())
            .unwrap();
        let d = render(&data, 22);
        // Second slot is centred on x = 16: box 14..=18, caps 15..=17.
        assert_eq!(row(&d, 0, 22), "...............WWW....");
        assert_eq!(d.get_pixel(Point::new(16, 1)), Some(W));
        assert_eq!(d.get_pixel(Point::new(14, 4)), Some(B));
        assert_eq!(d.get_pixel(Point::new(18, 6)), Some(M)); // median 4 -> y 6
        assert_eq!(d.get_pixel(Point::new(13, 6)), None);
        assert_eq!(d.get_pixel(Point::new(16, 10)), Some(W)); // min cap
                                                              // First box unchanged
        assert_eq!(row(&d, 5, 11), "...MMMMM...");
    }

    #[test]
    fn quartiles_odd_and_even() {
        let s = BoxPlotStats::from_sorted(&[1.0, 2.0, 3.0, 4.0, 5.0]).unwrap();
        assert_eq!(s, BoxPlotStats::new(1.0, 2.0, 3.0, 4.0, 5.0).unwrap());
        let s = BoxPlotStats::from_sorted(&[1.0, 2.0, 3.0, 4.0]).unwrap();
        assert_eq!(s, BoxPlotStats::new(1.0, 1.75, 2.5, 3.25, 4.0).unwrap());
        let s = BoxPlotStats::from_sorted(&[7.0]).unwrap();
        assert_eq!(s, BoxPlotStats::new(7.0, 7.0, 7.0, 7.0, 7.0).unwrap());
    }

    #[test]
    fn from_samples_sorts() {
        let mut v = [5.0, 1.0, 4.0, 2.0, 3.0];
        let s = BoxPlotStats::from_samples(&mut v).unwrap();
        assert_eq!(v, [1.0, 2.0, 3.0, 4.0, 5.0]);
        assert_eq!(s.median, 3.0);
    }

    #[test]
    fn rejects_invalid() {
        assert_eq!(
            BoxPlotStats::new(2.0, 1.0, 3.0, 4.0, 5.0),
            Err(ChartError::InvalidData)
        );
        assert_eq!(
            BoxPlotStats::new(1.0, 2.0, 3.0, 4.0, f32::NAN),
            Err(ChartError::InvalidData)
        );
        assert_eq!(
            BoxPlotStats::from_sorted(&[]),
            Err(ChartError::InsufficientData)
        );
        assert_eq!(
            BoxPlotStats::from_sorted(&[2.0, 1.0]),
            Err(ChartError::InvalidData)
        );
        assert_eq!(
            BoxPlotStats::from_samples(&mut [1.0, f32::INFINITY]),
            Err(ChartError::InvalidData)
        );
        assert!(BoxPlotChart::<Rgb565>::builder()
            .value_range(3.0, 3.0)
            .build()
            .is_err());
    }

    #[test]
    fn empty_data_and_capacity() {
        let data = BoxPlotData::<2>::new();
        let mut d = MockDisplay::<Rgb565>::new();
        let r = chart().draw(
            &data,
            Rectangle::new(Point::zero(), Size::new(11, 11)),
            &mut d,
        );
        assert_eq!(r, Err(ChartError::InsufficientData));
        let mut data = BoxPlotData::<1>::new();
        let s = BoxPlotStats::new(0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
        data.push(s).unwrap();
        assert_eq!(data.push(s), Err(ChartError::MemoryFull));
    }
}
