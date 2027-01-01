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
        /// Line width.
        ///
        /// Not honoured: the symbol line is always 1 pixel, also for the 2 that
        /// the builder stores.
        width: u32,
        /// Line pattern of the symbol line, as `dash, gap` pixels from its left
        /// end: `Dashed` 4, 2; `Dotted` 1, 2; `DashDot` 4, 2, 1, 2. `Custom`
        /// is drawn solid.
        ///
        /// The line is 3 pixels shorter than the symbol area is wide (17 in the
        /// legend renderers), and a pattern is cut off where it ends, so a
        /// line of 6 pixels or less shows no second dash. Lines over 256 pixels
        /// are solid. A marker covers the middle of the line.
        pattern: crate::style::LinePattern,
        /// Optional marker, centred on the symbol line
        marker: Option<MarkerStyle<C>>,
    },
    /// Bar entry for bar charts
    Bar {
        /// Fill color
        color: C,
        /// Optional border color
        border_color: Option<C>,
        /// Border width, drawn inside the symbol rectangle and limited to half
        /// of its smaller side. No border without a `border_color`.
        border_width: u32,
    },
    /// Pie entry for pie charts
    Pie {
        /// Fill color
        color: C,
        /// Optional border color
        border_color: Option<C>,
        /// Border width, drawn inside the symbol rectangle and limited to half
        /// of its smaller side. No border without a `border_color`.
        border_width: u32,
    },
    /// Custom symbol entry
    Custom {
        /// Symbol color
        color: C,
        /// Symbol shape
        shape: SymbolShape,
        /// Symbol size in pixels, cut to the smaller side of the symbol area and
        /// to 256
        size: u32,
    },
}

/// Marker styles for line entries
///
/// The marker fits a `size` x `size` box centred on the line symbol; `size` is
/// limited to the symbol area and to 256. A marker that is not `filled` is the
/// 1-pixel edge of the filled one, with the line showing inside it. Below 5
/// pixels, triangle, diamond, cross and plus are drawn as the square.
///
/// The diagonal arms of the cross are `(size / 4) | 1` pixels wide, measured
/// along a row. The arms of the plus are `size / 4` pixels wide, at least 1,
/// and 1 more where needed to have the parity of `size`. For sizes 5, 6, 7 and
/// 8 the cross has arms of 1, 1, 1 and 3 pixels, and the plus of 1, 2, 1 and 2.
/// So the cross looks the same filled and outlined at 5 to 7 pixels but not at
/// 8, and filled and outlined plus differ only in the centre pixel at 5 and 7
/// and in the four centre pixels at 6 and 8.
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
    /// Cross marker: two diagonals
    Cross,
    /// Plus marker: upright
    Plus,
}

/// Available symbol shapes for custom entries
///
/// The symbol is filled and fits a `size` x `size` box centred in the symbol
/// area (`size` is limited to that area and to 256). Below 5 px, triangle,
/// diamond, star and cross are drawn as the square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SymbolShape {
    /// Circle symbol
    Circle,
    /// Square symbol
    Square,
    /// Triangle symbol, apex up
    Triangle,
    /// Diamond symbol
    Diamond,
    /// Five-pointed star symbol, apex up
    Star,
    /// Cross symbol: an upright plus
    Cross,
}

/// Standard legend implementation
///
/// Entries keep the order in which they were added; removing one does not
/// reorder the others.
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
    label: heapless::String<64, u8>,
    /// Entry type
    entry_type: LegendEntryType<C>,
    /// Visibility flag
    visible: bool,
}

/// Compact legend for space-constrained environments
///
/// Entries keep the order in which they were added; removing one does not
/// reorder the others.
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

    /// A legend that takes over entries collected elsewhere.
    pub(crate) fn from_parts(
        entries: heapless::Vec<CompactLegendEntry<C>, 8>,
        position: LegendPosition,
        orientation: LegendOrientation,
        style: LegendStyle<C>,
    ) -> Self {
        Self {
            entries,
            position,
            orientation,
            style,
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
    ///
    /// The legend holds at most 8 entries, visible and hidden ones together.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if the legend already has 8
    /// entries. The legend stays unchanged, and `entry` is dropped.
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

    /// Add an entry to the legend
    ///
    /// The legend holds at most 8 entries, visible and hidden ones together.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if the legend already has 8
    /// entries. The legend stays unchanged, and `entry` is dropped.
    fn add_entry(&mut self, entry: Self::Entry) -> ChartResult<()> {
        self.entries
            .push(entry)
            .map_err(|_| ChartError::InvalidConfiguration)?;
        Ok(())
    }

    fn remove_entry(&mut self, index: usize) -> ChartResult<()> {
        if index < self.entries.len() {
            self.entries.remove(index);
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
    ///
    /// The label holds at most 16 bytes of UTF-8. The limit counts bytes, not
    /// characters, so a label with non-ASCII characters fits fewer of them.
    /// A longer label is refused, not truncated.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if `label` is longer than 16
    /// bytes. No entry is created.
    ///
    /// # Examples
    ///
    /// ```
    /// use embedded_charts::error::ChartError;
    /// use embedded_charts::legend::types::{CompactLegendEntry, LegendEntryType};
    /// use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
    ///
    /// let bar = LegendEntryType::Bar {
    ///     color: Rgb565::RED,
    ///     border_color: None,
    ///     border_width: 0,
    /// };
    /// // 8 characters of 2 bytes each fill the 16 bytes.
    /// assert!(CompactLegendEntry::new("éééééééé", bar.clone()).is_ok());
    /// // 9 characters are 18 bytes.
    /// assert!(matches!(
    ///     CompactLegendEntry::new("ééééééééé", bar),
    ///     Err(ChartError::InvalidConfiguration)
    /// ));
    /// ```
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
/// Entries keep the order in which they were added; removing one does not
/// reorder the others.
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
    ///
    /// The legend holds at most 12 entries, visible and hidden ones together.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if the legend already has 12
    /// entries. The legend stays unchanged, and `entry` is dropped.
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

    /// Add an entry to the legend
    ///
    /// The legend holds at most 12 entries, visible and hidden ones together.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if the legend already has 12
    /// entries. The legend stays unchanged, and `entry` is dropped.
    fn add_entry(&mut self, entry: Self::Entry) -> ChartResult<()> {
        self.entries
            .push(entry)
            .map_err(|_| ChartError::InvalidConfiguration)?;
        Ok(())
    }

    fn remove_entry(&mut self, index: usize) -> ChartResult<()> {
        if index < self.entries.len() {
            self.entries.remove(index);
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
    label: heapless::String<32, u8>,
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
    ///
    /// The label holds at most 32 bytes of UTF-8. The limit counts bytes, not
    /// characters, so a label with non-ASCII characters fits fewer of them.
    /// A longer label is refused, not truncated.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if `label` is longer than 32
    /// bytes. No entry is created.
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
    ///
    /// This currently has no effect: nothing reads it.
    pub text_offset: Point,
    /// Whether to use automatic layout
    ///
    /// This currently has no effect: nothing reads it.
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

    /// A legend that takes over entries collected elsewhere.
    pub(crate) fn from_parts(
        entries: heapless::Vec<StandardLegendEntry<C>, 16>,
        position: LegendPosition,
        orientation: LegendOrientation,
        style: LegendStyle<C>,
    ) -> Self {
        Self {
            entries,
            position,
            orientation,
            style,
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

    /// Add an entry to the legend
    ///
    /// The legend holds at most 16 entries, visible and hidden ones together.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if the legend already has 16
    /// entries. The legend stays unchanged, and `entry` is dropped.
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
    ///
    /// The label holds at most 64 bytes of UTF-8. The limit counts bytes, not
    /// characters, so a label with non-ASCII characters fits fewer of them.
    /// A longer label is refused, not truncated.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if `label` is longer than 64
    /// bytes. No entry is created.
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

    /// Set the label text for this entry
    ///
    /// The label holds at most 64 bytes of UTF-8. The limit counts bytes, not
    /// characters, so a label with non-ASCII characters fits fewer of them.
    /// A longer label is refused, not truncated.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if `label` is longer than 64
    /// bytes. The entry keeps its old label.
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
                // Draw a small line segment with its marker
                crate::legend::draw_line_symbol(bounds, *color, *pattern, marker.as_ref(), target)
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
                crate::legend::draw_box_symbol(
                    bounds,
                    *color,
                    *border_color,
                    *border_width,
                    target,
                )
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

impl<C: PixelColor> LegendEntry<C> for CompactLegendEntry<C> {
    fn label(&self) -> &str {
        &self.label
    }

    /// Set the label text for this entry
    ///
    /// The label holds at most 16 bytes of UTF-8. The limit counts bytes, not
    /// characters, so a label with non-ASCII characters fits fewer of them.
    /// A longer label is refused, not truncated.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if `label` is longer than 16
    /// bytes. The entry keeps its old label.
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
                // Draw a small line segment with its marker
                crate::legend::draw_line_symbol(bounds, *color, *pattern, marker.as_ref(), target)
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
                crate::legend::draw_box_symbol(
                    bounds,
                    *color,
                    *border_color,
                    *border_width,
                    target,
                )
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
    ///
    /// This currently has no effect: the value is stored, but nothing reads it.
    #[must_use]
    pub fn with_text_offset(mut self, text_offset: Point) -> Self {
        self.text_offset = text_offset;
        self
    }

    /// Set the auto layout
    ///
    /// This currently has no effect: the value is stored, but nothing reads it.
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

    /// Set the label text for this entry
    ///
    /// The label holds at most 32 bytes of UTF-8. The limit counts bytes, not
    /// characters, so a label with non-ASCII characters fits fewer of them.
    /// A longer label is refused, not truncated.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::InvalidConfiguration`] if `label` is longer than 32
    /// bytes. The entry keeps its old label.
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
            crate::render::glyph_fill::char_count(&self.label),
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
        match &self.entry_type {
            LegendEntryType::Line {
                color,
                pattern,
                marker,
                ..
            } => {
                crate::legend::draw_line_symbol(bounds, *color, *pattern, marker.as_ref(), target)
                    .map_err(|_| ChartError::RenderingError)?;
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
                crate::legend::draw_box_symbol(
                    bounds,
                    *color,
                    *border_color,
                    *border_width,
                    target,
                )
                .map_err(|_| ChartError::RenderingError)?;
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
                    .map_err(|_| ChartError::RenderingError)?;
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
