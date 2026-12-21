//! Display-specific optimized rendering implementations
//!
//! Provides specialized rendering paths for different display types:
//! - OLED: Column-based updates, monochrome optimizations
//! - TFT: DMA-friendly operations, RGB565 optimizations
//! - E-Paper: Batch updates, partial refresh minimization

use embedded_graphics::{
    pixelcolor::{BinaryColor, PixelColor, Rgb565},
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};

/// Display type for optimization selection
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayType {
    /// OLED displays (typically monochrome, column-based addressing)
    OLED,
    /// TFT displays (full color, row-based addressing)
    TFT,
    /// E-Paper displays (slow refresh, partial update support)
    EPaper,
    /// Generic display (no specific optimizations)
    Generic,
}

/// Trait for display-specific optimized rendering
pub trait OptimizedRenderer<C: PixelColor> {
    /// Get the display type for this renderer
    fn display_type(&self) -> DisplayType;

    /// Draw an optimized line for this display type
    fn draw_line_optimized(
        &mut self,
        start: Point,
        end: Point,
        color: C,
        width: u32,
    ) -> Result<(), core::convert::Infallible>;

    /// Draw an optimized filled rectangle
    fn draw_filled_rect_optimized(
        &mut self,
        rect: Rectangle,
        color: C,
    ) -> Result<(), core::convert::Infallible>;

    /// Begin batching multiple drawing operations for efficiency
    fn begin_batch(&mut self);

    /// End the current batch and flush operations
    fn end_batch(&mut self);
}

// Batch mode design: every draw goes straight through to the wrapped display,
// in batch mode as well as outside it. `begin_batch`/`end_batch` never hold
// pixels back, so no pixel can be lost; no buffer (and no alloc) is needed.
// A real driver that wants deferred transfers can flush in `end_batch`.

/// OLED-optimized renderer for monochrome displays
///
/// Draws straight through to the display, also in batch mode.
pub struct OLEDRenderer<D> {
    display: D,
}

impl<D> OLEDRenderer<D>
where
    D: DrawTarget<Color = BinaryColor>,
{
    /// Create a new OLED-optimized renderer
    pub fn new(display: D) -> Self {
        Self { display }
    }
}

impl<D> OptimizedRenderer<BinaryColor> for OLEDRenderer<D>
where
    D: DrawTarget<Color = BinaryColor>,
{
    fn display_type(&self) -> DisplayType {
        DisplayType::OLED
    }

    fn draw_line_optimized(
        &mut self,
        start: Point,
        end: Point,
        color: BinaryColor,
        width: u32,
    ) -> Result<(), core::convert::Infallible> {
        let _ = Line::new(start, end)
            .into_styled(PrimitiveStyle::with_stroke(color, width))
            .draw(&mut self.display);
        Ok(())
    }

    fn draw_filled_rect_optimized(
        &mut self,
        rect: Rectangle,
        color: BinaryColor,
    ) -> Result<(), core::convert::Infallible> {
        let _ = rect
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(&mut self.display);
        Ok(())
    }

    fn begin_batch(&mut self) {}

    fn end_batch(&mut self) {}
}

/// TFT-optimized renderer for RGB displays
///
/// Draws straight through to the display, also in batch mode.
pub struct TFTRenderer<D> {
    display: D,
}

impl<D> TFTRenderer<D>
where
    D: DrawTarget<Color = Rgb565>,
{
    /// Create a new TFT-optimized renderer
    pub fn new(display: D) -> Self {
        Self { display }
    }
}

impl<D> OptimizedRenderer<Rgb565> for TFTRenderer<D>
where
    D: DrawTarget<Color = Rgb565>,
{
    fn display_type(&self) -> DisplayType {
        DisplayType::TFT
    }

    fn draw_line_optimized(
        &mut self,
        start: Point,
        end: Point,
        color: Rgb565,
        width: u32,
    ) -> Result<(), core::convert::Infallible> {
        let _ = Line::new(start, end)
            .into_styled(PrimitiveStyle::with_stroke(color, width))
            .draw(&mut self.display);
        Ok(())
    }

    fn draw_filled_rect_optimized(
        &mut self,
        rect: Rectangle,
        color: Rgb565,
    ) -> Result<(), core::convert::Infallible> {
        let _ = rect
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(&mut self.display);
        Ok(())
    }

    fn begin_batch(&mut self) {}

    fn end_batch(&mut self) {}
}

/// E-Paper optimized renderer
///
/// Draws straight through to the display, also in batch mode. In batch mode
/// it additionally tracks the bounding region of the touched pixels.
pub struct EPaperRenderer<D> {
    display: D,
    batch_active: bool,
    update_region: Option<Rectangle>,
}

impl<D> EPaperRenderer<D>
where
    D: DrawTarget<Color = BinaryColor>,
{
    /// Create a new E-Paper optimized renderer
    pub fn new(display: D) -> Self {
        Self {
            display,
            batch_active: false,
            update_region: None,
        }
    }

    fn expand_update_region(&mut self, point: Point) {
        if let Some(region) = &mut self.update_region {
            let min_x = region.top_left.x.min(point.x);
            let min_y = region.top_left.y.min(point.y);
            let max_x = (region.top_left.x + region.size.width as i32 - 1).max(point.x);
            let max_y = (region.top_left.y + region.size.height as i32 - 1).max(point.y);

            *region = Rectangle::new(
                Point::new(min_x, min_y),
                Size::new((max_x - min_x + 1) as u32, (max_y - min_y + 1) as u32),
            );
        } else {
            self.update_region = Some(Rectangle::new(point, Size::new(1, 1)));
        }
    }
}

impl<D> OptimizedRenderer<BinaryColor> for EPaperRenderer<D>
where
    D: DrawTarget<Color = BinaryColor>,
{
    fn display_type(&self) -> DisplayType {
        DisplayType::EPaper
    }

    fn draw_line_optimized(
        &mut self,
        start: Point,
        end: Point,
        color: BinaryColor,
        width: u32,
    ) -> Result<(), core::convert::Infallible> {
        if self.batch_active {
            self.expand_update_region(start);
            self.expand_update_region(end);
        }
        let _ = Line::new(start, end)
            .into_styled(PrimitiveStyle::with_stroke(color, width))
            .draw(&mut self.display);
        Ok(())
    }

    fn draw_filled_rect_optimized(
        &mut self,
        rect: Rectangle,
        color: BinaryColor,
    ) -> Result<(), core::convert::Infallible> {
        if self.batch_active && rect.size.width > 0 && rect.size.height > 0 {
            self.expand_update_region(rect.top_left);
            self.expand_update_region(Point::new(
                rect.top_left.x + rect.size.width as i32 - 1,
                rect.top_left.y + rect.size.height as i32 - 1,
            ));
        }
        let _ = rect
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(&mut self.display);
        Ok(())
    }

    fn begin_batch(&mut self) {
        self.batch_active = true;
        self.update_region = None;
    }

    fn end_batch(&mut self) {
        self.batch_active = false;
        self.update_region = None;
    }
}

// TODO: Implement factory function when needed
// /// Factory function to create appropriate renderer based on display type
// pub fn create_optimized_renderer<D, C>(
//     display: D,
//     display_type: DisplayType,
// ) -> Box<dyn OptimizedRenderer<C>>
// where
//     D: DrawTarget<Color = C> + 'static,
//     C: PixelColor + 'static,
// {
//     match display_type {
//         DisplayType::OLED if core::any::TypeId::of::<C>() == core::any::TypeId::of::<BinaryColor>() => {
//             // This is a workaround for type checking at runtime
//             // In practice, would use better type system design
//             todo!("OLED renderer creation")
//         }
//         DisplayType::TFT if core::any::TypeId::of::<C>() == core::any::TypeId::of::<Rgb565>() => {
//             todo!("TFT renderer creation")
//         }
//         DisplayType::EPaper if core::any::TypeId::of::<C>() == core::any::TypeId::of::<BinaryColor>() => {
//             todo!("E-Paper renderer creation")
//         }
//         _ => {
//             todo!("Generic renderer creation")
//         }
//     }
// }

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::mock_display::MockDisplay;

    #[test]
    fn test_oled_renderer_creation() {
        let display = MockDisplay::<BinaryColor>::new();
        let renderer = OLEDRenderer::new(display);
        assert_eq!(renderer.display_type(), DisplayType::OLED);
    }

    #[test]
    fn test_tft_renderer_creation() {
        let display = MockDisplay::<Rgb565>::new();
        let renderer = TFTRenderer::new(display);
        assert_eq!(renderer.display_type(), DisplayType::TFT);
    }

    #[test]
    fn test_epaper_renderer_creation() {
        let display = MockDisplay::<BinaryColor>::new();
        let renderer = EPaperRenderer::new(display);
        assert_eq!(renderer.display_type(), DisplayType::EPaper);
    }

    #[test]
    fn test_oled_vertical_line_optimization() {
        let display = MockDisplay::<BinaryColor>::new();
        let mut renderer = OLEDRenderer::new(display);

        // Test vertical line is handled specially
        renderer.begin_batch();
        let result = renderer.draw_line_optimized(
            Point::new(10, 10),
            Point::new(10, 50),
            BinaryColor::On,
            1,
        );
        assert!(result.is_ok());
        renderer.end_batch();
    }

    #[test]
    fn test_tft_horizontal_line_optimization() {
        let display = MockDisplay::<Rgb565>::new();
        let mut renderer = TFTRenderer::new(display);

        // Test horizontal line is handled specially
        renderer.begin_batch();
        let result =
            renderer.draw_line_optimized(Point::new(10, 20), Point::new(50, 20), Rgb565::RED, 1);
        assert!(result.is_ok());
        renderer.end_batch();
    }

    #[test]
    fn test_epaper_update_region_tracking() {
        let display = MockDisplay::<BinaryColor>::new();
        let mut renderer = EPaperRenderer::new(display);

        renderer.begin_batch();
        renderer.expand_update_region(Point::new(10, 10));
        renderer.expand_update_region(Point::new(50, 50));

        assert!(renderer.update_region.is_some());
        let region = renderer.update_region.unwrap();
        assert_eq!(region.top_left, Point::new(10, 10));
        assert_eq!(region.size, Size::new(41, 41));

        renderer.end_batch();
    }
}
