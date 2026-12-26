//! One function per chart type: it makes a chart and its data from the
//! generator and draws them. The place comes from the caller.

mod axes;
mod legend;

use crate::{
    rng::{Rng, Scale},
    SEED,
};
use embedded_charts::{
    chart::{
        self, BoxPlotChart, BoxPlotData, BoxPlotStats, CollisionSettings, CollisionStrategy,
        ColorMapping, ColorMappingStrategy, ColorRamp, ConnectionStyle, ErrorBarData,
        ErrorBarRenderer, ErrorPoint, ErrorValue, HeatmapChart, HeatmapData, StackedBarWidth,
    },
    heapless,
    prelude::*,
};

/// Every chart type, and axes with a grid and the legend.
pub const FAMILIES: [&str; 15] = [
    "line",
    "smoothed_line",
    "curve",
    "bar",
    "stacked_bars",
    "stacked_lines",
    "pie",
    "donut",
    "scatter",
    "gauge",
    "heatmap",
    "box_plot",
    "error_bars",
    "axes_grid",
    "legend",
];

/// Draws the chart of a case into `at`. The chart and its data depend only on
/// the seed, the family and the case, never on the place.
///
/// # Errors
///
/// The library's.
pub fn draw<D: Target>(family: u32, case: u32, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let rng = &mut Rng::new(SEED, family, case);
    match FAMILIES[family as usize] {
        "line" => line(rng, at, target),
        "smoothed_line" => smoothed_line(rng, at, target),
        "curve" => curve(rng, at, target),
        "bar" => bar(rng, at, target),
        "stacked_bars" => stacked_bars(rng, at, target),
        "stacked_lines" => stacked_lines(rng, at, target),
        "pie" => pie(rng, at, target),
        "donut" => donut(rng, at, target),
        "scatter" => scatter(rng, at, target),
        "gauge" => gauge(rng, at, target),
        "heatmap" => heatmap(rng, at, target),
        "box_plot" => box_plot(rng, at, target),
        "error_bars" => error_bars(rng, at, target),
        "axes_grid" => axes::axes_grid(rng, at, target),
        "legend" => legend::legend(rng, at, target),
        name => unreachable!("{name}"),
    }
}

/// What a case draws into.
pub trait Target: DrawTarget<Color = Rgb565> {}
impl<D: DrawTarget<Color = Rgb565>> Target for D {}

const COLORS: [Rgb565; 9] = [
    Rgb565::RED,
    Rgb565::GREEN,
    Rgb565::BLUE,
    Rgb565::YELLOW,
    Rgb565::MAGENTA,
    Rgb565::CYAN,
    Rgb565::WHITE,
    Rgb565::CSS_ORANGE,
    Rgb565::CSS_STEEL_BLUE,
];

type Series = StaticDataSeries<Point2D, 256>;

fn color(rng: &mut Rng) -> Rgb565 {
    rng.pick(&COLORS)
}

/// Small, so that they leave something of a tiny viewport.
fn margins(rng: &mut Rng) -> Margins {
    Margins::new(
        rng.uint(0, 4),
        rng.uint(0, 4),
        rng.uint(0, 4),
        rng.uint(0, 4),
    )
}

/// `n` points at x = 0, 1, 2, ...
fn indexed(rng: &mut Rng, n: u32, y: Scale) -> ChartResult<Series> {
    let mut data = Series::new();
    for x in 0..n {
        data.push(Point2D::new(x as f32, y.value(rng)))?;
    }
    Ok(data)
}

/// `n` points with growing x in uneven steps.
fn walk(rng: &mut Rng, n: u32, y: Scale) -> ChartResult<Series> {
    let mut data = Series::new();
    let div = rng.pick(&[1, 3, 10, 64]);
    let mut x = rng.int(-200, 200);
    for _ in 0..n {
        data.push(Point2D::new(x as f32 / div as f32, y.value(rng)))?;
        x += rng.int(1, 40);
    }
    Ok(data)
}

/// `n` points anywhere.
fn cloud(rng: &mut Rng, n: u32) -> ChartResult<Series> {
    let (x, y) = (rng.scale(), rng.scale());
    let mut data = Series::new();
    for _ in 0..n {
        data.push(Point2D::new(x.value(rng), y.value(rng)))?;
    }
    Ok(data)
}

fn markers(rng: &mut Rng) -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape: rng.pick(&[
            MarkerShape::Circle,
            MarkerShape::Square,
            MarkerShape::Diamond,
            MarkerShape::Triangle,
        ]),
        size: rng.uint(1, 9),
        color: color(rng),
        visible: true,
    }
}

fn line_builder(rng: &mut Rng) -> LineChartBuilder<Rgb565> {
    let mut b = LineChart::builder()
        .line_color(color(rng))
        .line_width(rng.uint(1, 5));
    if rng.one_in(2) {
        b = b.margins(margins(rng));
    }
    if rng.one_in(3) {
        b = b.fill_area(color(rng));
    }
    if rng.one_in(2) {
        b = b.with_markers(markers(rng));
    }
    if rng.one_in(5) {
        b = b.background_color(color(rng));
    }
    if rng.one_in(3) {
        #[cfg(feature = "floating-point")]
        {
            b = b.anti_alias(Rgb565::BLACK);
        }
    }
    b
}

fn line<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let (n, y) = (rng.uint(1, 40), rng.scale());
    let data = walk(rng, n, y)?;
    let chart = line_builder(rng).build()?;
    chart.draw(&data, chart.config(), at, target)
}

fn smoothed_line<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let (n, y) = (rng.uint(2, 24), rng.scale());
    let data = walk(rng, n, y)?;
    let chart = line_builder(rng)
        .smooth(true)
        .smooth_subdivisions(rng.uint(1, 16))
        .build()?;
    chart.draw(&data, chart.config(), at, target)
}

fn curve<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let n = rng.uint(2, 14);
    let closed = rng.one_in(4);
    let data = if closed {
        cloud(rng, n)?
    } else {
        let y = rng.scale();
        walk(rng, n, y)?
    };
    let mut b = CurveChart::builder()
        .interpolation_type(rng.pick(&[
            InterpolationType::Linear,
            InterpolationType::CubicSpline,
            InterpolationType::CatmullRom,
            InterpolationType::Bezier,
        ]))
        .subdivisions(rng.uint(1, 16))
        .tension(rng.real(0, 20, 20))
        .closed(closed)
        .line_color(color(rng))
        .line_width(rng.uint(1, 4));
    if rng.one_in(2) {
        b = b.margins(margins(rng));
    }
    if rng.one_in(3) {
        b = b.fill_area(color(rng));
    }
    if rng.one_in(2) {
        b = b.with_markers(markers(rng));
    }
    let chart = b.build()?;
    chart.draw(&data, chart.config(), at, target)
}

fn bar<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let (n, y) = (rng.uint(1, 16), rng.scale());
    let data = indexed(rng, n, y)?;
    let width = match rng.uint(0, 2) {
        0 => BarWidth::Auto,
        1 => BarWidth::Fixed(rng.uint(1, 14)),
        _ => BarWidth::Percentage(rng.real(1, 100, 100)),
    };
    let colors = [color(rng), color(rng), color(rng)];
    let mut b = BarChart::builder()
        .orientation(rng.pick(&[BarOrientation::Vertical, BarOrientation::Horizontal]))
        .bar_width(width)
        .spacing(rng.uint(0, 6))
        .colors(&colors[..rng.uint(1, 3) as usize]);
    if rng.one_in(3) {
        let line = LineStyle::solid(color(rng)).width(rng.uint(1, 3));
        b = b.with_border(BorderStyle::new(line));
    }
    if rng.one_in(5) {
        b = b.background_color(color(rng));
    }
    let chart = b.build()?;
    chart.draw(&data, chart.config(), at, target)
}

fn layers(rng: &mut Rng) -> ChartResult<StackedData<Point2D, 256>> {
    let n = rng.uint(1, 16);
    // Mostly positive, as stacks are.
    let y = if rng.one_in(5) {
        rng.scale()
    } else {
        rng.positive_scale()
    };
    let mut data = StackedData::new();
    for _ in 0..rng.uint(1, 5) {
        let layer = indexed(rng, n, y)?;
        data.add_layer(layer, "layer", color(rng))?;
    }
    Ok(data)
}

fn stacked_bars<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let data = layers(rng)?;
    let width = match rng.uint(0, 2) {
        0 => StackedBarWidth::Auto,
        1 => StackedBarWidth::Fixed(rng.uint(1, 14)),
        _ => StackedBarWidth::Percentage(rng.real(1, 40, 100)),
    };
    let chart = AnimatedStackedBarChart::<Rgb565>::builder()
        .bar_width(width)
        .spacing(rng.uint(0, 6))
        .margins(margins(rng))
        .build()?;
    chart.draw(&data, chart.config(), at, target)
}

fn stacked_lines<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let data = layers(rng)?;
    let chart = AnimatedStackedLineChart::<Rgb565>::builder()
        .smooth_lines(rng.one_in(2))
        .line_width(rng.uint(1, 4))
        .margins(margins(rng))
        .build()?;
    chart.draw(&data, chart.config(), at, target)
}

/// The slices and everything but the hole.
fn pie_parts(rng: &mut Rng) -> ChartResult<(Series, PieChartBuilder<Rgb565>)> {
    let (n, y) = (rng.uint(1, 12), rng.positive_scale());
    let data = indexed(rng, n, y)?;
    let mut b = PieChart::builder()
        .radius(rng.uint(2, 40))
        .colors(&COLORS)
        .start_angle(rng.real(-3600, 3600, 8));
    if rng.one_in(3) {
        #[cfg(feature = "floating-point")]
        {
            b = b.anti_alias(Rgb565::BLACK);
        }
    }
    if rng.one_in(3) {
        b = b.background_color(color(rng));
    }
    Ok((data, b))
}

fn pie<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let (data, b) = pie_parts(rng)?;
    let chart = b.build()?;
    chart.draw(&data, chart.config(), at, target)
}

fn donut<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let (data, b) = pie_parts(rng)?;
    let chart = if rng.one_in(2) {
        b.donut(rng.uint(0, 40))
    } else {
        b.donut_percentage(rng.uint(0, 100))
    }
    .build()?;
    chart.draw(&data, chart.config(), at, target)
}

fn scatter<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let n = rng.uint(1, 40);
    let data = cloud(rng, n)?;
    let mut b = ScatterChart::builder()
        .point_shape(rng.pick(&[
            PointShape::Circle,
            PointShape::Square,
            PointShape::Diamond,
            PointShape::Triangle,
            PointShape::Cross,
            PointShape::X,
            PointShape::Star,
        ]))
        .point_size(rng.uint(1, 13))
        .point_color(color(rng));
    if rng.one_in(2) {
        b = b.margins(margins(rng));
    }
    if rng.one_in(3) {
        b = b.point_border(chart::BorderStyle {
            color: color(rng),
            width: rng.uint(1, 3),
        });
    }
    if rng.one_in(2) {
        b = b.with_size_mapping(SizeMapping {
            min_size: rng.uint(1, 5),
            max_size: rng.uint(6, 18),
            scaling: rng.pick(&[
                SizeScaling::Linear,
                SizeScaling::SquareRoot,
                SizeScaling::Logarithmic,
            ]),
        });
    }
    if rng.one_in(2) {
        let mut colors = heapless::Vec::new();
        for _ in 0..rng.uint(1, 6) {
            // The list has room for 16.
            let _ = colors.push(color(rng));
        }
        b = b.with_color_mapping(ColorMapping {
            colors,
            strategy: rng.pick(&[
                ColorMappingStrategy::ValueBased,
                ColorMappingStrategy::IndexBased,
                ColorMappingStrategy::DistanceBased,
            ]),
        });
    }
    if rng.one_in(3) {
        b = b.with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: rng.uint(0, 6),
            strategy: rng.pick(&[CollisionStrategy::Hide, CollisionStrategy::Offset]),
        });
    }
    if rng.one_in(3) {
        b = b.with_connections(ConnectionStyle {
            color: color(rng),
            width: rng.uint(1, 3),
            pattern: rng.pick(&[
                chart::LinePattern::Solid,
                chart::LinePattern::Dashed,
                chart::LinePattern::Dotted,
            ]),
        });
    }
    if rng.one_in(3) {
        #[cfg(feature = "floating-point")]
        {
            b = b.anti_alias(Rgb565::BLACK);
        }
    }
    let chart = b.build()?;
    chart.draw(&data, chart.config(), at, target)
}

fn gauge<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let scale = rng.scale();
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, scale.value(rng)))?;
    let gauge_type = match rng.uint(0, 4) {
        0 => GaugeType::Semicircle,
        1 => GaugeType::ThreeQuarter,
        2 => GaugeType::FullCircle,
        _ => {
            let start = rng.int(-1440, 1440);
            GaugeType::Custom {
                start_angle: start as f32 / 4.0,
                end_angle: (start + rng.int(40, 1440)) as f32 / 4.0,
            }
        }
    };
    let (min, max) = scale.around(rng);
    let mut b = GaugeChart::builder()
        .gauge_type(gauge_type)
        .value_range(min, max)
        .radius(rng.uint(6, 40))
        .needle_style(
            rng.pick(&[NeedleShape::Line, NeedleShape::Arrow, NeedleShape::Pointer]),
            color(rng),
            rng.real(2, 20, 20),
            rng.uint(1, 5),
        );
    if rng.one_in(2) {
        b = b.clear_threshold_zones();
        for _ in 0..rng.uint(0, 5) {
            b = b.add_threshold_zone(scale.value(rng), scale.value(rng), color(rng));
        }
    }
    let chart = b.build()?;
    chart.draw(&data, chart.config(), at, target)
}

fn heatmap<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    match rng.uint(0, 3) {
        0 => heatmap_of::<6, 4, D>(rng, at, target),
        1 => heatmap_of::<3, 7, D>(rng, at, target),
        2 => heatmap_of::<13, 5, D>(rng, at, target),
        _ => heatmap_of::<1, 2, D>(rng, at, target),
    }
}

fn heatmap_of<const COLS: usize, const ROWS: usize, D: Target>(
    rng: &mut Rng,
    at: Rectangle,
    target: &mut D,
) -> ChartResult<()> {
    let scale = rng.scale();
    let mut data = HeatmapData::<COLS, ROWS>::new();
    for row in 0..ROWS {
        for col in 0..COLS {
            data.set(col, row, scale.value(rng))?;
        }
    }
    let ramp = if rng.one_in(2) {
        let colors = [color(rng), color(rng), color(rng), color(rng), color(rng)];
        ColorRamp::from_colors(&colors[..rng.uint(1, 5) as usize])?
    } else {
        let mut ramp = ColorRamp::<Rgb565, 8>::new();
        for _ in 0..rng.uint(1, 5) {
            ramp.add_stop(rng.real(0, 100, 100), color(rng))?;
        }
        ramp
    };
    let mut b = HeatmapChart::<Rgb565, 8>::builder()
        .ramp(ramp)
        .cell_gap(rng.uint(0, 3))
        .margins(margins(rng));
    if rng.one_in(3) {
        let (lo, hi) = scale.around(rng);
        b = b.value_range(lo.min(hi), hi.max(lo));
    }
    if rng.one_in(4) {
        b = b.cell_border(color(rng), rng.uint(1, 2));
    }
    b.build()?.draw(&data, at, target)
}

fn box_plot<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let scale = rng.scale();
    let mut data = BoxPlotData::<8>::new();
    for _ in 0..rng.uint(1, 8) {
        let mut samples = [0.0; 12];
        for v in &mut samples {
            *v = scale.value(rng);
        }
        let samples = &mut samples[..rng.uint(1, 12) as usize];
        data.push(BoxPlotStats::from_samples(samples)?)?;
    }
    let mut b = BoxPlotChart::<Rgb565>::builder()
        .box_color(color(rng))
        .median_color(color(rng))
        .whisker_color(color(rng))
        .spacing(rng.uint(0, 5));
    b = if rng.one_in(2) {
        b.box_width_px(rng.uint(1, 14))
    } else {
        b.box_width_fraction(rng.real(1, 50, 50))
    };
    if rng.one_in(2) {
        b = b.cap_width(rng.uint(0, 12));
    }
    if rng.one_in(2) {
        b = b.margins(margins(rng));
    }
    if rng.one_in(3) {
        let (lo, hi) = scale.around(rng);
        b = b.value_range(lo, hi);
    }
    b.build()?.draw(&data, at, target)
}

fn error_bars<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let (x, y) = (rng.scale(), rng.scale());
    let mut data = ErrorBarData::<16>::new();
    for _ in 0..rng.uint(1, 16) {
        let mut error = if rng.one_in(2) {
            ErrorValue::symmetric(y.length(rng))
        } else {
            ErrorValue::asymmetric(y.length(rng), y.length(rng))
        };
        if rng.one_in(3) {
            error = error.with_x_asymmetric(x.length(rng), x.length(rng));
        }
        let point = Point2D::new(x.value(rng), y.value(rng));
        data.push(ErrorPoint::new(point, error))?;
    }
    let mut b = ErrorBarRenderer::<Rgb565>::builder()
        .color(color(rng))
        .line_width(rng.uint(1, 3))
        .cap_width(rng.uint(0, 9));
    if rng.one_in(2) {
        b = b.margins(margins(rng));
    }
    if rng.one_in(3) {
        let ((x0, x1), (y0, y1)) = (x.around(rng), y.around(rng));
        b = b.bounds(DataBounds {
            min_x: x0,
            max_x: x1,
            min_y: y0,
            max_y: y1,
        });
    }
    b.build().draw(&data, at, target)
}
