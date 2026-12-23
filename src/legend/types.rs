//! Legend type implementations.

use crate::error::{ChartError, ChartResult};
use crate::legend::position::LegendPosition;
use crate::legend::style::{LegendStyle, SymbolStyle};
use crate::legend::traits::{Legend, LegendEntry};
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// Legend orientation options
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum LegendOrientation {
    /// Vertical layout (entries stacked vertically)
    #[default]
    Vertical,
    /// Horizontal layout (entries arranged horizontally)
    Horizontal,
}

/// Types of legend entries
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum LegendEntryType<C: PixelColor> {
    /// Line entry for line charts
    Line {
        /// Line color
        color: C,
        /// Line width
        width: u32,
        /// Line pattern (solid, dashed, etc.)
        pattern: crate::style::LinePattern,
        /// Optional marker
        marker: Option<MarkerStyle<C>>,
    },
    /// Bar entry for bar charts
    Bar {
        /// Fill color
        color: C,
        /// Optional border color
        border_color: Option<C>,
        /// Border width
        border_width: u32,
    },
    /// Pie entry for pie charts
    Pie {
        /// Fill color
        color: C,
        /// Optional border color
        border_color: Option<C>,
        /// Border width
        border_width: u32,
    },
    /// Custom symbol entry
    Custom {
        /// Symbol color
        color: C,
        /// Symbol shape
        shape: SymbolShape,
        /// Symbol size
        size: u32,
    },
}

/// Marker styles for line entries
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct MarkerStyle<C: PixelColor> {
    /// Marker shape
    pub shape: MarkerShape,
    /// Marker color
    pub color: C,
    /// Marker size
    pub size: u32,
    /// Whether to fill the marker
    pub filled: bool,
}

/// Available marker shapes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MarkerShape {
    /// Circle marker
    Circle,
    /// Square marker
    Square,
    /// Triangle marker
    Triangle,
    /// Diamond marker
    Diamond,
    /// Cross marker
    Cross,
    /// Plus marker
    Plus,
}

/// Available symbol shapes for custom entries
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SymbolShape {
    /// Circle symbol
    Circle,
    /// Square symbol
    Square,
    /// Triangle symbol
    Triangle,
    /// Diamond symbol
    Diamond,
    /// Star symbol
    Star,
    /// Cross symbol
    Cross,
}

/// Standard legend implementation
#[derive(Debug, Clone)]
pub struct StandardLegend<C: PixelColor> {
    /// Legend entries
    entries: heapless::Vec<StandardLegendEntry<C>, 16>,
    /// Legend position
    position: LegendPosition,
    /// Legend orientation
    orientation: LegendOrientation,
    /// Legend style
    style: LegendStyle<C>,
}

/// Standard legend entry
#[derive(Debug, Clone)]
pub struct StandardLegendEntry<C: PixelColor> {
    /// Entry label
    label: heapless::String<64>,
    /// Entry type
    entry_type: LegendEntryType<C>,
    /// Visibility flag
    visible: bool,
}

/// Compact legend for space-constrained environments
///
/// [`calculate_size`](Legend::calculate_size) counts the visible entries only,
/// and is zero when there is none. Each entry has the size its
/// [`calculate_size`](LegendEntry::calculate_size) gives for the legend's style,
/// with `spacing.entry_spacing` between entries. No renderer in this crate draws
/// or lays out this type.
#[derive(Debug, Clone)]
pub struct CompactLegend<C: PixelColor> {
    /// Legend entries (limited capacity)
    entries: heapless::Vec<CompactLegendEntry<C>, 8>,
    /// Legend position
    position: LegendPosition,
    /// Legend orientation
    orientation: LegendOrientation,
    /// Legend style
    style: LegendStyle<C>,
}

impl<C: PixelColor> CompactLegend<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new compact legend
    pub fn new(position: LegendPosition) -> Self {
        Self {
            entries: heapless::Vec::new(),
            position,
            orientation: LegendOrientation::Vertical,
            style: LegendStyle::compact(),
        }
    }

    /// Set the legend orientation
    pub fn set_orientation(&mut self, orientation: LegendOrientation) {
        self.orientation = orientation;
    }

    /// Set the legend style
    ///
    /// The style affects the result of
    /// [`calculate_size`](Legend::calculate_size) and nothing else, through
    /// `text.char_width`, `text.line_height`, `spacing.symbol_width`,
    /// `spacing.symbol_text_gap` and `spacing.entry_spacing`.
    pub fn set_style(&mut self, style: LegendStyle<C>) {
        self.style = style;
    }

    /// Add an entry to the legend
    pub fn add_entry(&mut self, entry: CompactLegendEntry<C>) -> ChartResult<()> {
        self.entries
            .push(entry)
            .map_err(|_| ChartError::InvalidConfiguration)?;
        Ok(())
    }
}

impl<C: PixelColor> crate::legend::traits::Legend<C> for CompactLegend<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Entry = CompactLegendEntry<C>;

    fn position(&self) -> LegendPosition {
        self.position
    }

    fn orientation(&self) -> LegendOrientation {
        self.orientation
    }

    fn entries(&self) -> &[Self::Entry] {
        &self.entries
    }

    fn entries_mut(&mut self) -> &mut [Self::Entry] {
        &mut self.entries
    }

    fn add_entry(&mut self, entry: Self::Entry) -> ChartResult<()> {
        self.entries
            .push(entry)
            .map_err(|_| ChartError::InvalidConfiguration)?;
        Ok(())
    }

    fn remove_entry(&mut self, index: usize) -> ChartResult<()> {
        if index < self.entries.len() {
            self.entries.swap_remove(index);
            Ok(())
        } else {
            Err(ChartError::InvalidConfiguration)
        }
    }

    fn clear_entries(&mut self) {
        self.entries.clear();
    }

    fn set_position(&mut self, position: LegendPosition) {
        self.position = position;
    }

    fn set_orientation(&mut self, orientation: LegendOrientation) {
        self.orientation = orientation;
    }

    fn calculate_size(&self) -> embedded_graphics::prelude::Size {
        arranged_size(
            self.orientation,
            self.style.spacing.entry_spacing,
            self.entries
                .iter()
                .filter(|e| e.visible)
                .map(|e| e.calculate_size(&self.style)),
        )
    }
}

/// Compact legend entry with shorter labels
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct CompactLegendEntry<C: PixelColor> {
    /// Entry label (shorter for compact display)
    pub label: heapless::String<16>,
    /// Entry type
    pub entry_type: LegendEntryType<C>,
    /// Visibility flag
    pub visible: bool,
}

impl<C: PixelColor> CompactLegendEntry<C> {
    /// Create a new compact legend entry
    pub fn new(label: &str, entry_type: LegendEntryType<C>) -> ChartResult<Self> {
        let mut label_string = heapless::String::new();
        label_string
            .push_str(label)
            .map_err(|_| ChartError::InvalidConfiguration)?;
        Ok(Self {
            label: label_string,
            entry_type,
            visible: true,
        })
    }
}

/// Custom legend for specialized layouts
///
/// [`calculate_size`](Legend::calculate_size) counts the visible entries only,
/// and is zero when there is none. Each entry has the size its
/// [`calculate_size`](LegendEntry::calculate_size) gives for the legend's style,
/// with [`CustomLayoutParams::entry_spacing`] between entries. A
/// [`CustomLayoutParams::symbol_size`] above `spacing.symbol_width` widens each
/// entry by the difference, and one above `text.line_height` makes it that high.
/// An entry with a size override has exactly that size. `text_offset` and
/// `auto_layout` do not affect the size. No renderer in this crate draws or
/// lays out this type.
#[derive(Debug, Clone)]
pub struct CustomLegend<C: PixelColor> {
    /// Legend entries
    entries: heapless::Vec<CustomLegendEntry<C>, 12>,
    /// Legend position
    position: LegendPosition,
    /// Legend orientation
    orientation: LegendOrientation,
    /// Legend style
    style: LegendStyle<C>,
    /// Custom layout parameters
    layout_params: CustomLayoutParams,
}

impl<C: PixelColor> CustomLegend<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new custom legend
    pub fn new(position: LegendPosition) -> Self {
        Self {
            entries: heapless::Vec::new(),
            position,
            orientation: LegendOrientation::Vertical,
            style: LegendStyle::new(),
            layout_params: CustomLayoutParams::default(),
        }
    }

    /// Set the legend orientation
    pub fn set_orientation(&mut self, orientation: LegendOrientation) {
        self.orientation = orientation;
    }

    /// Set the legend style
    ///
    /// The style affects the result of
    /// [`calculate_size`](Legend::calculate_size) and nothing else, through
    /// `text.char_width`, `text.line_height`, `spacing.symbol_width` and
    /// `spacing.symbol_text_gap`. The gap between entries comes from the layout
    /// parameters, not from `spacing.entry_spacing`.
    pub fn set_style(&mut self, style: LegendStyle<C>) {
        self.style = style;
    }

    /// Set custom layout parameters
    pub fn set_layout_params(&mut self, params: CustomLayoutParams) {
        self.layout_params = params;
    }

    /// Add an entry to the legend
    pub fn add_entry(&mut self, entry: CustomLegendEntry<C>) -> ChartResult<()> {
        self.entries
            .push(entry)
            .map_err(|_| ChartError::InvalidConfiguration)?;
        Ok(())
    }
}

impl<C: PixelColor> crate::legend::traits::Legend<C> for CustomLegend<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Entry = CustomLegendEntry<C>;

    fn position(&self) -> LegendPosition {
        self.position
    }

    fn orientation(&self) -> LegendOrientation {
        self.orientation
    }

    fn entries(&self) -> &[Self::Entry] {
        &self.entries
    }

    fn entries_mut(&mut self) -> &mut [Self::Entry] {
        &mut self.entries
    }

    fn add_entry(&mut self, entry: Self::Entry) -> ChartResult<()> {
        self.entries
            .push(entry)
            .map_err(|_| ChartError::InvalidConfiguration)?;
        Ok(())
    }

    fn remove_entry(&mut self, index: usize) -> ChartResult<()> {
        if index < self.entries.len() {
            self.entries.swap_remove(index);
            Ok(())
        } else {
            Err(ChartError::InvalidConfiguration)
        }
    }

    fn clear_entries(&mut self) {
        self.entries.clear();
    }

    fn set_position(&mut self, position: LegendPosition) {
        self.position = position;
    }

    fn set_orientation(&mut self, orientation: LegendOrientation) {
        self.orientation = orientation;
    }

    fn calculate_size(&self) -> embedded_graphics::prelude::Size {
        let symbol_size = self.layout_params.symbol_size;
        // Widths below 4 count as 4, as in the entry width.
        let extra_width = symbol_size.saturating_sub(self.style.spacing.symbol_width.max(4));
        arranged_size(
            self.orientation,
            self.layout_params.entry_spacing,
            self.entries.iter().filter(|e| e.visible).map(|e| {
                let size = e.calculate_size(&self.style);
                if e.size_override.is_some() {
                    size
                } else {
                    Size::new(
                        size.width.saturating_add(extra_width),
                        size.height.max(symbol_size),
                    )
                }
            }),
        )
    }
}

/// Size of entries of the given sizes placed in a column or a row, `gap` apart.
/// Zero without entries.
fn arranged_size(
    orientation: LegendOrientation,
    gap: u32,
    sizes: impl Iterator<Item = Size>,
) -> Size {
    sizes
        .reduce(|total, next| match orientation {
            LegendOrientation::Vertical => Size::new(
                total.width.max(next.width),
                total.height.saturating_add(gap).saturating_add(next.height),
            ),
            LegendOrientation::Horizontal => Size::new(
                total.width.saturating_add(gap).saturating_add(next.width),
                total.height.max(next.height),
            ),
        })
        .unwrap_or(Size::zero())
}

/// Custom legend entry with additional metadata
#[derive(Debug, Clone)]
pub struct CustomLegendEntry<C: PixelColor> {
    /// Entry label
    label: heapless::String<32>,
    /// Entry type
    entry_type: LegendEntryType<C>,
    /// Visibility flag
    visible: bool,
    /// Custom positioning offset
    #[allow(dead_code)]
    offset: Point,
    /// Custom size override
    size_override: Option<Size>,
}

impl<C: PixelColor> CustomLegendEntry<C> {
    /// Create a new custom legend entry
    pub fn new(label: &str, entry_type: LegendEntryType<C>) -> ChartResult<Self> {
        let mut label_string = heapless::String::new();
        label_string
            .push_str(label)
            .map_err(|_| ChartError::InvalidConfiguration)?;
        Ok(Self {
            label: label_string,
            entry_type,
            visible: true,
            offset: embedded_graphics::prelude::Point::zero(),
            size_override: None,
        })
    }
}

/// Custom layout parameters
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct CustomLayoutParams {
    /// Custom entry spacing
    pub entry_spacing: u32,
    /// Custom symbol size
    pub symbol_size: u32,
    /// Custom text offset
    pub text_offset: Point,
    /// Whether to use automatic layout
    pub auto_layout: bool,
}

// Implementation for StandardLegend
impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> StandardLegend<C> {
    /// Create a new standard legend
    pub fn new(position: LegendPosition) -> Self {
        Self {
            entries: heapless::Vec::new(),
            position,
            orientation: LegendOrientation::Vertical,
            style: LegendStyle::default(),
        }
    }

    /// Set the legend style
    pub fn set_style(&mut self, style: LegendStyle<C>) {
        self.style = style;
    }

    /// Get the legend style
    pub fn style(&self) -> &LegendStyle<C> {
        &self.style
    }
}

impl<C: PixelColor> Legend<C> for StandardLegend<C> {
    type Entry = StandardLegendEntry<C>;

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
        if self.entries.is_empty() {
            return Size::zero();
        }

        let visible_entries = || self.entries.iter().filter(|e| e.visible);
        if visible_entries().next().is_none() {
            return Size::zero();
        }

        match self.orientation {
            LegendOrientation::Vertical => {
                let max_width = visible_entries()
                    .map(|e| e.calculate_size(&self.style).width)
                    .max()
                    .unwrap_or(0);
                let total_height = visible_entries()
                    .map(|e| e.calculate_size(&self.style).height)
                    .fold(0u32, |a, h| a.saturating_add(h))
                    .saturating_add(
                        (visible_entries().count().saturating_sub(1) as u32)
                            .saturating_mul(self.style.spacing.entry_spacing),
                    );
                Size::new(max_width, total_height)
            }
            LegendOrientation::Horizontal => {
                let total_width = visible_entries()
                    .map(|e| e.calculate_size(&self.style).width)
                    .fold(0u32, |a, h| a.saturating_add(h))
                    .saturating_add(
                        (visible_entries().count().saturating_sub(1) as u32)
                            .saturating_mul(self.style.spacing.entry_spacing),
                    );
                let max_height = visible_entries()
                    .map(|e| e.calculate_size(&self.style).height)
                    .max()
                    .unwrap_or(0);
                Size::new(total_width, max_height)
            }
        }
    }
}

// Implementation for StandardLegendEntry
impl<C: PixelColor> StandardLegendEntry<C> {
    /// Create a new standard legend entry
    pub fn new(label: &str, entry_type: LegendEntryType<C>) -> ChartResult<Self> {
        let label_string = heapless::String::try_from(label)
            .map_err(|_| crate::error::ChartError::InvalidConfiguration)?;

        Ok(Self {
            label: label_string,
            entry_type,
            visible: true,
        })
    }
}

impl<C: PixelColor> LegendEntry<C> for StandardLegendEntry<C> {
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
            self.label.chars().count(),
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
        use embedded_graphics::primitives::{Circle, PrimitiveStyle, Rectangle as EgRectangle};

        match &self.entry_type {
            LegendEntryType::Line { color, .. } => {
                // Draw a small line segment
                crate::legend::draw_symbol_line(bounds, *color, target)
                    .map_err(|_| crate::error::ChartError::RenderingError)?;
            }
            LegendEntryType::Bar { color, .. } | LegendEntryType::Pie { color, .. } => {
                // Draw a small rectangle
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
                    // embedded-graphics circles overflow `i32` this far out.
                    return Ok(());
                }

                match shape {
                    SymbolShape::Circle => {
                        Circle::with_center(center, symbol_size)
                            .into_styled(PrimitiveStyle::with_fill(*color))
                            .draw(target)
                            .map_err(|_| crate::error::ChartError::RenderingError)?;
                    }
                    SymbolShape::Square => {
                        let rect_size = Size::new(symbol_size, symbol_size);
                        let rect_pos = Point::new(
                            crate::legend::clamp_i32(center.x as i64 - (symbol_size / 2) as i64),
                            crate::legend::clamp_i32(center.y as i64 - (symbol_size / 2) as i64),
                        );
                        EgRectangle::new(rect_pos, rect_size)
                            .into_styled(PrimitiveStyle::with_fill(*color))
                            .draw(target)
                            .map_err(|_| crate::error::ChartError::RenderingError)?;
                    }
                    _ => {
                        // For other shapes, draw a circle as fallback
                        Circle::with_center(center, symbol_size)
                            .into_styled(PrimitiveStyle::with_fill(*color))
                            .draw(target)
                            .map_err(|_| crate::error::ChartError::RenderingError)?;
                    }
                }
            }
        }

        Ok(())
    }
}

impl<C: PixelColor> LegendEntry<C> for CompactLegendEntry<C> {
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
            self.label.chars().count(),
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
        use embedded_graphics::primitives::{Circle, PrimitiveStyle, Rectangle as EgRectangle};

        match &self.entry_type {
            LegendEntryType::Line { color, .. } => {
                // Draw a small line segment
                crate::legend::draw_symbol_line(bounds, *color, target)
                    .map_err(|_| crate::error::ChartError::RenderingError)?;
            }
            LegendEntryType::Bar { color, .. } | LegendEntryType::Pie { color, .. } => {
                // Draw a small rectangle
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
                    // embedded-graphics circles overflow `i32` this far out.
                    return Ok(());
                }

                match shape {
                    SymbolShape::Circle => {
                        Circle::with_center(center, symbol_size)
                            .into_styled(PrimitiveStyle::with_fill(*color))
                            .draw(target)
                            .map_err(|_| crate::error::ChartError::RenderingError)?;
                    }
                    SymbolShape::Square => {
                        let rect_size = Size::new(symbol_size, symbol_size);
                        let rect_pos = Point::new(
                            crate::legend::clamp_i32(center.x as i64 - (symbol_size / 2) as i64),
                            crate::legend::clamp_i32(center.y as i64 - (symbol_size / 2) as i64),
                        );
                        EgRectangle::new(rect_pos, rect_size)
                            .into_styled(PrimitiveStyle::with_fill(*color))
                            .draw(target)
                            .map_err(|_| crate::error::ChartError::RenderingError)?;
                    }
                    _ => {
                        // For other shapes, draw a circle as fallback
                        Circle::with_center(center, symbol_size)
                            .into_styled(PrimitiveStyle::with_fill(*color))
                            .draw(target)
                            .map_err(|_| crate::error::ChartError::RenderingError)?;
                    }
                }
            }
        }

        Ok(())
    }
}

// Similar implementations for CompactLegend and CustomLegend would follow the same pattern
// but with their respective constraints and features

impl<C: PixelColor> MarkerStyle<C> {
    /// Create a new marker style
    pub fn new(shape: MarkerShape, color: C, size: u32, filled: bool) -> Self {
        Self {
            shape,
            color,
            size,
            filled,
        }
    }

    /// Set the shape
    #[must_use]
    pub fn with_shape(mut self, shape: MarkerShape) -> Self {
        self.shape = shape;
        self
    }

    /// Set the color
    #[must_use]
    pub fn with_color(mut self, color: C) -> Self {
        self.color = color;
        self
    }

    /// Set the size
    #[must_use]
    pub fn with_size(mut self, size: u32) -> Self {
        self.size = size;
        self
    }

    /// Set the filled
    #[must_use]
    pub fn with_filled(mut self, filled: bool) -> Self {
        self.filled = filled;
        self
    }
}

impl CustomLayoutParams {
    /// Set the entry spacing
    #[must_use]
    pub fn with_entry_spacing(mut self, entry_spacing: u32) -> Self {
        self.entry_spacing = entry_spacing;
        self
    }

    /// Set the symbol size
    #[must_use]
    pub fn with_symbol_size(mut self, symbol_size: u32) -> Self {
        self.symbol_size = symbol_size;
        self
    }

    /// Set the text offset
    #[must_use]
    pub fn with_text_offset(mut self, text_offset: Point) -> Self {
        self.text_offset = text_offset;
        self
    }

    /// Set the auto layout
    #[must_use]
    pub fn with_auto_layout(mut self, auto_layout: bool) -> Self {
        self.auto_layout = auto_layout;
        self
    }
}

impl<C: PixelColor> CompactLegendEntry<C> {
    /// Set whether the entry is visible
    #[must_use]
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }
}

impl Default for CustomLayoutParams {
    fn default() -> Self {
        Self {
            entry_spacing: 8,
            symbol_size: 16,
            text_offset: Point::new(20, 0),
            auto_layout: true,
        }
    }
}

// Implementation of LegendEntry trait for CustomLegendEntry
impl<C: PixelColor> LegendEntry<C> for CustomLegendEntry<C> {
    fn label(&self) -> &str {
        &self.label
    }

    fn set_label(&mut self, label: &str) -> ChartResult<()> {
        self.label =
            heapless::String::try_from(label).map_err(|_| ChartError::InvalidConfiguration)?;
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
            self.label.chars().count(),
        );

        // Use size override if available
        if let Some(size_override) = self.size_override {
            size_override
        } else {
            Size::new(total_width, style.text.line_height)
        }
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
        use embedded_graphics::primitives::{Circle, PrimitiveStyle, Rectangle as EgRectangle};

        match &self.entry_type {
            LegendEntryType::Line { color, .. } => {
                crate::legend::draw_symbol_line(bounds, *color, target)
                    .map_err(|_| ChartError::RenderingError)?;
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
                    .map_err(|_| ChartError::RenderingError)?;
            }
            LegendEntryType::Custom { color, shape, size } => {
                let symbol_size = (*size)
                    .min(bounds.size.width)
                    .min(bounds.size.height)
                    .min(crate::legend::MAX_SYMBOL_SIZE);
                let center = crate::legend::center_of(bounds);
                if !crate::legend::is_drawable_coord(center) {
                    // embedded-graphics circles overflow `i32` this far out.
                    return Ok(());
                }

                match shape {
                    SymbolShape::Circle => {
                        Circle::with_center(center, symbol_size)
                            .into_styled(PrimitiveStyle::with_fill(*color))
                            .draw(target)
                            .map_err(|_| ChartError::RenderingError)?;
                    }
                    SymbolShape::Square => {
                        let half_size = symbol_size / 2;
                        let rect_pos = Point::new(
                            crate::legend::clamp_i32(center.x as i64 - half_size as i64),
                            crate::legend::clamp_i32(center.y as i64 - half_size as i64),
                        );
                        EgRectangle::new(rect_pos, Size::new(symbol_size, symbol_size))
                            .into_styled(PrimitiveStyle::with_fill(*color))
                            .draw(target)
                            .map_err(|_| ChartError::RenderingError)?;
                    }
                    _ => {
                        // For other shapes, default to circle
                        Circle::with_center(center, symbol_size)
                            .into_styled(PrimitiveStyle::with_fill(*color))
                            .draw(target)
                            .map_err(|_| ChartError::RenderingError)?;
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod size_override_tests {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    // No public API sets `size_override`, so this cannot be an integration test.
    #[test]
    fn size_override_is_the_entry_size() {
        let mut legend = CustomLegend::<Rgb565>::new(LegendPosition::Right);
        legend.set_layout_params(CustomLayoutParams::default().with_symbol_size(100));
        let mut entry = CustomLegendEntry::new(
            "a long label",
            LegendEntryType::Bar {
                color: Rgb565::RED,
                border_color: None,
                border_width: 0,
            },
        )
        .unwrap();
        entry.size_override = Some(Size::new(7, 5));
        legend.add_entry(entry.clone()).unwrap();
        legend.add_entry(entry).unwrap();
        assert_eq!(legend.calculate_size(), Size::new(7, 5 + 8 + 5));
        legend.set_orientation(LegendOrientation::Horizontal);
        assert_eq!(legend.calculate_size(), Size::new(7 + 8 + 7, 5));
    }
}
