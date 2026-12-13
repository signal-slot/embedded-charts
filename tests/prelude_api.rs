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
    #[cfg(feature = "color-support")]
    pub use embedded_charts::prelude::rgb565_palettes;
    pub use embedded_charts::prelude::Axis;
    #[cfg(feature = "bar")]
    pub use embedded_charts::prelude::BarWidth;
    pub use embedded_charts::prelude::LegendPos;
    #[cfg(feature = "animations")]
    pub use embedded_charts::prelude::SlidingWindowSeries;
    #[cfg(feature = "std")]
    pub use embedded_charts::prelude::StdTimeProvider;
    pub use embedded_charts::prelude::Theme;
    pub use embedded_charts::prelude::{
        calculate_bounds, calculate_multi_series_bounds, DataBounds, DataPoint, DataSeries,
        FloatBounds, IntBounds, IntPoint, MultiSeries, Point2D, StaticDataSeries, TimestampedPoint,
    };
    #[cfg(feature = "interaction")]
    pub use embedded_charts::prelude::{
        draw_highlight, find_nearest_point, DataViewport, HighlightStyle, HitResult,
    };
    #[cfg(all(feature = "bar", feature = "animations"))]
    pub use embedded_charts::prelude::{AnimatedBarChart, AnimatedBarChartBuilder};
    #[cfg(feature = "animations")]
    pub use embedded_charts::prelude::{AnimatedChart, StreamingChart};
    #[cfg(all(feature = "line", feature = "animations"))]
    pub use embedded_charts::prelude::{AnimatedLineChart, AnimatedLineChartBuilder};
    #[cfg(feature = "stacked-charts")]
    pub use embedded_charts::prelude::{
        AnimatedStackedBarChart, AnimatedStackedBarChartBuilder, AnimatedStackedLineChart,
        AnimatedStackedLineChartBuilder, StackedBarWidth, StackedData,
    };
    #[cfg(feature = "animations")]
    pub use embedded_charts::prelude::{AnimationError, AnimationResult};
    #[cfg(feature = "gauge")]
    pub use embedded_charts::prelude::{
        ArcStyle, CenterStyle, GaugeChart, GaugeChartBuilder, GaugeChartStyle, GaugeTickStyle,
        GaugeType, NeedleShape, NeedleStyle, ThresholdZone, ValueDisplayStyle, ValueRange,
    };
    pub use embedded_charts::prelude::{AxisChart, LegendChart};
    pub use embedded_charts::prelude::{
        AxisOrientation, AxisPosition, LinearAxis, LinearAxisBuilder,
    };
    #[cfg(feature = "bar")]
    pub use embedded_charts::prelude::{BarChart, BarChartBuilder, BarChartStyle, BarOrientation};
    pub use embedded_charts::prelude::{
        BorderStyle, ColorInterpolation, ColorPalette, ColorUtils, FillPattern, FillStyle, LineCap,
        LineJoin, LinePattern, LineStyle, StrokeStyle,
    };
    #[cfg(feature = "box-plot")]
    pub use embedded_charts::prelude::{
        BoxPlotChart, BoxPlotChartBuilder, BoxPlotData, BoxPlotStats, BoxPlotStyle, BoxWidth,
    };
    pub use embedded_charts::prelude::{
        Chart, ChartBuilder, ChartConfig, IncrementalChart, Margins, StylableChart,
    };
    #[cfg(feature = "animations")]
    pub use embedded_charts::prelude::{
        ChartAnimator, EasingFunction, Interpolatable, MultiStateAnimator, Progress,
        StreamingAnimator, TimeBasedProgress,
    };
    pub use embedded_charts::prelude::{
        ChartError, ChartResult, DataError, DataResult, LayoutError, LayoutResult, RenderError,
        RenderResult,
    };
    pub use embedded_charts::prelude::{ChartLayout, ComponentPositioning, Viewport};
    pub use embedded_charts::prelude::{ChartPreset, FluentChart};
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
    #[cfg(feature = "error-bars")]
    pub use embedded_charts::prelude::{
        ErrorBarData, ErrorBarRenderer, ErrorBarRendererBuilder, ErrorBarStyle, ErrorPoint,
        ErrorValue,
    };
    pub use embedded_charts::prelude::{Grid, GridOrientation};
    pub use embedded_charts::prelude::{GridSpacing, GridStyle, GridSystem, LinearGrid};
    #[cfg(feature = "line")]
    pub use embedded_charts::prelude::{InterpolationConfig, InterpolationType};
    pub use embedded_charts::prelude::{
        Legend, LegendAlignment, LegendBuilder, LegendEntry, LegendEntryType, LegendOrientation,
        LegendRenderer, LegendStyle, PositionCalculator, StandardLegend, StandardLegendBuilder,
        StandardLegendRenderer,
    };
    #[cfg(feature = "line")]
    pub use embedded_charts::prelude::{
        LineChart, LineChartBuilder, LineChartStyle, MarkerShape, MarkerStyle,
    };
    pub use embedded_charts::prelude::{
        ManualTimeProvider, Microseconds, Milliseconds, MonotonicTimeProvider, TimeProvider,
    };
    #[cfg(feature = "pie")]
    pub use embedded_charts::prelude::{PieChart, PieChartBuilder, PieChartStyle};
    // embedded-graphics re-exports
    pub use embedded_charts::prelude::{BinaryColor, Circle, Line, Point, Rectangle, Rgb565, Size};
    // modules and macros
    pub use embedded_charts::prelude::{chart_config, constants, data_points, quick, types};
}

#[test]
fn prelude_names_resolve_through_the_glob() {
    // Types and values through the glob import itself.
    let _: Option<Point2D> = None;
    let _: Option<ChartError> = None;
    let _: Option<DataError> = None;
    let _: Option<LayoutError> = None;
    let _: Option<RenderError> = None;
    let _: Option<Margins> = None;
    let _: Option<ChartConfig<Rgb565>> = None;
    let _: Option<Rgb565> = None;
    let _: Option<BinaryColor> = None;
    let _: Option<Size> = None;
    let _: Option<Point> = None;
    let _: Option<Circle> = None;
    let _: Option<Line> = None;
    let _: Option<Rectangle> = None;
    let _: Option<ChartPreset> = None;
    let _: Option<LinearAxis<f32, Rgb565>> = None;
    let _ = core::mem::size_of::<StaticDataSeries<Point2D, 4>>();
    let _ = core::mem::size_of::<MultiSeries<Point2D, 2, 4>>();
    let _ = constants::DEFAULT_MARGINS;
    let _ = constants::DEFAULT_GRID_SPACING;
    let series = data_points![(0.0, 1.0), (1.0, 2.0)];
    assert_eq!(series.len(), 2);
    let _: ChartConfig<Rgb565> = chart_config! { grid: true, };
    let _ = quick::data_series_from_tuples(&[(0.0, 1.0)]).unwrap();
    let _: types::StandardDataSeries = StaticDataSeries::new();
    #[cfg(feature = "line")]
    {
        let _ = core::mem::size_of::<LineChart<Rgb565>>();
        let _ = quick::line_chart();
    }
}
