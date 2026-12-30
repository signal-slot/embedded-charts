//! Repeated pixel writes of grids, axes and a four-panel dashboard.
//!
//! On a display without a frame buffer every repeated write of a pixel costs
//! bus time. `WriteCountingTarget` (320x240, `Rgb565`, as in
//! `chart_overdraw.rs`) counts, per pixel, the writes through `draw_iter`,
//! `fill_contiguous` and `fill_solid`, clipped to the target. For each drawing:
//!
//! * `written`: all writes,
//! * `distinct`: pixels written at least once,
//! * `repeats`: `written - distinct`.
//!
//! Run with `--nocapture` for one row per drawing. Each drawing asserts an
//! upper bound on `repeats`, so a change that lowers them still passes. The
//! bound is the largest count of the five math backends.
//!
//! The fixtures follow `axes_grid_draw_calls.rs`, `grid_dashed_draw_calls.rs`
//! and the dashboard of `chart_draw_call_counts.rs`, scaled to 320x240. No
//! text labels are drawn.
//!
//! The grids and axes need no feature; the dashboard needs `gauge`, `heatmap`,
//! `box-plot` and `error-bars`.

use embedded_charts::{
    axes::{linear::LinearAxis, traits::Axis, AxisOrientation, AxisPosition},
    grid::{types::LinearGrid, GridContainer, GridSpacing, GridStyle, GridSystem},
    style::LinePattern,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;

/// Counts the writes of every pixel; keeps no colours.
struct WriteCountingTarget {
    writes: Vec<u32>,
}

impl WriteCountingTarget {
    fn new() -> Self {
        Self {
            writes: vec![0; (WIDTH * HEIGHT) as usize],
        }
    }

    fn write(&mut self, p: Point) {
        if p.x >= 0 && p.y >= 0 && (p.x as u32) < WIDTH && (p.y as u32) < HEIGHT {
            self.writes[(p.y as u32 * WIDTH + p.x as u32) as usize] += 1;
        }
    }
}

impl OriginDimensions for WriteCountingTarget {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for WriteCountingTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            self.write(p);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        // The colours cover the unclipped area row by row; `write` clips.
        for (p, _) in area.points().zip(colors) {
            self.write(p);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        for p in area.intersection(&self.bounding_box()).points() {
            self.write(p);
        }
        Ok(())
    }
}

/// Print the row of one drawing, require that something was drawn, and check
/// the upper bound on its repeated writes.
fn check(name: &str, t: &WriteCountingTarget, max_repeats: u64) {
    let written: u64 = t.writes.iter().map(|&n| u64::from(n)).sum();
    let distinct = t.writes.iter().filter(|&&n| n > 0).count() as u64;
    let repeats = written - distinct;
    eprintln!(
        "{name:<42} written={written:>6} distinct={distinct:>6} repeats={repeats:>6} \
         (bound {max_repeats})"
    );
    assert!(distinct > 0, "{name}: nothing drawn");
    assert!(
        repeats <= max_repeats,
        "{name}: {repeats} repeated writes, above bound {max_repeats}"
    );
}

fn full(w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(w, h))
}

// ---------------------------------------------------------------- grids

/// Horizontal lines every 24 px and vertical lines every 32 px.
fn grid(style: &GridStyle<Rgb565>) -> GridSystem<Rgb565> {
    let mut grid = GridSystem::<Rgb565>::new();
    grid.set_horizontal_grid(GridContainer::Linear(
        LinearGrid::horizontal(GridSpacing::Pixels(24)).with_style(style.clone()),
    ));
    grid.set_vertical_grid(GridContainer::Linear(
        LinearGrid::vertical(GridSpacing::Pixels(32)).with_style(style.clone()),
    ));
    grid
}

fn grid_style(pattern: LinePattern, width: u32, minor: bool) -> GridStyle<Rgb565> {
    let mut style = GridStyle::<Rgb565>::new();
    style.major.line.line_style.width = width;
    style.major.line.line_style.pattern = pattern;
    style.minor.line.line_style.width = width;
    style.minor.enabled = minor;
    style.visibility.minor = minor;
    style
}

/// Over the full target there are 9 horizontal and 9 vertical lines, so 81
/// crossings. A crossing of two lines of width `w` repeats `w * w` pixels.
/// Minor lines are not drawn by `LinearGrid`, so enabling them adds nothing.
#[test]
fn solid_grid_overdraw() {
    // (name, width, minor, bound on repeats)
    let cases = [
        ("grid major w1", 1, false, 81),
        ("grid major w3", 3, false, 729),
        ("grid major+minor w1", 1, true, 81),
        ("grid major+minor w3", 3, true, 729),
    ];
    for (name, width, minor, max_repeats) in cases {
        let mut t = WriteCountingTarget::new();
        grid(&grid_style(LinePattern::Solid, width, minor))
            .draw(full(WIDTH, HEIGHT), &mut t)
            .unwrap();
        check(name, &t, max_repeats);
    }
}

/// Repeats come only from crossings, and only where both lines have a dash or
/// a dot there.
///
/// * dashed w1: all 81 crossings fall on a dash of both lines;
/// * dashed w3: of each 3x3 crossing, 2 rows and 2 or 3 columns are covered by
///   both (2+3+2 columns in three vertical lines, 21 in nine, x 2 rows x 9);
/// * dotted w1: 2x2 dots every 6 px overlap at every third vertical line, 27
///   crossings x 4 px.
#[test]
fn patterned_grid_overdraw() {
    // (name, pattern, width, bound on repeats)
    let cases = [
        ("grid dashed w1", LinePattern::Dashed, 1, 81),
        ("grid dashed w3", LinePattern::Dashed, 3, 378),
        ("grid dotted w1", LinePattern::Dotted, 1, 108),
    ];
    for (name, pattern, width, max_repeats) in cases {
        let mut t = WriteCountingTarget::new();
        grid(&grid_style(pattern, width, false))
            .draw(full(WIDTH, HEIGHT), &mut t)
            .unwrap();
        check(name, &t, max_repeats);
    }
}

// ----------------------------------------------------------------- axes

/// Plot area inside the target, so that the ticks, which point out of it, are
/// on the target.
fn plot() -> Rectangle {
    Rectangle::new(Point::new(20, 10), Size::new(280, 200))
}

fn x_axis() -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, 32.0, AxisOrientation::Horizontal, AxisPosition::Bottom).show_labels(false)
}

fn y_axis() -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, 40.0, AxisOrientation::Vertical, AxisPosition::Left).show_labels(false)
}

fn draw_axes(t: &mut WriteCountingTarget) {
    x_axis().draw(plot(), t).unwrap();
    y_axis().draw(plot(), t).unwrap();
}

/// The axis lines are 3 px wide and the ticks start on them.
///
/// * X: 4 ticks x 2 px of the tick on the line;
/// * Y: 5 ticks x 2 px;
/// * X+Y: the two above, and 4 px where the axis lines meet.
#[test]
fn axes_overdraw() {
    let mut t = WriteCountingTarget::new();
    x_axis().draw(plot(), &mut t).unwrap();
    check("axis X ticks", &t, 8);

    let mut t = WriteCountingTarget::new();
    y_axis().draw(plot(), &mut t).unwrap();
    check("axis Y ticks", &t, 10);

    let mut t = WriteCountingTarget::new();
    draw_axes(&mut t);
    check("axes X+Y ticks", &t, 22);
}

// -------------------------------------------------------- axes and grid

/// Grid first, then the axes over it.
///
/// * spaced grid (8 + 8 lines): 64 grid crossings, 8 vertical lines x 3 px
///   under the X axis, 8 horizontal lines x 2 px under the Y axis and the 22 px
///   of the axes themselves;
/// * grid at ticks alone: 4 x 5 crossings;
/// * axes and grid at ticks: those 20, the axes' 22 and 490 px of grid under
///   the axes. `draw_with_axes` also draws the lines at both axis minima, so
///   almost all of one horizontal (280 px) and one vertical (200 px) grid line
///   is painted over by an axis line.
#[test]
fn axes_and_grid_overdraw() {
    let style = grid_style(LinePattern::Solid, 1, false);

    let mut t = WriteCountingTarget::new();
    grid(&style).draw(plot(), &mut t).unwrap();
    draw_axes(&mut t);
    check("axes + spaced grid", &t, 126);

    let mut t = WriteCountingTarget::new();
    GridSystem::<Rgb565>::new()
        .draw_with_axes(plot(), Some(&x_axis()), Some(&y_axis()), &mut t)
        .unwrap();
    check("grid at axis ticks", &t, 20);
    draw_axes(&mut t);
    check("axes + grid at axis ticks", &t, 532);
}

// ------------------------------------------------------------ dashboard

/// 2x2 `SimpleDashboard` with 8 px spacing: a gauge (radius 40, three
/// threshold zones, value 75), an 8x4 heatmap, a box plot with 5 boxes and
/// error bars with 8 points.
///
/// * gauge: 64 px of the hub, whose three centred rectangles overlap each
///   other, and 7 px where the needle's strokes and the hub meet;
/// * heatmap: none;
/// * box plot: per box the median line over the box (16 px) and the two caps
///   over the whisker ends (1 px each);
/// * error bars: the two caps of each point over the whisker ends.
#[cfg(all(
    feature = "gauge",
    feature = "heatmap",
    feature = "box-plot",
    feature = "error-bars"
))]
#[test]
fn dashboard_overdraw() {
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartConfig},
            BoxPlotChart, BoxPlotData, BoxPlotStats, ColorRamp, ErrorBarData, ErrorBarRenderer,
            ErrorPoint, ErrorValue, GaugeChart, HeatmapChart, HeatmapData,
        },
        dashboard::{GridPosition, SimpleDashboard},
        data::{point::Point2D, series::StaticDataSeries},
    };

    fn draw_panel(idx: usize, vp: Rectangle, t: &mut WriteCountingTarget) {
        match idx {
            0 => {
                let gauge = GaugeChart::<Rgb565>::builder()
                    .value_range(0.0, 100.0)
                    .radius(40)
                    .add_threshold_zone(0.0, 40.0, Rgb565::GREEN)
                    .add_threshold_zone(40.0, 70.0, Rgb565::YELLOW)
                    .add_threshold_zone(70.0, 100.0, Rgb565::RED)
                    .build()
                    .unwrap();
                let mut s = StaticDataSeries::<Point2D, 1>::new();
                s.push(Point2D::new(0.0, 75.0)).unwrap();
                gauge.draw(&s, &ChartConfig::default(), vp, t).unwrap();
            }
            1 => {
                let ramp = ColorRamp::<Rgb565, 8>::from_colors(&[
                    Rgb565::BLUE,
                    Rgb565::GREEN,
                    Rgb565::RED,
                ])
                .unwrap();
                let chart = HeatmapChart::<Rgb565, 8>::builder()
                    .ramp(ramp)
                    .build()
                    .unwrap();
                let mut data = HeatmapData::<8, 4>::new();
                for r in 0..4 {
                    for c in 0..8 {
                        data.set(c, r, (c * 4 + r) as f32).unwrap();
                    }
                }
                chart.draw(&data, vp, t).unwrap();
            }
            2 => {
                let chart = BoxPlotChart::<Rgb565>::builder().build().unwrap();
                let mut data = BoxPlotData::<8>::default();
                for i in 0..5 {
                    let o = i as f32 * 2.0;
                    data.push(
                        BoxPlotStats::new(1.0 + o, 3.0 + o, 5.0 + o, 7.0 + o, 10.0 + o).unwrap(),
                    )
                    .unwrap();
                }
                chart.draw(&data, vp, t).unwrap();
            }
            _ => {
                let renderer = ErrorBarRenderer::<Rgb565>::builder()
                    .color(Rgb565::WHITE)
                    .build();
                let mut data = ErrorBarData::<8>::new();
                for i in 0..8 {
                    let x = i as f32;
                    data.push(ErrorPoint::new(
                        Point2D::new(x, 20.0 + (x * 0.8).sin() * 10.0),
                        ErrorValue::symmetric(3.0),
                    ))
                    .unwrap();
                }
                renderer.draw(&data, vp, t).unwrap();
            }
        }
    }

    let dash = SimpleDashboard::new(2, 2, 8);
    let mut combined = WriteCountingTarget::new();
    // (name, bound on repeats) of each panel drawn alone at its place
    let panels = [
        ("dashboard panel gauge", 71),
        ("dashboard panel heatmap", 0),
        ("dashboard panel box plot", 90),
        ("dashboard panel error bars", 16),
    ];
    for (idx, (name, max_repeats)) in panels.into_iter().enumerate() {
        let position = GridPosition::new((idx / 2) as u8, (idx % 2) as u8);
        let vp = dash.get_viewport(position, full(WIDTH, HEIGHT));
        draw_panel(idx, vp, &mut combined);
        let mut alone = WriteCountingTarget::new();
        draw_panel(idx, vp, &mut alone);
        check(name, &alone, max_repeats);
    }
    // The panels do not overlap, so this is the sum of the four rows above.
    check("dashboard 2x2", &combined, 177);
}
