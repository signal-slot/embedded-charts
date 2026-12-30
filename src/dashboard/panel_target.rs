//! Draw target for dashboard panels on displays without a frame buffer.

use crate::render::span_target::SpanTarget;
use embedded_graphics::{
    draw_target::DrawTarget, geometry::Dimensions, primitives::Rectangle, Pixel,
};

/// Draw target wrapper that writes the pixel runs of charts as solid fills.
///
/// On a display without a frame buffer, a simple driver sets up one address
/// window for each pixel it gets through `draw_iter`, but only one for a whole
/// `fill_solid` rectangle. `LineChart` draws its line and area fill as
/// embedded-graphics `Line`s, which arrive pixel by pixel. `PanelTarget`
/// collects consecutive pixels of one colour along a row (left to right) or a
/// column (top to bottom) and writes each run with one `fill_solid`, so
/// `draw_iter` of the display is never called. Steep and shallow sloped lines still take one
/// fill for each of their short runs.
///
/// The wrapper keeps the coordinates and the bounding box of the display: it
/// does not translate, and it does not clip to a panel. The image is the same
/// as when drawing to the display directly, so pass the panel's viewport to the
/// chart as usual. `fill_solid`, `fill_contiguous` and `clear` are forwarded
/// after the pending run, which keeps the drawing order. No heap is used.
///
/// The last run is written by [`finish`](Self::finish). Dropping the wrapper
/// writes it too, but discards the display's error, so call `finish`.
///
/// The wrapper costs CPU time, because it looks at each pixel that arrives
/// through `draw_iter`. It saves display transactions only, so whether that
/// pays depends on the driver:
///
/// - A driver that opens a window for every `draw_iter` pixel can gain a lot.
/// - A driver that joins the pixels of one `draw_iter` call itself, as
///   `mipidsi` 0.10 does by default, gains little or nothing. Wide sloped lines
///   and curves may gain a little: measure your chart.
/// - A display backed by a frame buffer in RAM gains nothing.
///
/// Even with a window per pixel, it does not pay for charts that already send
/// solid fills (gauge, scatter circles, bars, heatmap), or for lines of width 1
/// near 45 degrees, which have hardly any runs to join. Draw those to the
/// display directly. See
/// [Drawing cost on a display bus](https://github.com/signal-slot/embedded-charts/blob/main/docs/DISPLAYS.md#drawing-cost-on-a-display-bus)
/// for figures.
///
/// ```rust
/// # fn main() -> Result<(), embedded_charts::error::ChartError> {
/// # #[cfg(feature = "line")]
/// # {
/// use embedded_charts::dashboard::{GridPosition, PanelTarget, SimpleDashboard};
/// use embedded_charts::data_points;
/// use embedded_charts::prelude::*;
/// use embedded_graphics::{mock_display::MockDisplay, primitives::Rectangle};
///
/// let mut display = MockDisplay::<Rgb565>::new();
/// # display.set_allow_overdraw(true);
/// # display.set_allow_out_of_bounds_drawing(true);
/// let dashboard = SimpleDashboard::new(2, 2, 4);
/// let screen = Rectangle::new(Point::zero(), Size::new(64, 64));
/// let panel = dashboard.get_viewport(GridPosition::new(0, 0), screen);
///
/// let chart = LineChart::new();
/// let data = data_points![(0.0, 1.0), (1.0, 3.0), (2.0, 2.0)];
/// let mut target = PanelTarget::new(&mut display);
/// chart.draw(&data, chart.config(), panel, &mut target)?;
/// target.finish().unwrap();
/// # }
/// # Ok(())
/// # }
/// ```
pub struct PanelTarget<'a, D>
where
    D: DrawTarget,
{
    spans: SpanTarget<'a, D>,
}

impl<'a, D> PanelTarget<'a, D>
where
    D: DrawTarget,
{
    /// Wrap `display`.
    pub fn new(display: &'a mut D) -> Self {
        Self {
            spans: SpanTarget::new(display),
        }
    }

    /// Write the last pending run and release the display.
    ///
    /// # Errors
    ///
    /// Returns the display's error from writing that run.
    pub fn finish(self) -> Result<(), D::Error> {
        self.spans.finish()
    }
}

impl<D> Dimensions for PanelTarget<'_, D>
where
    D: DrawTarget,
{
    fn bounding_box(&self) -> Rectangle {
        self.spans.bounding_box()
    }
}

impl<D> DrawTarget for PanelTarget<'_, D>
where
    D: DrawTarget,
{
    type Color = D::Color;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.spans.draw_iter(pixels)
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        self.spans.fill_contiguous(area, colors)
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        self.spans.fill_solid(area, color)
    }

    fn clear(&mut self, color: Self::Color) -> Result<(), Self::Error> {
        self.spans.clear(color)
    }
}
