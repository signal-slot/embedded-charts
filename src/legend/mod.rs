//! Legend system for charts.
//!
//! This module provides a comprehensive legend system for embedded graphics charts,
//! supporting multiple legend types, flexible positioning, and customizable styling.
//!
//! # Stability
//!
//! The legend's public structs and enums are `#[non_exhaustive]`: downstream
//! crates cannot build them with struct literals or match them exhaustively, so
//! fields and variants can be added without a breaking release. Use the
//! constructors and `with_*` methods, and keep a wildcard arm when matching.
//!
//! Struct literals do not compile outside the crate:
//!
//! ```compile_fail
//! use embedded_charts::legend::LegendMargins;
//!
//! let _ = LegendMargins { top: 1, right: 2, bottom: 3, left: 4 };
//! ```
//!
//! Use a constructor or `with_*` methods instead:
//!
//! ```
//! use embedded_charts::legend::LegendMargins;
//!
//! let margins = LegendMargins::all(4).with_top(1);
//! assert_eq!(margins.top, 1);
//! assert_eq!(margins.left, 4);
//! ```
//!
//! ```compile_fail
//! use embedded_charts::legend::style::SpacingStyle;
//!
//! let base = SpacingStyle::new();
//! let _ = SpacingStyle {
//!     symbol_width: 1,
//!     symbol_text_gap: 1,
//!     entry_spacing: 1,
//!     padding: base.padding,
//!     margins: base.margins,
//! };
//! ```
//!
//! ```
//! use embedded_charts::legend::style::SpacingStyle;
//!
//! let spacing = SpacingStyle::new().with_symbol_width(12);
//! assert_eq!(spacing.symbol_width, 12);
//! ```
//!
//! An exhaustive `match` without a wildcard arm does not compile either:
//!
//! ```compile_fail
//! use embedded_charts::legend::LegendPosition;
//!
//! fn name(p: LegendPosition) -> &'static str {
//!     match p {
//!         LegendPosition::Top => "top",
//!         LegendPosition::Bottom => "bottom",
//!         LegendPosition::Left => "left",
//!         LegendPosition::Right => "right",
//!         LegendPosition::TopLeft => "top-left",
//!         LegendPosition::TopRight => "top-right",
//!         LegendPosition::BottomLeft => "bottom-left",
//!         LegendPosition::BottomRight => "bottom-right",
//!         LegendPosition::Custom(_) => "custom",
//!         LegendPosition::Floating(_) => "floating",
//!     }
//! }
//! ```
//!
//! Add a `_ =>` arm:
//!
//! ```
//! use embedded_charts::legend::LegendPosition;
//!
//! fn name(p: LegendPosition) -> &'static str {
//!     match p {
//!         LegendPosition::Top => "top",
//!         _ => "other",
//!     }
//! }
//! assert_eq!(name(LegendPosition::Top), "top");
//! assert_eq!(name(LegendPosition::Left), "other");
//! ```
//!
//! ```compile_fail
//! use embedded_charts::legend::LegendOrientation;
//!
//! fn vertical(o: LegendOrientation) -> bool {
//!     match o {
//!         LegendOrientation::Vertical => true,
//!         LegendOrientation::Horizontal => false,
//!     }
//! }
//! ```
//!
//! ```
//! use embedded_charts::legend::LegendOrientation;
//!
//! fn vertical(o: LegendOrientation) -> bool {
//!     match o {
//!         LegendOrientation::Vertical => true,
//!         _ => false,
//!     }
//! }
//! assert!(vertical(LegendOrientation::Vertical));
//! ```

pub mod builder;
pub mod position;
pub mod style;
mod symbol;
pub mod traits;
pub mod types;

// Re-export main types
pub use builder::{
    CompactLegendBuilder, CustomLegendBuilder, LegendBuilder, StandardLegendBuilder,
};
pub use position::{LegendAlignment, LegendMargins, LegendPosition, PositionCalculator};
pub use style::{BackgroundStyle, LegendStyle, SpacingStyle, SymbolStyle, TextStyle};
pub use traits::{
    DefaultLegendRenderer, Legend, LegendEntry, LegendRenderer, StandardLegendRenderer,
};
pub use types::{CompactLegend, CustomLegend, LegendEntryType, LegendOrientation, StandardLegend};

use crate::error::ChartResult;
use crate::style::LinePattern;
use embedded_graphics::{
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use types::{MarkerShape, MarkerStyle, SymbolShape};

/// Default legend configuration
///
/// Entries keep the order in which they were added; removing one does not
/// reorder the others.
#[derive(Debug, Clone)]
pub struct DefaultLegend<C: PixelColor> {
    /// Legend entries
    entries: heapless::Vec<DefaultLegendEntry<C>, 8>,
    /// Legend position
    position: LegendPosition,
    /// Legend orientation
    orientation: LegendOrientation,
    /// Legend style
    style: LegendStyle<C>,
}

/// Default legend entry implementation
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DefaultLegendEntry<C: PixelColor> {
    /// Label text
    pub label: heapless::String<32>,
    /// Entry type (determines symbol)
    pub entry_type: LegendEntryType<C>,
    /// Whether this entry is visible
    pub visible: bool,
}

impl<C: PixelColor> DefaultLegendEntry<C> {
    /// Create a new visible legend entry
    pub fn new(label: &str, entry_type: LegendEntryType<C>) -> ChartResult<Self> {
        let label = heapless::String::try_from(label)
            .map_err(|_| crate::error::ChartError::InvalidConfiguration)?;
        Ok(Self {
            label,
            entry_type,
            visible: true,
        })
    }

    /// Set whether the entry is visible
    #[must_use]
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

impl<C: PixelColor> DefaultLegend<C> {
    /// Legend entries
    pub fn entries(&self) -> &[DefaultLegendEntry<C>] {
        &self.entries
    }

    /// Legend position
    pub fn position(&self) -> LegendPosition {
        self.position
    }

    /// Legend orientation
    pub fn orientation(&self) -> LegendOrientation {
        self.orientation
    }

    /// Legend style
    pub fn style(&self) -> &LegendStyle<C> {
        &self.style
    }
}

impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> DefaultLegend<C> {
    /// Create a new default legend
    pub fn new(position: LegendPosition) -> Self {
        Self {
            entries: heapless::Vec::new(),
            position,
            orientation: LegendOrientation::Vertical,
            style: LegendStyle::default(),
        }
    }

    /// Add an entry to the legend
    pub fn add_entry(&mut self, label: &str, entry_type: LegendEntryType<C>) -> ChartResult<()> {
        let label_string = heapless::String::try_from(label)
            .map_err(|_| crate::error::ChartError::InvalidConfiguration)?;

        let entry = DefaultLegendEntry {
            label: label_string,
            entry_type,
            visible: true,
        };

        self.entries
            .push(entry)
            .map_err(|_| crate::error::ChartError::InvalidConfiguration)?;

        Ok(())
    }

    /// Set the legend orientation
    pub fn set_orientation(&mut self, orientation: LegendOrientation) {
        self.orientation = orientation;
    }

    /// Set the legend style
    pub fn set_style(&mut self, style: LegendStyle<C>) {
        self.style = style;
    }

    /// Calculate the required size for this legend
    ///
    /// A vertical legend is as wide as its widest visible entry:
    /// `symbol_width + symbol_text_gap`, then `char_width` per character of its
    /// label, with the minimum spacing and character width that
    /// [`DefaultLegendRenderer`] draws with.
    ///
    /// `TextStyle::max_text_width` is not used: labels are never cut, so a
    /// longer label makes the legend wider.
    ///
    /// Hidden entries are ignored. A legend without visible entries has size
    /// zero.
    pub fn calculate_size(&self) -> Size {
        if self.entries.is_empty() {
            return Size::zero();
        }

        let entry_count = self.entries.iter().filter(|e| e.visible).count();
        if entry_count == 0 {
            return Size::zero();
        }

        let sp = &self.style.spacing;
        let n = entry_count as u32;
        match self.orientation {
            LegendOrientation::Vertical => {
                let width = self
                    .entries
                    .iter()
                    .filter(|e| e.visible)
                    .map(|e| LegendEntry::calculate_size(e, &self.style).width)
                    .fold(0, u32::max);
                let height = n
                    .saturating_mul(self.style.text.line_height)
                    .saturating_add((n - 1).saturating_mul(sp.entry_spacing));
                Size::new(width, height)
            }
            LegendOrientation::Horizontal => {
                let height = self.style.text.line_height;
                let total_width = self
                    .entries
                    .iter()
                    .filter(|e| e.visible)
                    .map(|e| {
                        crate::legend::traits::entry_width(
                            sp,
                            self.style.text.char_width,
                            crate::render::glyph_fill::char_count(&e.label),
                        )
                    })
                    .fold(0u32, |a, w| a.saturating_add(w));
                let spacing_width = (n - 1).saturating_mul(sp.entry_spacing);
                Size::new(total_width.saturating_add(spacing_width), height)
            }
        }
    }
}

impl<C: PixelColor> LegendEntry<C> for DefaultLegendEntry<C> {
    fn label(&self) -> &str {
        &self.label
    }

    fn set_label(&mut self, label: &str) -> ChartResult<()> {
        self.label = heapless::String::try_from(label)
            .map_err(|_| crate::error::ChartError::InvalidConfiguration)?;
        Ok(())
    }

    fn entry_type(&self) -> &LegendEntryType<C> {
        &self.entry_type
    }

    fn set_entry_type(&mut self, entry_type: LegendEntryType<C>) {
        self.entry_type = entry_type;
    }

    fn is_visible(&self) -> bool {
        self.visible
    }

    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    fn calculate_size(&self, style: &LegendStyle<C>) -> Size {
        let total_width = crate::legend::traits::entry_width(
            &style.spacing,
            style.text.char_width,
            crate::render::glyph_fill::char_count(&self.label),
        );
        Size::new(total_width, style.text.line_height)
    }

    fn render_symbol<D>(
        &self,
        bounds: Rectangle,
        _style: &SymbolStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        match &self.entry_type {
            LegendEntryType::Line {
                color,
                pattern,
                marker,
                ..
            } => {
                draw_line_symbol(bounds, *color, *pattern, marker.as_ref(), target)
                    .map_err(|_| crate::error::ChartError::RenderingError)?;
            }
            LegendEntryType::Bar {
                color,
                border_color,
                border_width,
            }
            | LegendEntryType::Pie {
                color,
                border_color,
                border_width,
            } => {
                draw_box_symbol(bounds, *color, *border_color, *border_width, target)
                    .map_err(|_| crate::error::ChartError::RenderingError)?;
            }
            LegendEntryType::Custom { color, shape, size } => {
                let symbol_size = (*size)
                    .min(bounds.size.width)
                    .min(bounds.size.height)
                    .min(crate::legend::MAX_SYMBOL_SIZE);
                let center = crate::legend::center_of(bounds);
                if !crate::legend::is_drawable_coord(center) {
                    // Symbol arithmetic overflows `i32` this far out.
                    return Ok(());
                }

                crate::legend::symbol::draw_symbol(*shape, center, symbol_size, *color, target)
                    .map_err(|_| crate::error::ChartError::RenderingError)?;
            }
        }

        Ok(())
    }
}

impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> Legend<C> for DefaultLegend<C> {
    type Entry = DefaultLegendEntry<C>;

    fn entries(&self) -> &[Self::Entry] {
        &self.entries
    }

    fn entries_mut(&mut self) -> &mut [Self::Entry] {
        &mut self.entries
    }

    fn add_entry(&mut self, entry: Self::Entry) -> ChartResult<()> {
        self.entries
            .push(entry)
            .map_err(|_| crate::error::ChartError::InvalidConfiguration)
    }

    fn remove_entry(&mut self, index: usize) -> ChartResult<()> {
        if index < self.entries.len() {
            self.entries.remove(index);
            Ok(())
        } else {
            Err(crate::error::ChartError::InvalidConfiguration)
        }
    }

    fn clear_entries(&mut self) {
        self.entries.clear();
    }

    fn position(&self) -> LegendPosition {
        self.position
    }

    fn set_position(&mut self, position: LegendPosition) {
        self.position = position;
    }

    fn orientation(&self) -> LegendOrientation {
        self.orientation
    }

    fn set_orientation(&mut self, orientation: LegendOrientation) {
        self.orientation = orientation;
    }

    fn calculate_size(&self) -> Size {
        DefaultLegend::calculate_size(self)
    }
}

/// Draws the symbol of a line entry: a 1-px horizontal line with the gaps of
/// `pattern`, then `marker` centred on it.
///
/// The line covers the pixels of a 1-px stroked `Line` from `(x + 2, y)` to
/// `(x + width - 2, y)`, where `y` is the vertical centre of `bounds`. Bounds
/// narrower than 3 px get a line over their whole width, and bounds of zero
/// width or height get none.
pub(crate) fn draw_line_symbol<C, D>(
    bounds: Rectangle,
    color: C,
    pattern: LinePattern,
    marker: Option<&MarkerStyle<C>>,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    draw_symbol_line(bounds, color, pattern, target)?;
    match marker {
        Some(marker) => draw_marker(bounds, marker, target),
        None => Ok(()),
    }
}

/// The line of [`draw_line_symbol`], one `fill_solid` per dash.
///
/// A pattern starts with a dash at the left end and is cut off at the right
/// end. Lines longer than [`MAX_SYMBOL_SIZE`] are solid, so that absurd bounds
/// cannot make the loop run for a long time.
fn draw_symbol_line<C, D>(
    bounds: Rectangle,
    color: C,
    pattern: LinePattern,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    if bounds.size.width == 0 || bounds.size.height == 0 {
        return Ok(());
    }
    let y = clamp_i32(bounds.top_left.y as i64 + (bounds.size.height / 2) as i64);
    // The 2-px inset would leave bounds narrower than 3 px.
    let (from, to) = match bounds.size.width {
        width @ 1..=2 => (0, i64::from(width) - 1),
        width => (2, i64::from(width) - 2),
    };
    let a = clamp_i32(bounds.top_left.x as i64 + from);
    let b = clamp_i32(bounds.top_left.x as i64 + to);
    let (left, right) = if a <= b { (a, b) } else { (b, a) };
    let width = (right as i64 - left as i64 + 1).min(u32::MAX as i64) as u32;
    let mut span = |x: i32, len: u32| {
        let rect = Rectangle::new(Point::new(x, y), Size::new(len, 1));
        match crate::chart::axis_line::drawable_rect(rect, target.bounding_box()) {
            Some(rect) => target.fill_solid(&rect, color),
            None => Ok(()),
        }
    };

    // Alternating dash and gap lengths.
    let runs: &[u32] = match pattern {
        LinePattern::Solid | LinePattern::Custom => &[],
        LinePattern::Dashed => &[4, 2],
        LinePattern::Dotted => &[1, 2],
        LinePattern::DashDot => &[4, 2, 1, 2],
    };
    if runs.is_empty() || width > MAX_SYMBOL_SIZE {
        return span(left, width);
    }
    let mut at = 0;
    for (i, &run) in runs.iter().cycle().enumerate() {
        if at >= width {
            break;
        }
        if i % 2 == 0 {
            // `at < width`, so `left + at <= right`.
            span(left + at as i32, run.min(width - at))?;
        }
        at += run;
    }
    Ok(())
}

/// Draws `marker` in the `size` x `size` box centred in `bounds`, with `size`
/// limited to the bounds and to [`MAX_SYMBOL_SIZE`].
// Out of line: inlined, its locals deepen the stack of the whole legend draw.
#[inline(never)]
fn draw_marker<C, D>(
    bounds: Rectangle,
    marker: &MarkerStyle<C>,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let size = marker
        .size
        .min(bounds.size.width)
        .min(bounds.size.height)
        .min(MAX_SYMBOL_SIZE);
    let center = center_of(bounds);
    if size == 0 || !is_drawable_coord(center) {
        return Ok(());
    }
    // For the circle this is the box of `Circle::new`, not of `with_center`:
    // the latter puts an even circle one pixel right and down, outside bounds
    // of the same size.
    let half = (size / 2) as i32;
    let origin = center - Point::new(half, half);
    let color = marker.color;

    let n = size as i32;
    let row = |y| marker_row(marker.shape, n, y);
    let circle = marker.shape == MarkerShape::Circle;
    // One `fill_rows` for all three kinds of rows: each instance of it is a few
    // hundred bytes of flash. The two-span rows are padded with `None`, which
    // changes neither the runs nor the order of the fills.
    symbol::fill_rows(origin, n, color, target, |y| {
        if marker.filled {
            widen(row(y))
        } else if circle {
            widen(symbol::circle_outline_row(n, y))
        } else {
            outline_row(n, y, row)
        }
    })
}

/// `row` with four empty spans after it, the width of [`outline_row`].
fn widen([first, second]: symbol::Row) -> [Option<(i32, i32)>; 6] {
    [first, second, None, None, None, None]
}

/// Columns of row `y` covered by a filled `n` x `n` marker. Like the custom
/// symbols, small shapes other than the circle are drawn as the square.
fn marker_row(shape: MarkerShape, n: i32, y: i32) -> symbol::Row {
    let shape = match shape {
        MarkerShape::Circle => SymbolShape::Circle,
        _ if n < symbol::MIN_SHAPED_SIZE as i32 => SymbolShape::Square,
        MarkerShape::Square => SymbolShape::Square,
        MarkerShape::Triangle => SymbolShape::Triangle,
        MarkerShape::Diamond => SymbolShape::Diamond,
        MarkerShape::Plus => SymbolShape::Cross,
        MarkerShape::Cross => return diagonal_cross_row(n, y),
    };
    symbol::symbol_row(shape, n, y)
}

/// The two diagonals, each `(n / 4) | 1` pixels wide.
fn diagonal_cross_row(n: i32, y: i32) -> symbol::Row {
    let reach = ((n / 4) | 1) / 2;
    let span = |x: i32| ((x - reach).max(0), (x + reach).min(n - 1));
    let (a, b) = (span(y.min(n - 1 - y)), span(y.max(n - 1 - y)));
    if b.0 <= a.1 + 1 {
        [Some((a.0, b.1)), None]
    } else {
        [Some(a), Some(b)]
    }
}

/// The pixels of row `y` that have a 4-neighbour outside the filled shape.
///
/// A filled row has at most two spans, so the columns that are not on the edge
/// form at most four and the edge at most six.
fn outline_row(n: i32, y: i32, row: impl Fn(i32) -> symbol::Row) -> [Option<(i32, i32)>; 6] {
    let has = |spans: &symbol::Row, x: i32| {
        spans
            .iter()
            .flatten()
            .any(|&(first, last)| first <= x && x <= last)
    };
    let cur = row(y);
    let above = if y > 0 { row(y - 1) } else { [None; 2] };
    let below = if y + 1 < n { row(y + 1) } else { [None; 2] };
    let edge = |x: i32| {
        has(&cur, x) && !(has(&cur, x - 1) && has(&cur, x + 1) && has(&above, x) && has(&below, x))
    };

    let mut out = [None; 6];
    let mut len = 0;
    let mut start = None;
    for x in 0..=n {
        match (start, x < n && edge(x)) {
            (None, true) => start = Some(x),
            (Some(first), false) => {
                if let Some(slot) = out.get_mut(len) {
                    *slot = Some((first, x - 1));
                    len += 1;
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// Draws the rectangle of a bar or pie entry: at most 16 x 12, centred in
/// `bounds`, with its border inside.
///
/// The border is limited to half of the smaller side, rounded down.
pub(crate) fn draw_box_symbol<C, D>(
    bounds: Rectangle,
    color: C,
    border_color: Option<C>,
    border_width: u32,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let size = Size::new(bounds.size.width.min(16), bounds.size.height.min(12));
    let origin = centered_origin(bounds, size);
    if !is_drawable_coord(origin) {
        return Ok(());
    }

    let border = border_width.min(size.width.min(size.height) / 2);
    let Some(border_color) = border_color.filter(|_| border > 0) else {
        return Rectangle::new(origin, size)
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(target);
    };

    // At most 8, so the casts and the sums below cannot overflow.
    let b = border as i32;
    let (w, h) = (size.width as i32, size.height as i32);
    let mut fill = |x: i32, y: i32, width: i32, height: i32, color: C| {
        if width > 0 && height > 0 {
            let area = Rectangle::new(
                origin + Point::new(x, y),
                Size::new(width as u32, height as u32),
            );
            target.fill_solid(&area, color)
        } else {
            Ok(())
        }
    };
    fill(0, 0, w, b, border_color)?;
    fill(0, b, b, h - 2 * b, border_color)?;
    fill(b, b, w - 2 * b, h - 2 * b, color)?;
    fill(w - b, b, b, h - 2 * b, border_color)?;
    fill(0, h - b, w, b, border_color)
}

/// Clamp an `i64` coordinate into `i32` instead of wrapping or overflowing.
pub(crate) fn clamp_i32(v: i64) -> i32 {
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Centre of `bounds`, clamped into `i32`.
pub(crate) fn center_of(bounds: Rectangle) -> Point {
    Point::new(
        clamp_i32(bounds.top_left.x as i64 + (bounds.size.width / 2) as i64),
        clamp_i32(bounds.top_left.y as i64 + (bounds.size.height / 2) as i64),
    )
}

/// Top-left of a `size` rectangle centred in `bounds`, clamped into `i32`.
pub(crate) fn centered_origin(bounds: Rectangle, size: Size) -> Point {
    let off = |outer: u32, inner: u32| (outer as i64 - inner as i64) / 2;
    Point::new(
        clamp_i32(bounds.top_left.x as i64 + off(bounds.size.width, size.width)),
        clamp_i32(bounds.top_left.y as i64 + off(bounds.size.height, size.height)),
    )
}

/// Upper bound for a custom legend symbol's diameter; larger values would
/// overflow the `embedded-graphics` circle arithmetic and are never useful.
pub(crate) const MAX_SYMBOL_SIZE: u32 = 256;

/// `true` when `p` is close enough to the origin for circle arithmetic.
pub(crate) fn is_drawable_coord(p: Point) -> bool {
    const LIMIT: u32 = 1 << 28;
    p.x.unsigned_abs() < LIMIT && p.y.unsigned_abs() < LIMIT
}

/// `true` when `r` can be handed to `embedded-graphics` without its corner
/// arithmetic overflowing `i32`.
pub(crate) fn rect_fits_i32(r: Rectangle) -> bool {
    let end = |p: i32, len: u32| p as i64 + len as i64;
    end(r.top_left.x, r.size.width) < i32::MAX as i64
        && end(r.top_left.y, r.size.height) < i32::MAX as i64
}

#[cfg(test)]
mod circle_marker_tests {
    use super::*;
    use embedded_graphics::{
        pixelcolor::BinaryColor,
        primitives::{Circle, PrimitiveStyleBuilder, StrokeAlignment},
    };

    /// Room for the largest circle and a margin on every side.
    const N: usize = MAX_SYMBOL_SIZE as usize + 8;

    /// Pixel grid; the default `fill_solid` ends in `draw_iter`.
    #[derive(PartialEq)]
    struct Grid([[bool; N]; N]);

    impl OriginDimensions for Grid {
        fn size(&self) -> Size {
            Size::new(N as u32, N as u32)
        }
    }

    impl DrawTarget for Grid {
        type Color = BinaryColor;
        type Error = core::convert::Infallible;

        fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
            &mut self,
            pixels: I,
        ) -> Result<(), Self::Error> {
            for Pixel(p, _) in pixels {
                // Panics on a pixel outside the grid.
                self.0[p.y as usize][p.x as usize] = true;
            }
            Ok(())
        }
    }

    #[test]
    fn circle_marker_is_the_styled_circle() {
        let outline = PrimitiveStyleBuilder::new()
            .stroke_color(BinaryColor::On)
            .stroke_width(1)
            .stroke_alignment(StrokeAlignment::Inside)
            .build();
        for size in 0..=MAX_SYMBOL_SIZE {
            for filled in [true, false] {
                let bounds = Rectangle::new(Point::new(3, 3), Size::new_equal(size));
                let marker = MarkerStyle::new(MarkerShape::Circle, BinaryColor::On, size, filled);
                let mut got = Grid([[false; N]; N]);
                draw_marker(bounds, &marker, &mut got).unwrap();

                let half = (size / 2) as i32;
                let style = if filled {
                    PrimitiveStyle::with_fill(BinaryColor::On)
                } else {
                    outline
                };
                let mut expected = Grid([[false; N]; N]);
                Circle::new(center_of(bounds) - Point::new(half, half), size)
                    .into_styled(style)
                    .draw(&mut expected)
                    .unwrap();
                assert!(got == expected, "size {size} filled {filled}");
            }
        }
    }
}
