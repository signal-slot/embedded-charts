//! Settings for small displays that show two colors.

use crate::axes::{AxisOrientation, AxisPosition, AxisStyle, LabelStyle, TickStyle};
use crate::axes::{AxisValue, LinearAxisBuilder};
use crate::chart::{ChartConfig, Margins};
use crate::legend::LegendStyle;
use crate::style::LineStyle;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

/// Chart settings for a small display that shows two colors, such as a 128x64
/// OLED.
///
/// The default colors of the charts are meant for color displays. Converted to
/// `BinaryColor`, the default blue, red and black are all `Off`, so a chart with
/// default settings can be blank on a dark display. The preset gives builders
/// and styles that use `ink` on `paper` with small margins. What a builder has
/// set can be changed as usual before `build`.
///
/// Pass [`config`](Self::config) to `draw`, or
/// [`config_with_axes`](Self::config_with_axes) for a chart with axes. Both fill
/// the viewport with `paper` first.
///
/// # Axis labels on a dark display
///
/// [`LinearAxis`](crate::axes::LinearAxis) currently draws its labels in black,
/// whatever its label style says. With a `paper` that shows as black, the axis
/// lines and ticks can be seen but the labels cannot. With a light `paper` the
/// labels can be seen.
///
/// ```rust
/// # #[cfg(feature = "line")]
/// # fn main() -> Result<(), embedded_charts::error::ChartError> {
/// use embedded_charts::{prelude::*, style::TwoColorPreset};
/// use embedded_graphics::{mock_display::MockDisplay, pixelcolor::BinaryColor, prelude::*};
/// # let mut display = MockDisplay::<BinaryColor>::new();
/// # display.set_allow_overdraw(true);
/// # let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
/// # for (x, y) in [(0.0, 18.0), (1.0, 27.0), (2.0, 21.0)] {
/// #     data.push(Point2D::new(x, y))?;
/// # }
///
/// let preset = TwoColorPreset::new(BinaryColor::On, BinaryColor::Off);
/// let chart = preset
///     .line_chart()
///     .with_x_axis(preset.x_axis(0.0, 2.0).build()?)
///     .with_y_axis(preset.y_axis(15.0, 30.0).build()?)
///     .build()?;
/// let area = display.bounding_box();
/// chart.draw(&data, &preset.config_with_axes(), area, &mut display)?;
/// # let lit = area.points().filter(|p| display.get_pixel(*p) == Some(BinaryColor::On));
/// # assert!(lit.count() > 100);
/// # Ok(())
/// # }
/// # #[cfg(not(feature = "line"))]
/// # fn main() {}
/// ```
///
/// The colors can be of any type that the charts accept. The stacked charts take
/// their colors from the data: give the layers `Rgb565::WHITE` and
/// `Rgb565::BLACK` in turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwoColorPreset<C: PixelColor> {
    ink: C,
    paper: C,
}

impl<C: PixelColor> TwoColorPreset<C> {
    /// Create a preset that draws in `ink` on a background of `paper`.
    pub const fn new(ink: C, paper: C) -> Self {
        Self { ink, paper }
    }

    /// The color that data and axis lines are drawn in.
    pub const fn ink(&self) -> C {
        self.ink
    }

    /// The background color.
    pub const fn paper(&self) -> C {
        self.paper
    }

    fn config_with(&self, margins: Margins) -> ChartConfig<C> {
        ChartConfig {
            title: None,
            background_color: Some(self.paper),
            margins,
            show_grid: false,
            grid_color: None,
        }
    }

    /// Configuration of a chart without axes: `paper` as the background and
    /// margins of one pixel.
    ///
    /// A curve chart without axes or grid keeps margins of 10 pixels.
    pub fn config(&self) -> ChartConfig<C> {
        self.config_with(Margins::all(1))
    }

    /// Configuration of a chart with [`x_axis`](Self::x_axis) and
    /// [`y_axis`](Self::y_axis): `paper` as the background and margins that
    /// hold the axes with labels of up to two characters.
    ///
    /// On a display lower than about 48 rows, hide the labels of the x axis
    /// with `show_labels(false)` and set `margins.bottom` to 3.
    pub fn config_with_axes(&self) -> ChartConfig<C> {
        self.config_with(Margins::new(8, 4, 12, 17))
    }
}

impl<C: PixelColor + From<Rgb565>> TwoColorPreset<C> {
    /// Axis style with thin lines, short ticks and `ink` as the label color.
    ///
    /// The axis does not use the label color yet: see
    /// [Axis labels on a dark display](Self#axis-labels-on-a-dark-display).
    pub fn axis_style(&self) -> AxisStyle<C> {
        AxisStyle {
            axis_line: LineStyle::solid(self.ink),
            major_ticks: TickStyle::new(self.ink, 2),
            minor_ticks: TickStyle::new(self.ink, 1).hidden(),
            grid_lines: None,
            labels: LabelStyle::new(self.ink),
            label_offset: 10,
        }
    }

    /// Builder of an x axis at the bottom from `min` to `max`, in
    /// [`axis_style`](Self::axis_style) and with about three labels.
    pub fn x_axis<T: AxisValue>(&self, min: T, max: T) -> LinearAxisBuilder<T, C> {
        self.axis(AxisOrientation::Horizontal, AxisPosition::Bottom, min, max)
    }

    /// Builder of a y axis on the left from `min` to `max`, in
    /// [`axis_style`](Self::axis_style) and with about three labels.
    pub fn y_axis<T: AxisValue>(&self, min: T, max: T) -> LinearAxisBuilder<T, C> {
        self.axis(AxisOrientation::Vertical, AxisPosition::Left, min, max)
    }

    fn axis<T: AxisValue>(
        &self,
        orientation: AxisOrientation,
        position: AxisPosition,
        min: T,
        max: T,
    ) -> LinearAxisBuilder<T, C> {
        LinearAxisBuilder::new(orientation, position)
            .range(min, max)
            .tick_count(3)
            .style(self.axis_style())
    }

    /// Legend style with text in `ink` on `paper`. Give the entries the color
    /// `ink` too.
    pub fn legend_style(&self) -> LegendStyle<C> {
        let mut style = LegendStyle::new();
        style.text.color = self.ink;
        style.symbol.default_color = self.ink;
        style.background.color = Some(self.paper);
        style
    }

    /// Line chart builder with a line in `ink`.
    #[cfg(feature = "line")]
    pub fn line_chart(&self) -> crate::chart::LineChartBuilder<C> {
        crate::chart::LineChartBuilder::new().line_color(self.ink)
    }

    /// Curve chart builder with a curve in `ink`.
    #[cfg(feature = "line")]
    pub fn curve_chart(&self) -> crate::chart::CurveChartBuilder<C>
    where
        C: 'static,
    {
        crate::chart::CurveChartBuilder::new().line_color(self.ink)
    }

    /// Scatter chart builder with points of 4 pixels in `ink`.
    #[cfg(feature = "scatter")]
    pub fn scatter_chart(&self) -> crate::chart::ScatterChartBuilder<C> {
        crate::chart::ScatterChartBuilder::new()
            .point_color(self.ink)
            .point_size(4)
    }

    /// Bar chart builder with bars in `ink`, one pixel apart, that share the
    /// whole width.
    #[cfg(feature = "bar")]
    pub fn bar_chart(&self) -> crate::chart::BarChartBuilder<C> {
        crate::chart::BarChartBuilder::new()
            .colors(&[self.ink])
            .bar_width(crate::chart::BarWidth::Percentage(1.0))
            .spacing(1)
    }

    /// Pie chart builder with slices in `ink` and `paper` in turn.
    ///
    /// Use an even number of slices: with an odd number, the first and the last
    /// one run into each other. A slice in `paper` has no outline.
    #[cfg(feature = "pie")]
    pub fn pie_chart(&self) -> crate::chart::PieChartBuilder<C> {
        crate::chart::PieChartBuilder::new().colors(&[self.ink, self.paper])
    }

    /// Gauge chart builder with an arc and a needle in `ink` that fit a
    /// viewport of `size`.
    ///
    /// The arc is one zone from 0 to 100, the default value range. For another
    /// range, call `value_range`, `clear_threshold_zones` and
    /// `add_threshold_zone`. The hub stays black.
    #[cfg(feature = "gauge")]
    pub fn gauge_chart(&self, size: Size) -> crate::chart::GaugeChartBuilder<C> {
        // The arc is 8 pixels wide and centred on the radius.
        let radius = (size.width.min(size.height) / 2).saturating_sub(5);
        crate::chart::GaugeChartBuilder::new()
            .radius(radius)
            .needle_style(crate::chart::NeedleShape::Line, self.ink, 0.75, 1)
            .clear_threshold_zones()
            .add_threshold_zone(0.0, 100.0, self.ink)
    }

    /// Heatmap builder that draws the upper half of the value range in `ink`
    /// and the lower half in `paper`, with a gap of one pixel between cells.
    #[cfg(feature = "heatmap")]
    pub fn heatmap_chart(&self) -> crate::chart::HeatmapChartBuilder<C, 2> {
        let mut ramp = crate::chart::ColorRamp::new();
        // Two stops fit a ramp of two.
        let _ = ramp.add_stop(0.0, self.paper);
        let _ = ramp.add_stop(0.5, self.ink);
        crate::chart::HeatmapChartBuilder::new()
            .ramp(ramp)
            .cell_gap(1)
            .background(self.paper)
    }

    /// Box plot builder with boxes and whiskers in `ink` and medians in
    /// `paper`. Its `draw` takes no configuration: margins and background are
    /// set here.
    #[cfg(feature = "box-plot")]
    pub fn box_plot_chart(&self) -> crate::chart::BoxPlotChartBuilder<C> {
        crate::chart::BoxPlotChartBuilder::new()
            .box_color(self.ink)
            .whisker_color(self.ink)
            .median_color(self.paper)
            .margins(Margins::all(1))
            .background_color(self.paper)
    }

    /// Error bar builder with whiskers in `ink`. Its `draw` takes no
    /// configuration: margins are set here, and it draws no background.
    #[cfg(feature = "error-bars")]
    pub fn error_bars(&self) -> crate::chart::ErrorBarRendererBuilder<C> {
        crate::chart::ErrorBarRendererBuilder::new()
            .color(self.ink)
            .margins(Margins::all(1))
    }
}
