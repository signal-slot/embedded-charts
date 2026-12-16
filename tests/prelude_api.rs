//! Pins the contents of `embedded_charts::prelude`.
//!
//! Every name the prelude keeps is imported explicitly below, gated on the
//! same feature cfg as its re-export, so removing one fails the build. Names
//! moved out of the prelude are pinned by the `compile_fail` doctests in
//! `src/prelude.rs`.

#![allow(unused_imports)]

use embedded_charts::prelude::*;

/// Explicit imports: each name must exist in the prelude, whatever its kind
/// (type, trait, function, module or macro).
mod kept {
    #[cfg(feature = "bar")]
    pub use embedded_charts::prelude::BarWidth;
    pub use embedded_charts::prelude::Theme;
    #[cfg(feature = "interaction")]
    pub use embedded_charts::prelude::{
        draw_highlight, find_nearest_point, DataViewport, HighlightStyle, HitResult,
    };
    #[cfg(feature = "stacked-charts")]
    pub use embedded_charts::prelude::{
        AnimatedStackedBarChart, AnimatedStackedBarChartBuilder, AnimatedStackedLineChart,
        AnimatedStackedLineChartBuilder, StackedBarWidth, StackedData,
    };
    #[cfg(feature = "gauge")]
    pub use embedded_charts::prelude::{
        ArcStyle, CenterStyle, GaugeChart, GaugeChartBuilder, GaugeChartStyle, GaugeTickStyle,
        GaugeType, NeedleShape, NeedleStyle, ThresholdZone, ValueDisplayStyle, ValueRange,
    };
    #[cfg(feature = "bar")]
    pub use embedded_charts::prelude::{BarChart, BarChartBuilder, BarChartStyle, BarOrientation};
    pub use embedded_charts::prelude::{
        BorderStyle, ColorPalette, FillStyle, LinePattern, LineStyle, StrokeStyle,
    };
    #[cfg(feature = "box-plot")]
    pub use embedded_charts::prelude::{
        BoxPlotChart, BoxPlotChartBuilder, BoxPlotData, BoxPlotStats, BoxPlotStyle, BoxWidth,
    };
    pub use embedded_charts::prelude::{Chart, ChartBuilder, ChartConfig, Margins};
    pub use embedded_charts::prelude::{ChartError, ChartResult};
    #[cfg(feature = "scatter")]
    pub use embedded_charts::prelude::{
        CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy, PointShape,
        PointStyle, ScatterChart, ScatterChartBuilder, ScatterChartStyle, SizeMapping, SizeScaling,
    };
    #[cfg(feature = "heatmap")]
    pub use embedded_charts::prelude::{
        ColorRamp, HeatmapChart, HeatmapChartBuilder, HeatmapData, HeatmapStyle,
    };
    #[cfg(feature = "line")]
    pub use embedded_charts::prelude::{CurveChart, CurveChartBuilder};
    pub use embedded_charts::prelude::{
        DataBounds, DataPoint, DataSeries, MultiSeries, Point2D, StaticDataSeries,
    };
    #[cfg(feature = "error-bars")]
    pub use embedded_charts::prelude::{
        ErrorBarData, ErrorBarRenderer, ErrorBarRendererBuilder, ErrorBarStyle, ErrorPoint,
        ErrorValue,
    };
    // Deferred (docs/API_REVIEW.md section 11, D1).
    pub use embedded_charts::prelude::{GridOrientation, GridSpacing, LinearGrid};
    #[cfg(feature = "line")]
    pub use embedded_charts::prelude::{InterpolationConfig, InterpolationType};
    #[cfg(feature = "line")]
    pub use embedded_charts::prelude::{
        LineChart, LineChartBuilder, LineChartStyle, MarkerShape, MarkerStyle,
    };
    #[cfg(feature = "pie")]
    pub use embedded_charts::prelude::{PieChart, PieChartBuilder, PieChartStyle};
    // embedded-graphics re-exports
    pub use embedded_charts::prelude::{
        BinaryColor, Circle, DrawTarget, Drawable, Line, PixelColor, Point, Rectangle, Rgb565,
        RgbColor, Size, WebColors,
    };
    // macros
    pub use embedded_charts::prelude::data_points;
}

#[test]
fn prelude_names_resolve_through_the_glob() {
    // Types and values through the glob import itself.
    let _: Option<Point2D> = None;
    let _: Option<ChartError> = None;
    let _: ChartResult<()> = Ok(());
    let _: Option<Margins> = None;
    let _: Option<ChartConfig<Rgb565>> = None;
    let _: Option<Rgb565> = None;
    let _: Option<BinaryColor> = None;
    let _: Option<Size> = None;
    let _: Option<Point> = None;
    let _: Option<Circle> = None;
    let _: Option<Line> = None;
    let _: Option<Rectangle> = None;
    let _: Option<Theme<Rgb565>> = None;
    let _: Option<LinearGrid<Rgb565>> = None;
    let _ = core::mem::size_of::<StaticDataSeries<Point2D, 4>>();
    let _ = core::mem::size_of::<MultiSeries<Point2D, 2, 4>>();
    // `RgbColor` and `WebColors` are in scope for the colour constants.
    let _ = Rgb565::RED;
    let _ = Rgb565::CSS_STEEL_BLUE;
    let series = data_points![(0.0, 1.0), (1.0, 2.0)];
    assert_eq!(series.len(), 2);
    // `chart_config!` lives at the crate root.
    let _: ChartConfig<Rgb565> = embedded_charts::chart_config! { grid: true, };
    #[cfg(feature = "line")]
    {
        let _ = core::mem::size_of::<LineChart<Rgb565>>();
        let _ = LineChart::<Rgb565>::builder();
    }
}

/// The prelude must not shadow `std`'s `String` and `Vec`.
#[test]
fn prelude_leaves_std_collections_alone() {
    let v: Vec<u8> = Vec::new();
    let s: String = String::new();
    assert!(v.is_empty() && s.is_empty());
}
