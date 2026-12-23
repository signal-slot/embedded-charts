//! Core traits for legend implementations.

use crate::error::ChartResult;
use crate::legend::style::SpacingStyle;
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// Main trait for legend implementations
pub trait Legend<C: PixelColor> {
    /// The type of legend entries this legend contains
    type Entry: LegendEntry<C>;

    /// Get all legend entries
    fn entries(&self) -> &[Self::Entry];

    /// Get mutable access to legend entries
    fn entries_mut(&mut self) -> &mut [Self::Entry];

    /// Add a new entry to the legend
    fn add_entry(&mut self, entry: Self::Entry) -> ChartResult<()>;

    /// Remove an entry by index
    fn remove_entry(&mut self, index: usize) -> ChartResult<()>;

    /// Clear all entries
    fn clear_entries(&mut self);

    /// Get the legend position
    fn position(&self) -> crate::legend::position::LegendPosition;

    /// Set the legend position
    fn set_position(&mut self, position: crate::legend::position::LegendPosition);

    /// Get the legend orientation
    fn orientation(&self) -> crate::legend::types::LegendOrientation;

    /// Set the legend orientation
    fn set_orientation(&mut self, orientation: crate::legend::types::LegendOrientation);

    /// Calculate the required size for this legend
    fn calculate_size(&self) -> Size;

    /// Check if the legend is empty
    fn is_empty(&self) -> bool {
        self.entries().is_empty()
    }

    /// Get the number of visible entries
    fn visible_entry_count(&self) -> usize {
        self.entries().iter().filter(|e| e.is_visible()).count()
    }
}

/// Trait for rendering legends to a display target
pub trait LegendRenderer<C: PixelColor> {
    /// The legend type this renderer can handle
    type Legend: Legend<C>;

    /// Render the legend to the target display
    ///
    /// # Entries that do not fit
    /// [`DefaultLegendRenderer`] and [`StandardLegendRenderer`] place the
    /// visible entries from the top left of `viewport` and draw an entry only
    /// if its rectangle lies inside `viewport` in the direction in which the
    /// entries run: down for a vertical legend, right for a horizontal one.
    /// The first entry that does not fit ends the legend. This holds for the
    /// first entry too: in a viewport lower than `style.text.line_height` a
    /// vertical legend draws its background and border but no entry. A
    /// viewport at least as large as the legend's
    /// [`calculate_size`](Legend::calculate_size) holds every visible entry.
    ///
    /// Only the running direction is checked, and nothing is clipped: a label
    /// too long for the width of a vertical legend is not cut, and the entries
    /// of a horizontal legend are drawn however low the viewport is. The labels
    /// are 10 px high, so with a `line_height` below 11 a glyph can reach past
    /// its entry rectangle.
    ///
    /// # Arguments
    /// * `legend` - The legend to render
    /// * `viewport` - The area to render the legend in
    /// * `target` - The display target to render to
    fn render<D>(
        &self,
        legend: &Self::Legend,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;

    /// Calculate the layout for legend entries within the viewport
    ///
    /// Returns the rectangles of the entries that [`render`](Self::render)
    /// draws, in order; hidden entries and entries that do not fit have none.
    ///
    /// # Errors
    /// [`ChartError::InvalidConfiguration`](crate::error::ChartError::InvalidConfiguration)
    /// if more than 8 entries fit, which is all the return value holds.
    /// `render` has no such limit.
    ///
    /// # Arguments
    /// * `legend` - The legend to calculate layout for
    /// * `viewport` - The available area for the legend
    fn calculate_layout(
        &self,
        legend: &Self::Legend,
        viewport: Rectangle,
    ) -> ChartResult<heapless::Vec<Rectangle, 8>>;

    /// Render a single legend entry
    ///
    /// This method takes no legend style, so the implementations in this crate
    /// draw the label in black here, with the symbol and text positions of the
    /// default [`SpacingStyle`](crate::legend::style::SpacingStyle): the label
    /// starts 25 px from the left of `bounds`.
    /// [`render`](Self::render) uses the legend's `style.text.color` and
    /// `style.spacing`. Entry bounds computed for a narrower style are too
    /// narrow for this method.
    ///
    /// # Arguments
    /// * `entry` - The legend entry to render
    /// * `bounds` - The area to render the entry in
    /// * `target` - The display target to render to
    fn render_entry<D>(
        &self,
        entry: &<Self::Legend as Legend<C>>::Entry,
        bounds: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;
}

/// Trait for individual legend entries
pub trait LegendEntry<C: PixelColor> {
    /// Get the label text for this entry
    fn label(&self) -> &str;

    /// Set the label text for this entry
    fn set_label(&mut self, label: &str) -> ChartResult<()>;

    /// Get the entry type (determines the symbol)
    fn entry_type(&self) -> &crate::legend::types::LegendEntryType<C>;

    /// Set the entry type
    fn set_entry_type(&mut self, entry_type: crate::legend::types::LegendEntryType<C>);

    /// Check if this entry is visible
    fn is_visible(&self) -> bool;

    /// Set the visibility of this entry
    fn set_visible(&mut self, visible: bool);

    /// Calculate the required size for this entry
    fn calculate_size(&self, style: &crate::legend::style::LegendStyle<C>) -> Size;

    /// Render the symbol for this entry
    fn render_symbol<D>(
        &self,
        bounds: Rectangle,
        style: &crate::legend::style::SymbolStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;
}

/// Trait for legends that can automatically generate entries from chart data
pub trait AutoLegend<C: PixelColor>: Legend<C> {
    /// The type of data series this legend can generate entries for
    type DataSeries;

    /// Generate legend entries from data series
    fn generate_from_series(&mut self, series: &[Self::DataSeries]) -> ChartResult<()>;

    /// Generate a single entry from a data series
    fn generate_entry_from_series(
        &self,
        series: &Self::DataSeries,
        index: usize,
    ) -> ChartResult<Self::Entry>;

    /// Update existing entries to match current data series
    fn update_from_series(&mut self, series: &[Self::DataSeries]) -> ChartResult<()>;
}

/// Trait for legends that support interactive features
pub trait InteractiveLegend<C: PixelColor>: Legend<C> {
    /// Event type for legend interactions
    type Event;
    /// Response type for legend interactions
    type Response;

    /// Handle an interaction event
    ///
    /// # Arguments
    /// * `event` - The interaction event
    /// * `viewport` - The legend viewport
    fn handle_event(
        &mut self,
        event: Self::Event,
        viewport: Rectangle,
    ) -> ChartResult<Self::Response>;

    /// Check if a point is within a legend entry
    ///
    /// # Arguments
    /// * `point` - The point to check
    /// * `viewport` - The legend viewport
    fn hit_test(&self, point: Point, viewport: Rectangle) -> Option<usize>;

    /// Toggle the visibility of an entry
    fn toggle_entry(&mut self, index: usize) -> ChartResult<()>;

    /// Get the currently selected entry index
    fn selected_entry(&self) -> Option<usize>;

    /// Set the selected entry
    fn set_selected_entry(&mut self, index: Option<usize>);
}

/// Default legend renderer implementation
#[derive(Debug, Clone)]
pub struct DefaultLegendRenderer<C: PixelColor> {
    _phantom: core::marker::PhantomData<C>,
}

impl<C: PixelColor> DefaultLegendRenderer<C> {
    /// Create a new default legend renderer
    pub fn new() -> Self {
        Self {
            _phantom: core::marker::PhantomData,
        }
    }
}

impl<C: PixelColor> Default for DefaultLegendRenderer<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> LegendRenderer<C>
    for DefaultLegendRenderer<C>
{
    type Legend = crate::legend::DefaultLegend<C>;

    fn render<D>(
        &self,
        legend: &Self::Legend,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if legend.entries.is_empty() {
            return Ok(());
        }

        // Render background if configured
        if let Some(bg_color) = legend
            .style
            .background
            .color
            .filter(|_| crate::legend::rect_fits_i32(viewport))
        {
            use embedded_graphics::primitives::PrimitiveStyle;
            use embedded_graphics::primitives::Rectangle as EgRectangle;

            EgRectangle::new(viewport.top_left, viewport.size)
                .into_styled(PrimitiveStyle::with_fill(bg_color))
                .draw(target)
                .map_err(|_| crate::error::ChartError::RenderingError)?;
        }

        draw_border(&legend.style.background, viewport, target)?;

        // Render each visible entry
        let bounds_iter = layout_iter(
            legend.orientation,
            &legend.style,
            viewport,
            legend
                .entries
                .iter()
                .filter(|e| e.visible)
                .map(|e| e.label.chars().count()),
        );
        for (entry, bounds) in legend.entries.iter().filter(|e| e.visible).zip(bounds_iter) {
            draw_entry(
                entry,
                bounds,
                &legend.style.spacing,
                legend.style.text.color,
                target,
            )?;
        }

        Ok(())
    }

    fn calculate_layout(
        &self,
        legend: &Self::Legend,
        viewport: Rectangle,
    ) -> ChartResult<heapless::Vec<Rectangle, 8>> {
        let mut layouts = heapless::Vec::new();
        let label_lens = legend
            .entries
            .iter()
            .filter(|e| e.visible)
            .map(|e| e.label.chars().count());
        for bounds in layout_iter(legend.orientation, &legend.style, viewport, label_lens) {
            if layouts.push(bounds).is_err() {
                return Err(crate::error::ChartError::InvalidConfiguration);
            }
        }
        Ok(layouts)
    }

    fn render_entry<D>(
        &self,
        entry: &crate::legend::DefaultLegendEntry<C>,
        bounds: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let black = C::from(embedded_graphics::pixelcolor::Rgb565::BLACK);
        draw_entry(entry, bounds, &SpacingStyle::new(), black, target)
    }
}

/// Standard legend renderer implementation
#[derive(Debug, Clone)]
pub struct StandardLegendRenderer<C: PixelColor> {
    _phantom: core::marker::PhantomData<C>,
}

impl<C: PixelColor> StandardLegendRenderer<C> {
    /// Create a new standard legend renderer
    pub fn new() -> Self {
        Self {
            _phantom: core::marker::PhantomData,
        }
    }
}

impl<C: PixelColor> Default for StandardLegendRenderer<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> LegendRenderer<C>
    for StandardLegendRenderer<C>
{
    type Legend = crate::legend::types::StandardLegend<C>;

    fn render<D>(
        &self,
        legend: &Self::Legend,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if legend.entries().is_empty() {
            return Ok(());
        }

        // Render background if configured
        if let Some(bg_color) = legend
            .style()
            .background
            .color
            .filter(|_| crate::legend::rect_fits_i32(viewport))
        {
            use embedded_graphics::primitives::PrimitiveStyle;
            use embedded_graphics::primitives::Rectangle as EgRectangle;

            EgRectangle::new(viewport.top_left, viewport.size)
                .into_styled(PrimitiveStyle::with_fill(bg_color))
                .draw(target)
                .map_err(|_| crate::error::ChartError::RenderingError)?;
        }

        draw_border(&legend.style().background, viewport, target)?;

        // Render each visible entry
        let bounds_iter = layout_iter(
            legend.orientation(),
            legend.style(),
            viewport,
            legend
                .entries()
                .iter()
                .filter(|e| e.is_visible())
                .map(|e| e.label().chars().count()),
        );
        for (entry, bounds) in legend
            .entries()
            .iter()
            .filter(|e| e.is_visible())
            .zip(bounds_iter)
        {
            draw_entry(
                entry,
                bounds,
                &legend.style().spacing,
                legend.style().text.color,
                target,
            )?;
        }

        Ok(())
    }

    fn calculate_layout(
        &self,
        legend: &Self::Legend,
        viewport: Rectangle,
    ) -> ChartResult<heapless::Vec<Rectangle, 8>> {
        let mut layouts = heapless::Vec::new();
        let label_lens = legend
            .entries()
            .iter()
            .filter(|e| e.is_visible())
            .map(|e| e.label().chars().count());
        for bounds in layout_iter(legend.orientation(), legend.style(), viewport, label_lens) {
            if layouts.push(bounds).is_err() {
                return Err(crate::error::ChartError::InvalidConfiguration);
            }
        }
        Ok(layouts)
    }

    fn render_entry<D>(
        &self,
        entry: &crate::legend::types::StandardLegendEntry<C>,
        bounds: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let black = C::from(embedded_graphics::pixelcolor::Rgb565::BLACK);
        draw_entry(entry, bounds, &SpacingStyle::new(), black, target)
    }
}

/// Width of a glyph of `FONT_6X10`, the font the renderers draw labels in.
const FONT_CELL: u32 = 6;
/// Narrowest symbol area: the line symbol leaves 2 px free on both sides.
const MIN_SYMBOL_WIDTH: u32 = 4;
/// Label column of the default spacing. It is left of the 28 px that the layout
/// reserves, and stays there so that default legends look as before.
const DEFAULT_TEXT_OFFSET: u32 = 25;

/// Width of the area the symbol is drawn in.
fn symbol_area_width(spacing: &SpacingStyle) -> u32 {
    spacing.symbol_width.max(MIN_SYMBOL_WIDTH)
}

/// Room in front of the label: the symbol area and a gap of at least 1 px (a
/// circle filling an area of even width reaches 1 px beyond it).
pub(crate) fn label_room(spacing: &SpacingStyle) -> u32 {
    symbol_area_width(spacing).saturating_add(spacing.symbol_text_gap.max(1))
}

/// Distance from the left of an entry to its label.
fn text_offset(spacing: &SpacingStyle) -> u32 {
    let default = SpacingStyle::new();
    if spacing.symbol_width == default.symbol_width
        && spacing.symbol_text_gap == default.symbol_text_gap
    {
        DEFAULT_TEXT_OFFSET
    } else {
        label_room(spacing)
    }
}

/// Width of an entry whose label has `chars` characters. A `char_width` below
/// the font's glyph width counts as the glyph width.
pub(crate) fn entry_width(spacing: &SpacingStyle, char_width: u32, chars: usize) -> u32 {
    label_room(spacing).saturating_add((chars as u32).saturating_mul(char_width.max(FONT_CELL)))
}

/// Draws one entry: its symbol, then its label in `text_color`.
fn draw_entry<C, E, D>(
    entry: &E,
    bounds: Rectangle,
    spacing: &SpacingStyle,
    text_color: C,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>,
    E: LegendEntry<C>,
    D: DrawTarget<Color = C>,
{
    // Render symbol
    let symbol_width = symbol_area_width(spacing).min(crate::legend::MAX_SYMBOL_SIZE);
    let symbol_bounds = Rectangle::new(
        bounds.top_left,
        Size::new(bounds.size.width.min(symbol_width), bounds.size.height),
    );
    entry.render_symbol(
        symbol_bounds,
        &crate::legend::style::SymbolStyle::default(),
        target,
    )?;

    // Render text label
    let text_x = crate::legend::clamp_i32(bounds.top_left.x as i64 + text_offset(spacing) as i64);
    let text_y =
        crate::legend::clamp_i32(bounds.top_left.y as i64 + (bounds.size.height / 2) as i64);
    if !crate::legend::is_drawable_coord(Point::new(text_x, text_y)) {
        return Ok(());
    }

    // Use embedded-graphics text rendering
    use embedded_graphics::{
        mono_font::{ascii::FONT_6X10, MonoTextStyle},
        text::{Baseline, Text},
    };

    let text_style = MonoTextStyle::new(&FONT_6X10, text_color);

    Text::with_baseline(
        entry.label(),
        Point::new(text_x, text_y),
        text_style,
        Baseline::Middle,
    )
    .draw(target)
    .map_err(|_| crate::error::ChartError::RenderingError)?;

    Ok(())
}

/// Draws the background border inside `viewport` as filled rectangles.
///
/// Nothing is drawn without a border colour, with a zero width, or for a
/// viewport that does not fit `i32`. A border that would meet itself fills the
/// whole viewport.
fn draw_border<C, D>(
    background: &crate::legend::style::BackgroundStyle<C>,
    viewport: Rectangle,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let width = background.border_width;
    let Some(color) = background.border_color else {
        return Ok(());
    };
    if width == 0 || viewport.is_zero_sized() || !crate::legend::rect_fits_i32(viewport) {
        return Ok(());
    }

    let Size {
        width: w,
        height: h,
    } = viewport.size;
    let mut fill = |x: u32, y: u32, size: Size| {
        // `x < w` and `y < h`, and the viewport fits `i32`.
        let top_left = viewport.top_left + Point::new(x as i32, y as i32);
        target
            .fill_solid(&Rectangle::new(top_left, size), color)
            .map_err(|_| crate::error::ChartError::RenderingError)
    };

    let twice = width.saturating_mul(2);
    if twice >= w || twice >= h {
        return fill(0, 0, viewport.size);
    }
    fill(0, 0, Size::new(w, width))?;
    fill(0, h - width, Size::new(w, width))?;
    fill(0, width, Size::new(width, h - twice))?;
    fill(w - width, width, Size::new(width, h - twice))
}

/// Entry bounds computed on the fly (no fixed-capacity buffer), so a legend
/// of any length is laid out. `calculate_layout` collects them (up to 8).
///
/// Ends before the first entry that does not lie inside `viewport` in the
/// running direction, so `render` and `calculate_layout` use the same entries.
fn layout_iter<'a>(
    orientation: crate::legend::types::LegendOrientation,
    style: &'a crate::legend::style::LegendStyle<impl PixelColor + 'a>,
    viewport: Rectangle,
    label_lens: impl Iterator<Item = usize> + 'a,
) -> impl Iterator<Item = Rectangle> + 'a {
    use crate::legend::clamp_i32;
    let mut x_offset = 0u64;
    label_lens.enumerate().map_while(move |(i, len)| {
        let entry_height = style.text.line_height;
        match orientation {
            crate::legend::types::LegendOrientation::Vertical => {
                let step = entry_height as u64 + style.spacing.entry_spacing as u64;
                let y_offset = (i as u64).saturating_mul(step);
                let end = y_offset.saturating_add(entry_height as u64);
                (end <= viewport.size.height as u64).then(|| {
                    Rectangle::new(
                        Point::new(
                            viewport.top_left.x,
                            clamp_i32(
                                viewport.top_left.y as i64 + y_offset.min(i64::MAX as u64) as i64,
                            ),
                        ),
                        Size::new(viewport.size.width, entry_height),
                    )
                })
            }
            crate::legend::types::LegendOrientation::Horizontal => {
                let entry_width = entry_width(&style.spacing, style.text.char_width, len);
                if x_offset.saturating_add(entry_width as u64) > viewport.size.width as u64 {
                    return None;
                }
                let r = Rectangle::new(
                    Point::new(
                        clamp_i32(
                            viewport.top_left.x as i64 + x_offset.min(i64::MAX as u64) as i64,
                        ),
                        viewport.top_left.y,
                    ),
                    Size::new(entry_width, entry_height),
                );
                x_offset = x_offset
                    .saturating_add(entry_width as u64 + style.spacing.entry_spacing as u64);
                Some(r)
            }
        }
    })
}

#[cfg(test)]
mod entry_cap_tests {
    use super::*;
    use crate::legend::types::{LegendEntryType, StandardLegend, StandardLegendEntry};
    use crate::legend::{LegendOrientation, LegendPosition};
    use embedded_graphics::pixelcolor::Rgb565;

    const W: usize = 200;
    const H: usize = 320;

    struct Fb([u16; W * H]);

    impl OriginDimensions for Fb {
        fn size(&self) -> Size {
            Size::new(W as u32, H as u32)
        }
    }

    impl DrawTarget for Fb {
        type Color = Rgb565;
        type Error = core::convert::Infallible;
        fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
            &mut self,
            pixels: I,
        ) -> Result<(), Self::Error> {
            for Pixel(p, c) in pixels {
                if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                    self.0[p.y as usize * W + p.x as usize] = c.into_storage();
                }
            }
            Ok(())
        }
    }

    fn render(n: usize, orientation: LegendOrientation) -> (Fb, StandardLegend<Rgb565>) {
        let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::TopRight);
        legend.set_orientation(orientation);
        for i in 0..n {
            let mut label = heapless::String::<8>::new();
            let _ = core::fmt::Write::write_fmt(&mut label, format_args!("L{i}"));
            let e = StandardLegendEntry::new(
                &label,
                LegendEntryType::Bar {
                    color: Rgb565::new(31, (i as u8) * 3, 0),
                    border_color: None,
                    border_width: 0,
                },
            )
            .unwrap();
            legend.add_entry(e).unwrap();
        }
        let mut fb = Fb([0xFFFF; W * H]);
        StandardLegendRenderer::<Rgb565>::new()
            .render(
                &legend,
                Rectangle::new(Point::new(2, 2), Size::new(150, 300)),
                &mut fb,
            )
            .unwrap();
        (fb, legend)
    }

    fn fnv(fb: &Fb) -> u64 {
        fb.0.iter().fold(0xcbf29ce484222325u64, |h, &v| {
            (h ^ v as u64).wrapping_mul(0x100000001b3)
        })
    }

    /// The sixteenth entry would end at row 318, below the viewport's 302.
    #[test]
    fn sixteen_entries_fifteen_fit_vertical() {
        let (fb, legend) = render(16, LegendOrientation::Vertical);
        let h = legend.style().text.line_height as usize;
        let step = h + legend.style().spacing.entry_spacing as usize;
        for i in 0..15 {
            let y0 = 2 + i * step;
            let drawn = (y0..y0 + h).any(|y| (2..152).any(|x| fb.0[y * W + x] != 0xFFFF));
            assert!(drawn, "entry {i} has no pixels");
        }
        assert!(fb.0[302 * W..].iter().all(|&v| v == 0xFFFF));
    }

    #[test]
    fn eight_entry_pixels_unchanged() {
        let (fb, _) = render(8, LegendOrientation::Vertical);
        assert_eq!(fnv(&fb), PIN_V8, "vertical 8-entry hash {:#x}", fnv(&fb));
        let (fb, _) = render(8, LegendOrientation::Horizontal);
        assert_eq!(fnv(&fb), PIN_H8, "horizontal 8-entry hash {:#x}", fnv(&fb));
    }

    const PIN_V8: u64 = 0x3eb695af8a636044;
    /// Three of the eight entries fit the 150 px width.
    const PIN_H8: u64 = 0x32865816996ff642;
}
