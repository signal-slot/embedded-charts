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
use embedded_graphics::{prelude::*, primitives::Rectangle};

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
                let width = sp
                    .symbol_width
                    .saturating_add(sp.symbol_text_gap)
                    .saturating_add(self.style.text.max_text_width);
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
                        sp.symbol_width
                            .saturating_add(sp.symbol_text_gap)
                            .saturating_add(text_width(&e.label, self.style.text.char_width))
                    })
                    .fold(0u32, |a, w| a.saturating_add(w));
                let spacing_width = (n - 1).saturating_mul(sp.entry_spacing);
                Size::new(total_width.saturating_add(spacing_width), height)
            }
        }
    }
}

/// Width of `label` in a fixed-width font: one `char_width` cell per character.
pub(crate) fn text_width(label: &str, char_width: u32) -> u32 {
    (label.chars().count() as u32).saturating_mul(char_width)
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
        let text_width = text_width(&self.label, style.text.char_width);
        let total_width = style
            .spacing
            .symbol_width
            .saturating_add(style.spacing.symbol_text_gap)
            .saturating_add(text_width);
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
        use embedded_graphics::primitives::{PrimitiveStyle, Rectangle as EgRectangle};

        match &self.entry_type {
            LegendEntryType::Line { color, .. } => {
                crate::legend::draw_symbol_line(bounds, *color, target)
                    .map_err(|_| crate::error::ChartError::RenderingError)?;
            }
            LegendEntryType::Bar { color, .. } | LegendEntryType::Pie { color, .. } => {
                let rect_size = Size::new(bounds.size.width.min(16), bounds.size.height.min(12));
                let rect_pos = crate::legend::centered_origin(bounds, rect_size);
                if !crate::legend::is_drawable_coord(rect_pos) {
                    return Ok(());
                }

                EgRectangle::new(rect_pos, rect_size)
                    .into_styled(PrimitiveStyle::with_fill(*color))
                    .draw(target)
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

/// Draws the 1-px horizontal legend symbol line as one `fill_solid` span.
///
/// Covers exactly the pixels of a 1-px stroked `Line` from `(x + 2, y)` to
/// `(x + width - 2, y)`, where `y` is the vertical centre of `bounds`.
pub(crate) fn draw_symbol_line<C, D>(
    bounds: Rectangle,
    color: C,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let y = clamp_i32(bounds.top_left.y as i64 + (bounds.size.height / 2) as i64);
    let a = clamp_i32(bounds.top_left.x as i64 + 2);
    let b = clamp_i32(bounds.top_left.x as i64 + bounds.size.width as i64 - 2);
    let (left, right) = if a <= b { (a, b) } else { (b, a) };
    let width = (right as i64 - left as i64 + 1).min(u32::MAX as i64) as u32;
    target.fill_solid(
        &Rectangle::new(Point::new(left, y), Size::new(width, 1)),
        color,
    )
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
