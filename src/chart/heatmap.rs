//! Heatmap chart: a grid of cells coloured through a value-to-colour ramp.
//!
//! The module uses only heapless storage and basic `f32` arithmetic (no
//! `sqrt`, trigonometry or `powf`), so it builds without an allocator and for
//! every math backend.
//!
//! ```
//! use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
//! use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};
//!
//! let ramp = ColorRamp::<BinaryColor, 4>::from_colors(&[BinaryColor::Off, BinaryColor::On])
//!     .unwrap();
//! let chart = HeatmapChart::builder().ramp(ramp).cell_gap(1).build().unwrap();
//! let mut data = HeatmapData::<2, 2>::new();
//! data.set(0, 0, 1.0).unwrap();
//! # let _ = (chart, data, Rectangle::new(Point::zero(), Size::new(5, 5)));
//! ```

use crate::chart::traits::Margins;
use crate::error::{ChartError, ChartResult};
use embedded_graphics::{
    draw_target::DrawTarget, pixelcolor::Rgb888, prelude::*, primitives::Rectangle,
};
use heapless::Vec;

/// A value-to-colour ramp with up to `N` stops.
///
/// Stops are kept sorted by position. A normalised value in `0.0..=1.0` maps to
/// the colour of the last stop at or below it (stepwise), or, for colours that
/// convert to and from RGB, to a linear blend of the two surrounding stops
/// ([`ColorRamp::color_at_blended`]). [`HeatmapChart`] draws stepwise only.
/// `N` is the number of stops the ramp can hold.
///
/// On a one-bit display, a colour ramp from RGB colours converted to
/// `BinaryColor` becomes On or Off by brightness: blue and red are Off, green
/// and yellow On.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorRamp<C, const N: usize> {
    stops: Vec<(f32, C), N>,
}

impl<C: Copy, const N: usize> Default for ColorRamp<C, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Copy, const N: usize> ColorRamp<C, N> {
    /// Create an empty ramp.
    pub const fn new() -> Self {
        Self { stops: Vec::new() }
    }

    /// Create a ramp from colours with evenly spaced stops from 0.0 to 1.0.
    /// A single colour gets one stop at 0.0.
    ///
    /// In the stepwise lookup, the last of two or more colours starts at 1.0:
    /// a chart shows it only for values at or above the top of a range that is
    /// not empty.
    ///
    /// Fails with [`ChartError::InsufficientData`] for an empty slice and
    /// [`ChartError::MemoryFull`] if it has more than `N` colours.
    pub fn from_colors(colors: &[C]) -> ChartResult<Self> {
        if colors.is_empty() {
            return Err(ChartError::InsufficientData);
        }
        if colors.len() > N {
            return Err(ChartError::MemoryFull);
        }
        let mut ramp = Self::new();
        let last = colors.len() - 1;
        for (i, &c) in colors.iter().enumerate() {
            let pos = if last == 0 {
                0.0
            } else {
                i as f32 / last as f32
            };
            ramp.stops
                .push((pos, c))
                .map_err(|_| ChartError::MemoryFull)?;
        }
        Ok(ramp)
    }

    /// Add a stop at `position` (clamped to 0..=1, NaN becomes 0), keeping
    /// stops sorted. Fails with [`ChartError::MemoryFull`] if the ramp already
    /// has `N` stops.
    pub fn add_stop(&mut self, position: f32, color: C) -> ChartResult<()> {
        let pos = clamp01(position);
        let idx = self.stops.iter().take_while(|s| s.0 <= pos).count();
        self.stops
            .insert(idx, (pos, color))
            .map_err(|_| ChartError::MemoryFull)
    }

    /// Builder-style [`add_stop`](Self::add_stop).
    pub fn with_stop(mut self, position: f32, color: C) -> ChartResult<Self> {
        self.add_stop(position, color)?;
        Ok(self)
    }

    /// Number of stops.
    pub fn len(&self) -> usize {
        self.stops.len()
    }

    /// Whether the ramp has no stops.
    pub fn is_empty(&self) -> bool {
        self.stops.is_empty()
    }

    /// The stops as `(position, colour)` pairs.
    pub fn stops(&self) -> &[(f32, C)] {
        &self.stops
    }

    /// Stepwise lookup: colour of the last stop at or below `t` (clamped to
    /// 0..=1, NaN counts as 0; below the first stop gives the first colour).
    /// `None` if empty.
    /// Exactly at a position shared by several stops, the one added last wins.
    pub fn color_at(&self, t: f32) -> Option<C> {
        stop_color(&self.stops, clamp01(t))
    }

    /// Linear blend between the surrounding stops, in integer RGB arithmetic.
    /// `None` if the ramp is empty. Exactly at a position shared by several
    /// stops, the one added first wins, unlike [`color_at`](Self::color_at);
    /// at the last stop's position it is the one added last, unless the first
    /// stop is there too. `t` is clamped as in `color_at`.
    pub fn color_at_blended(&self, t: f32) -> Option<C>
    where
        C: Into<Rgb888> + From<Rgb888>,
    {
        let t = clamp01(t);
        let first = self.stops.first()?;
        let last = self.stops.last()?;
        if t <= first.0 {
            return Some(first.1);
        }
        if t >= last.0 {
            return Some(last.1);
        }
        for w in self.stops.windows(2) {
            let (p0, c0) = w[0];
            let (p1, c1) = w[1];
            if t >= p0 && t <= p1 {
                let span = p1 - p0;
                if span <= 0.0 {
                    return Some(c1);
                }
                let k = (((t - p0) / span) * 256.0) as u32;
                let k = if k > 256 { 256 } else { k };
                let a: Rgb888 = c0.into();
                let b: Rgb888 = c1.into();
                let mix =
                    |x: u8, y: u8| -> u8 { ((x as u32 * (256 - k) + y as u32 * k) / 256) as u8 };
                return Some(C::from(Rgb888::new(
                    mix(a.r(), b.r()),
                    mix(a.g(), b.g()),
                    mix(a.b(), b.b()),
                )));
            }
        }
        Some(last.1)
    }
}

/// The rows of a grid whose rows have `cols` cells; none if `cols` is 0. The
/// drawing code takes the cells as a slice, so that a program with heatmaps of
/// several sizes links it once.
fn rows_of(mut cells: &[f32], cols: usize) -> impl Iterator<Item = &[f32]> {
    core::iter::from_fn(move || {
        let (row, rest) = cells.split_at_checked(cols)?;
        cells = rest;
        (!row.is_empty()).then_some(row)
    })
}

/// Smallest finite value, `None` if there is none.
fn least(cells: &[f32]) -> Option<f32> {
    cells
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(None, |m, v| match m {
            Some(x) if x > v => Some(v),
            None => Some(v),
            least => least,
        })
}

/// Largest finite value, `None` if there is none.
fn greatest(cells: &[f32]) -> Option<f32> {
    cells
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(None, |m, v| match m {
            Some(x) if v > x => Some(v),
            None => Some(v),
            most => most,
        })
}

/// The colour of the last stop at or below `t`, which is in 0..=1.
fn stop_color<C: Copy>(stops: &[(f32, C)], t: f32) -> Option<C> {
    let first = stops.first()?;
    let mut color = first.1;
    for &(pos, c) in stops.iter() {
        if pos > t {
            break;
        }
        color = c;
    }
    Some(color)
}

fn clamp01(v: f32) -> f32 {
    // NaN fails both comparisons and is mapped to 0.
    if v > 1.0 {
        1.0
    } else if v > 0.0 {
        v
    } else {
        0.0
    }
}

/// What [`HeatmapChart::normalize`] finds out about a range before it looks at
/// the value, so that a draw does it once and not for every cell. Two words and
/// a tag, to keep the draw's stack small.
#[derive(Clone, Copy)]
enum ValueScale {
    /// `max <= min` or a NaN difference.
    Flat,
    /// `span` is `max - min`.
    Finite { min: f32, span: f32 },
    /// `max - min` overflows.
    Wide { min: f32, max: f32 },
}

impl ValueScale {
    fn new(min: f32, max: f32) -> Self {
        let span = max - min;
        if span > 0.0 {
            if span.is_finite() {
                Self::Finite { min, span }
            } else {
                Self::Wide { min, max }
            }
        } else {
            Self::Flat
        }
    }

    /// `value` normalised to 0..=1.
    fn normalize(self, value: f32) -> f32 {
        match self {
            Self::Flat => 0.5,
            Self::Finite { min, span } => clamp01((value - min) / span),
            Self::Wide { min, max } => normalize_wide(value, min, max),
        }
    }
}

/// [`HeatmapChart::normalize`] for a range whose `max - min` overflows. Out of
/// line: it is rare, and keeps the draw's registers and stack free.
#[inline(never)]
fn normalize_wide(value: f32, min: f32, max: f32) -> f32 {
    // Halved operands cannot overflow for finite bounds. The divisor is hidden
    // from the compiler, which would turn the divisions into multiplications
    // (with equal results) and link the software float multiply, about 0.5 KB
    // on Cortex-M0, only for this rare case.
    let two = core::hint::black_box(2.0f32);
    let low = min / two;
    clamp01((value / two - low) / (max / two - low))
}

/// A fixed `COLS` x `ROWS` grid of `f32` cells (row-major, initially 0.0).
///
/// A NaN cell is a missing value: [`HeatmapChart::draw`] leaves it undrawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeatmapData<const COLS: usize, const ROWS: usize> {
    cells: [[f32; COLS]; ROWS],
}

impl<const COLS: usize, const ROWS: usize> Default for HeatmapData<COLS, ROWS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const COLS: usize, const ROWS: usize> HeatmapData<COLS, ROWS> {
    /// Create a grid filled with 0.0.
    pub const fn new() -> Self {
        Self {
            cells: [[0.0; COLS]; ROWS],
        }
    }

    /// Create a grid from row-major data.
    pub const fn from_rows(cells: [[f32; COLS]; ROWS]) -> Self {
        Self { cells }
    }

    /// Number of columns.
    pub const fn cols(&self) -> usize {
        COLS
    }

    /// Number of rows.
    pub const fn rows(&self) -> usize {
        ROWS
    }

    /// Set a cell; `InvalidRange` if out of bounds.
    pub fn set(&mut self, col: usize, row: usize, value: f32) -> ChartResult<()> {
        match self.cells.get_mut(row).and_then(|r| r.get_mut(col)) {
            Some(c) => {
                *c = value;
                Ok(())
            }
            None => Err(ChartError::InvalidRange),
        }
    }

    /// Get a cell, `None` if out of bounds.
    pub fn get(&self, col: usize, row: usize) -> Option<f32> {
        self.cells.get(row).and_then(|r| r.get(col)).copied()
    }

    /// Smallest finite value; NaN and both infinities are ignored. `None` if
    /// the grid has no finite value: it is empty, or every cell is NaN or
    /// infinite.
    pub fn min(&self) -> Option<f32> {
        least(self.cells.as_flattened())
    }

    /// Largest finite value; NaN and both infinities are ignored. `None` if
    /// the grid has no finite value: it is empty, or every cell is NaN or
    /// infinite.
    pub fn max(&self) -> Option<f32> {
        greatest(self.cells.as_flattened())
    }
}

/// Visual style of a heatmap.
///
/// Set it with the methods of [`HeatmapChartBuilder`]; read it with
/// [`HeatmapChart::style`]. No method takes a `HeatmapStyle`, so changing a
/// value of this type does not change a chart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeatmapStyle<C: PixelColor> {
    /// Gap between cells in pixels.
    pub cell_gap: u32,
    /// Optional cell border `(colour, width)`, drawn inside each cell. A width
    /// of 0 draws none; a wide one covers the whole cell.
    pub border: Option<(C, u32)>,
    /// Optional background of the whole viewport, filled first. Where a cell
    /// will cover it, it can be left out.
    pub background: Option<C>,
    /// Margins around the grid; 0 by default, unlike [`Margins::default`].
    pub margins: Margins,
}

impl<C: PixelColor> Default for HeatmapStyle<C> {
    fn default() -> Self {
        Self {
            cell_gap: 0,
            border: None,
            background: None,
            margins: Margins::all(0),
        }
    }
}

/// Heatmap chart.
///
/// The grid starts at the top left corner inside the margins. All cells have
/// the same size in whole pixels, so pixels can be left over at the right and
/// bottom. `N` is the capacity of the colour ramp.
#[derive(Debug, Clone)]
pub struct HeatmapChart<C: PixelColor, const N: usize = 8> {
    ramp: ColorRamp<C, N>,
    range: Option<(f32, f32)>,
    style: HeatmapStyle<C>,
}

impl<C: PixelColor, const N: usize> HeatmapChart<C, N> {
    /// Start building a heatmap chart.
    pub fn builder() -> HeatmapChartBuilder<C, N> {
        HeatmapChartBuilder::new()
    }

    /// The colour ramp.
    pub fn ramp(&self) -> &ColorRamp<C, N> {
        &self.ramp
    }

    /// The fixed value range, if any.
    pub fn value_range(&self) -> Option<(f32, f32)> {
        self.range
    }

    /// The style.
    pub fn style(&self) -> &HeatmapStyle<C> {
        &self.style
    }

    /// Normalise `value` to 0..=1 over `(min, max)`. A degenerate range
    /// (`max <= min`, as for constant data, or a NaN difference) maps every
    /// value, NaN included, to 0.5; otherwise NaN maps to 0. Finite bounds
    /// whose difference overflows `f32` are handled. With an infinite bound
    /// and `max > min`, every value maps to 0.
    pub fn normalize(value: f32, min: f32, max: f32) -> f32 {
        ValueScale::new(min, max).normalize(value)
    }

    /// Pixel size of one cell of a `COLS` x `ROWS` grid for a viewport, after
    /// margins and gaps. `None` if `COLS` or `ROWS` is 0, or a cell would be
    /// less than one pixel wide or high. Only the size of the viewport counts:
    /// [`draw`](Self::draw) can still leave such a cell out because of its
    /// position or a side longer than `i32::MAX`.
    pub fn cell_size<const COLS: usize, const ROWS: usize>(
        &self,
        viewport: Rectangle,
    ) -> Option<Size> {
        if COLS == 0 || ROWS == 0 {
            return None;
        }
        let m = self.style.margins;
        let w = viewport
            .size
            .width
            .saturating_sub(m.left.saturating_add(m.right));
        let h = viewport
            .size
            .height
            .saturating_sub(m.top.saturating_add(m.bottom));
        let cols = u32::try_from(COLS).unwrap_or(u32::MAX);
        let rows = u32::try_from(ROWS).unwrap_or(u32::MAX);
        let gx = self.style.cell_gap.saturating_mul(cols - 1);
        let gy = self.style.cell_gap.saturating_mul(rows - 1);
        let cw = w.saturating_sub(gx) / cols;
        let ch = h.saturating_sub(gy) / rows;
        if cw == 0 || ch == 0 {
            None
        } else {
            Some(Size::new(cw, ch))
        }
    }

    /// Draw the heatmap into `viewport`.
    ///
    /// Each cell gets the stepwise colour ([`ColorRamp::color_at`]) of its
    /// [normalised](Self::normalize) value. Over an empty range, as for equal
    /// values without a fixed range, that is the colour at 0.5.
    ///
    /// A NaN cell is not drawn (no fill and no border), so the background, if
    /// set, or the previous content of the target shows there. Infinite values
    /// are clamped to the range: with a non-degenerate range `+inf` gets the
    /// top colour and `-inf` the bottom colour. The automatic range uses the
    /// finite values only; if there are none and at least one cell fits the
    /// viewport, the draw fails with `InvalidConfiguration`; the background,
    /// if set, has been painted over the whole viewport by then. If no cell
    /// fits, it returns `Ok` without needing a range.
    ///
    /// The background is filled first, only where no cell will be drawn: the
    /// margins, the gaps, the pixels left over and the missing cells. The
    /// pixels where two gaps cross, and those of a gap between two missing
    /// cells in a row, are written twice. The whole viewport is filled instead,
    /// in one call, if the split would save fewer than 16 pixels for each
    /// additional call, or if the viewport ends past `i32::MAX` or has a side
    /// longer than that.
    ///
    /// A cell whose corner plus size is past `i32::MAX`, or that has a side
    /// longer than that, is left out; this alone is not an error. The background
    /// of a viewport that ends past `i32::MAX` is cut off there. On a side
    /// longer than `i32::MAX` it also starts no earlier than the target's
    /// [`bounding_box`](Dimensions::bounding_box).
    ///
    /// Cells and borders are drawn with
    /// [`fill_solid`](DrawTarget::fill_solid). With a border, no gap and every
    /// cell drawn, the borders are lines across the whole grid. With more than
    /// one row, the pixels where a vertical line crosses an inner horizontal one
    /// are written twice.
    ///
    /// An error of the target is returned as [`ChartError::RenderingError`].
    pub fn draw<D, const COLS: usize, const ROWS: usize>(
        &self,
        data: &HeatmapData<COLS, ROWS>,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let style = &self.style;
        draw_cells(
            target,
            data.cells.as_flattened(),
            (COLS, ROWS),
            self.cell_size::<COLS, ROWS>(viewport),
            viewport,
            &self.ramp.stops,
            self.range,
            style.cell_gap,
            style.border,
            style.background,
            (style.margins.left, style.margins.top),
        )
    }
}

/// [`HeatmapChart::draw`] for any grid size: `cols` x `rows` values, row by row,
/// each drawn in the size `cell`.
///
/// It takes the parts of the chart by value, not the chart: if every heatmap of
/// a program leaves an option out, the compiler can then leave out its code.
#[allow(clippy::too_many_arguments)]
fn draw_cells<D: DrawTarget>(
    target: &mut D,
    cells: &[f32],
    (cols, rows): (usize, usize),
    cell: Option<Size>,
    viewport: Rectangle,
    stops: &[(f32, D::Color)],
    range: Option<(f32, f32)>,
    gap: u32,
    border: Option<(D::Color, u32)>,
    background: Option<D::Color>,
    (left, top): (u32, u32),
) -> ChartResult<()> {
    if let Some(bg) = background {
        let origin = Size::new(left, top);
        // Without a value range the draw fails before the first cell.
        let cell = cell.filter(|_| range.is_some() || least(cells).is_some());
        fill_background(target, cells, (cols, rows), viewport, origin, cell, gap, bg)
            .map_err(|_| ChartError::RenderingError)?;
    }
    let Some(cell) = cell else {
        return Ok(());
    };
    let ox = viewport.top_left.x as i64 + left as i64;
    let oy = viewport.top_left.y as i64 + top as i64;
    let step_x = cell.width as i64 + gap as i64;
    let step_y = cell.height as i64 + gap as i64;
    // Resolve the value range once: scanning the grid per cell would make
    // a draw quadratic in the number of cells.
    let (lo, hi) = match range {
        Some(r) => r,
        None => match (least(cells), greatest(cells)) {
            (Some(lo), Some(hi)) => (lo, hi),
            _ => return Err(ChartError::InvalidConfiguration),
        },
    };
    let scale = ValueScale::new(lo, hi);
    // A border of width 0 draws nothing.
    let border = border.filter(|&(_, width)| width > 0);
    // It covers the cell if the borders of two opposite sides meet.
    let covers = |width: u32| width >= cell.width.min(cell.height).div_ceil(2);
    // Without a gap the borders of neighbours touch. If every cell is drawn,
    // they are sent after the cells, as lines across the whole grid.
    let lines = border.and_then(|(color, width)| {
        if gap != 0 || covers(width) {
            return None;
        }
        // Every cell has a value and fits the i32 plane, and so does a line.
        let side = |start: i64, len: u32, count: usize| {
            let total = len as i64 * count as i64;
            (total <= i32::MAX as i64
                && start >= i32::MIN as i64
                && start + total <= i32::MAX as i64)
                .then_some(total as u32)
        };
        let size = Size::new(side(ox, cell.width, cols)?, side(oy, cell.height, rows)?);
        if cells.iter().any(|v| v.is_nan()) {
            return None;
        }
        let area = Rectangle::new(Point::new(ox as i32, oy as i32), size);
        Some((area, color, width))
    });
    let mut next_y = oy;
    for cells in rows_of(cells, cols) {
        let y = next_y;
        next_y += step_y;
        let mut next_x = ox;
        for &value in cells.iter() {
            let x = next_x;
            next_x += step_x;
            if value.is_nan() {
                continue;
            }
            // The normalised value is in 0..=1: no need to clamp again.
            let Some(color) = stop_color(stops, scale.normalize(value)) else {
                return Err(ChartError::InvalidConfiguration);
            };
            // i64 position; skip cells that do not fit the i32 plane.
            // A side above i32::MAX is skipped too: displays add it to
            // the corner in i32.
            let fits = |v: i64, len: u32| {
                len <= i32::MAX as u32 && v >= i32::MIN as i64 && v + len as i64 <= i32::MAX as i64
            };
            if !fits(x, cell.width) || !fits(y, cell.height) {
                continue;
            }
            let pos = Point::new(x as i32, y as i32);
            let rect = Rectangle::new(pos, cell);
            let drawn = match border {
                // What a fill-only style draws, without the border code.
                None => target.fill_solid(&rect, color),
                Some((bc, bw)) if covers(bw) => target.fill_solid(&rect, bc),
                Some((bc, bw)) => {
                    let inner = Rectangle::new(
                        pos + Size::new(bw, bw),
                        Size::new(cell.width - 2 * bw, cell.height - 2 * bw),
                    );
                    match target.fill_solid(&inner, color) {
                        Ok(()) if lines.is_none() => draw_cell_border(target, rect, bw, bc),
                        filled => filled,
                    }
                }
            };
            drawn.map_err(|_| ChartError::RenderingError)?;
        }
    }
    if let Some((area, color, width)) = lines {
        draw_border_lines(target, area, cell, width, color)
            .map_err(|_| ChartError::RenderingError)?;
    }
    Ok(())
}

/// Fill the background of `viewport` where no cell will be drawn, or all of it
/// if there will be no cells (`cell` is `None`) or splitting it does not pay
/// off. `origin` is the first cell, from the corner of the viewport.
///
/// It takes no reference to the chart: that would keep the compiler from
/// leaving out the code for borders and backgrounds that a chart does not have,
/// and the stack it needs.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn fill_background<D: DrawTarget>(
    target: &mut D,
    cells: &[f32],
    (cols, rows): (usize, usize),
    viewport: Rectangle,
    origin: Size,
    cell: Option<Size>,
    gap: u32,
    color: D::Color,
) -> Result<(), D::Error> {
    let screen = target.bounding_box().top_left;
    let (corner, size) = (viewport.top_left, viewport.size);
    let (x, width) = fill_span(corner.x, size.width, screen.x);
    let (y, height) = fill_span(corner.y, size.height, screen.y);
    let area = Rectangle::new(Point::new(x, y), Size::new(width, height));
    // In an uncut viewport every cell fits the i32 plane, so only NaN cells
    // are left out, and the offsets in `Strips` are at most i32::MAX.
    if let Some(cell) = cell.filter(|_| area == viewport) {
        let strips = Strips {
            viewport,
            origin,
            cell,
            gap,
            cols: cols as u32,
            rows: rows as u32,
        };
        if strips.pay_off(cells) {
            return strips.fill(cells, color, target);
        }
    }
    if width == 0 || height == 0 {
        return Ok(());
    }
    target.fill_solid(&area, color)
}

/// The parts of a viewport that the cells of a grid leave free. The viewport
/// ends within `i32`, has no side longer than `i32::MAX` and holds the grid.
struct Strips {
    viewport: Rectangle,
    /// The first cell, from the corner of the viewport.
    origin: Size,
    cell: Size,
    gap: u32,
    cols: u32,
    rows: u32,
}

impl Strips {
    /// The size of the grid, gaps included.
    fn grid(&self) -> Size {
        let side = |cell: u32, count: u32| cell * count + self.gap * (count - 1);
        Size::new(
            side(self.cell.width, self.cols),
            side(self.cell.height, self.rows),
        )
    }

    /// Whether [`fill`](Self::fill) saves at least 16 pixels for each call it
    /// takes more than one fill of the viewport.
    fn pay_off(&self, cells: &[f32]) -> bool {
        let (origin, grid, size) = (self.origin, self.grid(), self.viewport.size);
        let (inner_cols, inner_rows) = (self.cols as u64 - 1, self.rows as u64 - 1);
        let gap = self.gap as u64;
        let mut calls = [
            origin.width,
            origin.height,
            size.width - origin.width - grid.width,
            size.height - origin.height - grid.height,
        ]
        .iter()
        .filter(|&&side| side > 0)
        .count() as u64;
        if gap > 0 {
            calls += inner_cols + inner_rows;
        }
        let crossings = (inner_cols * gap) * (inner_rows * gap);
        let (mut drawn, mut joined) = (0u64, 0u64);
        for cells in rows_of(cells, self.cols as usize) {
            let mut missing = false;
            for value in cells {
                match (value.is_nan(), missing) {
                    (false, _) => drawn += 1,
                    (true, false) => calls += 1,
                    (true, true) => joined += 1,
                }
                missing = value.is_nan();
            }
        }
        let covered = drawn * (self.cell.width as u64 * self.cell.height as u64);
        let twice = crossings + joined * (gap * self.cell.height as u64);
        covered >= twice + 16 * calls.saturating_sub(1)
    }

    /// Fill the margins and the pixels left over, then the gaps as lines across
    /// the grid, then each run of NaN cells in a row.
    fn fill<D: DrawTarget>(
        &self,
        cells: &[f32],
        color: D::Color,
        target: &mut D,
    ) -> Result<(), D::Error> {
        let (origin, grid, size) = (self.origin, self.grid(), self.viewport.size);
        let (cell, gap) = (self.cell, self.gap);
        let mut fill = |x: u32, y: u32, width: u32, height: u32| {
            if width == 0 || height == 0 {
                return Ok(());
            }
            let corner = self.viewport.top_left + Size::new(x, y);
            target.fill_solid(&Rectangle::new(corner, Size::new(width, height)), color)
        };
        let (right, bottom) = (origin.width + grid.width, origin.height + grid.height);
        fill(0, 0, size.width, origin.height)?;
        fill(0, bottom, size.width, size.height - bottom)?;
        fill(0, origin.height, origin.width, grid.height)?;
        fill(right, origin.height, size.width - right, grid.height)?;
        // The gap of a single row or column is not limited by the viewport.
        let step_x = cell.width.saturating_add(gap);
        let step_y = cell.height.saturating_add(gap);
        for row in 1..self.rows {
            let y = origin.height + row * step_y - gap;
            fill(origin.width, y, grid.width, gap)?;
        }
        for col in 1..self.cols {
            let x = origin.width + col * step_x - gap;
            fill(x, origin.height, gap, grid.height)?;
        }
        for (row, cells) in (0..).zip(rows_of(cells, self.cols as usize)) {
            let y = origin.height + row * step_y;
            let mut start = None;
            for (col, value) in (0..).zip(cells) {
                let x = origin.width + col * step_x;
                if value.is_nan() {
                    start.get_or_insert(x);
                } else if let Some(start) = start.take() {
                    fill(start, y, x - gap - start, cell.height)?;
                }
            }
            if let Some(start) = start {
                fill(start, y, right - start, cell.height)?;
            }
        }
        Ok(())
    }
}

/// The border of one cell, `width` pixels inside `cell`: top, bottom, left and
/// right. Twice the width is less than each side of the cell.
#[inline(never)]
fn draw_cell_border<D: DrawTarget>(
    target: &mut D,
    cell: Rectangle,
    width: u32,
    color: D::Color,
) -> Result<(), D::Error> {
    let (pos, size) = (cell.top_left, cell.size);
    let across = Size::new(size.width, width);
    let down = Size::new(width, size.height - 2 * width);
    for (x, y, strip) in [
        (0, 0, across),
        (0, size.height - width, across),
        (0, width, down),
        (size.width - width, width, down),
    ] {
        target.fill_solid(&Rectangle::new(pos + Size::new(x, y), strip), color)?;
    }
    Ok(())
}

/// The borders of the cells that fill `area` without gaps, as lines across it:
/// `width` pixels at its edges and twice that where two cells meet. The vertical
/// lines run between the outer horizontal ones and cross the inner ones, where
/// pixels are written twice. Twice the width is less than each side of a cell,
/// and `area` ends within `i32`.
#[inline(never)]
fn draw_border_lines<D: DrawTarget>(
    target: &mut D,
    area: Rectangle,
    cell: Size,
    width: u32,
    color: D::Color,
) -> Result<(), D::Error> {
    let size = area.size;
    // The start and length of the line at `edge` of `len` pixels.
    let span = |edge: u32, len: u32| {
        let start = edge.saturating_sub(width);
        (start, (edge + width).min(len) - start)
    };
    // Steps instead of a division, which Cortex-M0 does in software.
    let mut edge = 0;
    while edge <= size.height {
        let (y, height) = span(edge, size.height);
        edge += cell.height;
        let line = Rectangle::new(
            area.top_left + Size::new(0, y),
            Size::new(size.width, height),
        );
        target.fill_solid(&line, color)?;
    }
    let mut edge = 0;
    while edge <= size.width {
        let (x, line_width) = span(edge, size.width);
        edge += cell.width;
        let line = Rectangle::new(
            area.top_left + Size::new(x, width),
            Size::new(line_width, size.height - 2 * width),
        );
        target.fill_solid(&line, color)?;
    }
    Ok(())
}

/// The part of the `len` pixels from `start` that embedded-graphics can add up
/// in `i32`: it ends at `i32::MAX`, and one still too long starts no earlier
/// than the target, at `screen`.
fn fill_span(start: i32, len: u32, screen: i32) -> (i32, u32) {
    const MAX: i64 = i32::MAX as i64;
    let end = (start as i64 + len as i64).min(MAX);
    let start = if len as i64 > MAX {
        start.max(screen)
    } else {
        start
    };
    (start, (end - start as i64).clamp(0, MAX) as u32)
}

/// Builder for [`HeatmapChart`].
#[derive(Debug, Clone)]
pub struct HeatmapChartBuilder<C: PixelColor, const N: usize = 8> {
    ramp: Option<ColorRamp<C, N>>,
    range: Option<(f32, f32)>,
    style: HeatmapStyle<C>,
}

impl<C: PixelColor, const N: usize> Default for HeatmapChartBuilder<C, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor, const N: usize> HeatmapChartBuilder<C, N> {
    /// Create a builder; a ramp must be set before [`build`](Self::build).
    pub fn new() -> Self {
        Self {
            ramp: None,
            range: None,
            style: HeatmapStyle::default(),
        }
    }

    /// Set the colour ramp.
    pub fn ramp(mut self, ramp: ColorRamp<C, N>) -> Self {
        self.ramp = Some(ramp);
        self
    }

    /// Fix the value range instead of using the data's min/max. Values outside
    /// it get the colour of the nearer end. With `min == max`, every cell gets
    /// the colour at 0.5. [`build`](Self::build) checks the bounds.
    pub fn value_range(mut self, min: f32, max: f32) -> Self {
        self.range = Some((min, max));
        self
    }

    /// Gap between cells in pixels.
    pub fn cell_gap(mut self, gap: u32) -> Self {
        self.style.cell_gap = gap;
        self
    }

    /// Border drawn inside every drawn cell; a width of 0 draws none.
    pub fn cell_border(mut self, color: C, width: u32) -> Self {
        self.style.border = Some((color, width));
        self
    }

    /// Background fill of the whole viewport, margins included.
    pub fn background(mut self, color: C) -> Self {
        self.style.background = Some(color);
        self
    }

    /// Margins around the grid; 0 unless set.
    pub fn margins(mut self, margins: Margins) -> Self {
        self.style.margins = margins;
        self
    }

    /// Build the chart. Fails with `InvalidConfiguration` if the ramp is
    /// missing or empty, and `InvalidRange` if a fixed range has min > max or
    /// a bound that is not finite.
    pub fn build(self) -> ChartResult<HeatmapChart<C, N>> {
        let ramp = self.ramp.ok_or(ChartError::InvalidConfiguration)?;
        if ramp.is_empty() {
            return Err(ChartError::InvalidConfiguration);
        }
        if let Some((lo, hi)) = self.range {
            if !lo.is_finite() || !hi.is_finite() || lo > hi {
                return Err(ChartError::InvalidRange);
            }
        }
        Ok(HeatmapChart {
            ramp,
            range: self.range,
            style: self.style,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{
        mock_display::MockDisplay,
        pixelcolor::{BinaryColor, Rgb565},
    };

    type Bin = BinaryColor;

    fn bin_ramp() -> ColorRamp<Bin, 4> {
        ColorRamp::from_colors(&[Bin::Off, Bin::On]).unwrap()
    }

    fn vp(w: u32, h: u32) -> Rectangle {
        Rectangle::new(Point::zero(), Size::new(w, h))
    }

    #[test]
    fn ramp_mapping_stepwise() {
        let r = ColorRamp::<Bin, 4>::from_colors(&[Bin::Off, Bin::On, Bin::Off]).unwrap();
        assert_eq!(r.color_at(0.0), Some(Bin::Off));
        assert_eq!(r.color_at(0.5), Some(Bin::On));
        assert_eq!(r.color_at(1.0), Some(Bin::Off));
        assert_eq!(r.color_at(-3.0), Some(Bin::Off));
        assert_eq!(r.color_at(7.0), Some(Bin::Off));
        assert_eq!(ColorRamp::<Bin, 2>::new().color_at(0.5), None);
    }

    #[test]
    fn ramp_construction_limits() {
        assert_eq!(
            ColorRamp::<Bin, 1>::from_colors(&[Bin::On, Bin::Off]),
            Err(ChartError::MemoryFull)
        );
        assert_eq!(
            ColorRamp::<Bin, 2>::from_colors(&[]),
            Err(ChartError::InsufficientData)
        );
        let mut r = ColorRamp::<Bin, 3>::new();
        r.add_stop(0.8, Bin::On).unwrap();
        r.add_stop(0.2, Bin::Off).unwrap();
        assert_eq!(r.stops()[0].0, 0.2);
        assert_eq!(r.len(), 2);
    }

    #[test]
    fn ramp_blend_rgb() {
        let r = ColorRamp::<Rgb565, 2>::from_colors(&[Rgb565::BLACK, Rgb565::WHITE]).unwrap();
        assert_eq!(r.color_at_blended(0.0), Some(Rgb565::BLACK));
        assert_eq!(r.color_at_blended(1.0), Some(Rgb565::WHITE));
        let mid = r.color_at_blended(0.5).unwrap();
        assert!(mid.r() >= 15 && mid.r() <= 16);
        assert!(mid.g() >= 31 && mid.g() <= 32);
    }

    #[test]
    fn data_set_get_min_max() {
        let mut d = HeatmapData::<3, 2>::new();
        assert_eq!(d.get(0, 0), Some(0.0));
        d.set(2, 1, 5.0).unwrap();
        d.set(0, 0, -2.0).unwrap();
        assert_eq!(d.get(2, 1), Some(5.0));
        assert_eq!(d.set(3, 0, 1.0), Err(ChartError::InvalidRange));
        assert_eq!(d.get(0, 2), None);
        assert_eq!(d.min(), Some(-2.0));
        assert_eq!(d.max(), Some(5.0));
        assert_eq!(HeatmapData::<0, 0>::new().min(), None);
    }

    #[test]
    fn draw_2x2_with_gap_pinned() {
        let chart = HeatmapChart::builder()
            .ramp(bin_ramp())
            .cell_gap(1)
            .build()
            .unwrap();
        let data = HeatmapData::from_rows([[0.0, 1.0], [1.0, 0.0]]);
        let mut display = MockDisplay::<Bin>::new();
        chart.draw(&data, vp(5, 5), &mut display).unwrap();
        display.assert_pattern(&[".. ##", ".. ##", "     ", "## ..", "## .."]);
    }

    #[test]
    fn draw_3x2_margins_pinned() {
        let chart = HeatmapChart::builder()
            .ramp(bin_ramp())
            .margins(Margins::new(1, 0, 0, 1))
            .build()
            .unwrap();
        let data = HeatmapData::from_rows([[1.0, 0.0, 1.0], [0.0, 1.0, 0.0]]);
        let mut display = MockDisplay::<Bin>::new();
        chart.draw(&data, vp(7, 5), &mut display).unwrap();
        // inner 6x4 -> cells 2x2
        display.assert_pattern(&["       ", " ##..##", " ##..##", " ..##..", " ..##.."]);
    }

    #[test]
    fn draw_border_pinned() {
        let chart = HeatmapChart::builder()
            .ramp(bin_ramp())
            .cell_border(Bin::On, 1)
            .build()
            .unwrap();
        let data = HeatmapData::from_rows([[0.0, 0.0]]);
        let mut display = MockDisplay::<Bin>::new();
        chart.draw(&data, vp(6, 3), &mut display).unwrap();
        display.assert_pattern(&["######", "#.##.#", "######"]);
    }

    #[test]
    fn value_clamping_fixed_range() {
        let chart = HeatmapChart::builder()
            .ramp(bin_ramp())
            .value_range(0.0, 10.0)
            .build()
            .unwrap();
        let data = HeatmapData::from_rows([[-50.0, 99.0]]);
        let mut display = MockDisplay::<Bin>::new();
        chart.draw(&data, vp(2, 1), &mut display).unwrap();
        display.assert_pattern(&[".#"]);
    }

    #[test]
    fn constant_grid_uses_middle_colour() {
        let r = ColorRamp::<Bin, 4>::from_colors(&[Bin::Off, Bin::On, Bin::Off]).unwrap();
        let chart = HeatmapChart::builder().ramp(r).build().unwrap();
        let data = HeatmapData::from_rows([[3.0, 3.0]]);
        let mut display = MockDisplay::<Bin>::new();
        chart.draw(&data, vp(2, 1), &mut display).unwrap();
        display.assert_pattern(&["##"]);
    }

    #[test]
    fn empty_grid_and_tiny_viewport_draw_nothing() {
        let chart = HeatmapChart::builder().ramp(bin_ramp()).build().unwrap();
        let mut display = MockDisplay::<Bin>::new();
        chart
            .draw(&HeatmapData::<0, 0>::new(), vp(5, 5), &mut display)
            .unwrap();
        chart
            .draw(&HeatmapData::<4, 4>::new(), vp(3, 3), &mut display)
            .unwrap();
        assert_eq!(display.affected_area().size, Size::zero());
    }

    #[test]
    fn builder_validation() {
        assert_eq!(
            HeatmapChart::<Bin>::builder().build().unwrap_err(),
            ChartError::InvalidConfiguration
        );
        assert_eq!(
            HeatmapChart::builder()
                .ramp(bin_ramp())
                .value_range(2.0, 1.0)
                .build()
                .unwrap_err(),
            ChartError::InvalidRange
        );
    }
}
