//! Behaviour of `LineChart` that a mutation survey of `src/chart/line.rs`
//! found no test noticing.
//!
//! No golden hashes: expected pixels are computed here or are exact by
//! construction.

#![cfg(feature = "line")]

use std::collections::{BTreeMap, BTreeSet};

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        CurveChart, LineChart, LineChartBuilder, MarkerShape, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::ChartError,
    grid::GridSystem,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const FILL: Rgb565 = Rgb565::new(0, 0, 31);
const MARKER: Rgb565 = Rgb565::new(0, 63, 0);

type Pixels = BTreeSet<(i32, i32)>;

/// Records the final picture and every pixel painted in the fill colour, also
/// those the line or markers cover afterwards. Reaches far past any display.
#[derive(Default)]
struct Recorder {
    picture: BTreeMap<(i32, i32), u16>,
    filled: Pixels,
}

impl Recorder {
    fn of(&self, color: Rgb565) -> Pixels {
        let wanted = color.into_storage();
        self.picture
            .iter()
            .filter(|(_, c)| **c == wanted)
            .map(|(p, _)| *p)
            .collect()
    }
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(
            Point::new(-(1 << 22), -(1 << 22)),
            Size::new(1 << 23, 1 << 23),
        )
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            self.picture.insert((p.x, p.y), c.into_storage());
            if c == FILL {
                self.filled.insert((p.x, p.y));
            }
        }
        Ok(())
    }

    // Backgrounds of the huge viewports used here must not be materialised.
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        if area.size.width > 4096 || area.size.height > 4096 {
            return Ok(());
        }
        self.draw_iter(area.points().map(|p| Pixel(p, color)))
    }
}

fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

fn config(margins: Margins) -> ChartConfig<Rgb565> {
    ChartConfig {
        background_color: None,
        margins,
        ..Default::default()
    }
}

fn builder() -> LineChartBuilder<Rgb565> {
    LineChart::builder().line_color(LINE)
}

fn draw_with(
    chart: &LineChart<Rgb565>,
    points: &[(f32, f32)],
    margins: Margins,
    viewport: Rectangle,
) -> Recorder {
    let mut target = Recorder::default();
    chart
        .draw(&series(points), &config(margins), viewport, &mut target)
        .unwrap();
    target
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn marker(shape: MarkerShape, size: u32) -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape,
        size,
        color: MARKER,
        visible: true,
    }
}

// ---- value to pixel mapping and clipping ----

#[test]
fn flat_data_is_drawn_in_the_middle() {
    let chart = builder().build().unwrap();
    // A 101x65 plot area at (10, 10).
    let got = draw_with(
        &chart,
        &[(0.0, 5.0), (1.0, 5.0)],
        Margins::all(10),
        rect(0, 0, 121, 85),
    );
    let expected: Pixels = (10..=110).map(|x| (x, 42)).collect();
    assert_eq!(got.of(LINE), expected);
}

#[test]
fn far_corners_of_a_huge_plot_are_not_pulled_in() {
    let chart = builder()
        .with_markers(marker(MarkerShape::Square, 2))
        .build()
        .unwrap();
    let got = draw_with(
        &chart,
        &[(0.0, 0.0), (1.0, 1.0)],
        Margins::all(10),
        rect(0, 0, 100_000, 100_000),
    );
    let pixels = got.of(MARKER);
    // Bottom left and top right corners of the plot, 2x2 each.
    for corner in [(10, 99_989), (99_989, 10)] {
        assert!(pixels.contains(&corner), "no marker at {corner:?}");
    }
}

#[test]
fn a_small_viewport_far_from_the_origin_is_drawn() {
    let chart = builder().build().unwrap();
    for (x, y) in [(2000, 0), (0, 2000)] {
        let got = draw_with(
            &chart,
            &[(0.0, 0.0), (1.0, 1.0)],
            Margins::all(10),
            rect(x, y, 600, 600),
        );
        assert!(!got.of(LINE).is_empty(), "nothing drawn at ({x}, {y})");
    }
}

#[test]
fn viewports_are_drawn_up_to_the_coordinate_limit_and_not_past_it() {
    const LIMIT: i32 = 1 << 20;
    let chart = builder().build().unwrap();
    let drawn = |x, y| {
        !draw_with(
            &chart,
            &[(0.0, 0.0), (1.0, 1.0)],
            Margins::all(10),
            rect(x, y, 100, 80),
        )
        .of(LINE)
        .is_empty()
    };
    assert!(drawn(-LIMIT, 0));
    assert!(drawn(0, -LIMIT));
    assert!(drawn(LIMIT - 100, 0));
    assert!(drawn(0, LIMIT - 80));
    assert!(!drawn(-LIMIT - 1, 0));
    assert!(!drawn(0, -LIMIT - 1));
}

#[test]
fn margins_that_leave_no_width_or_no_height_draw_nothing() {
    let chart = builder()
        .fill_area(FILL)
        .with_markers(marker(MarkerShape::Square, 4))
        .build()
        .unwrap();
    for margins in [Margins::new(10, 60, 10, 61), Margins::new(40, 10, 45, 10)] {
        let got = draw_with(
            &chart,
            &[(0.0, 0.0), (1.0, 1.0)],
            margins,
            rect(0, 0, 121, 85),
        );
        assert!(got.picture.is_empty(), "{margins:?}");
    }
}

// ---- thick and long lines ----

/// Pixels in the middle column of a horizontal line `length` pixels long.
fn thickness(width: u32, length: u32) -> usize {
    // `set_style`, because the builder limits the width to 10.
    let mut chart = builder().build().unwrap();
    let mut style = chart.style().clone();
    style.line_width = width;
    chart.set_style(style);
    let got = draw_with(
        &chart,
        &[(0.0, 5.0), (1.0, 5.0)],
        Margins::all(10),
        rect(0, 0, length + 21, 101),
    );
    let middle = 10 + length as i32 / 2;
    got.of(LINE).iter().filter(|p| p.0 == middle).count()
}

#[test]
fn a_wide_long_line_is_narrowed_only_as_far_as_needed() {
    // 4 * w^2 * len^2 <= 2^28 gives w = 16 for len = 500.
    assert_eq!(thickness(20, 500), 16);
    // Width 8 and length 1024 fit exactly.
    assert_eq!(thickness(8, 1024), 8);
}

#[test]
fn the_longest_line_that_fits_is_drawn() {
    // 4 * len^2 == 2^28.
    assert_eq!(thickness(1, 8192), 1);
}

// ---- area fill ----

/// The fill of `points` in a 129x65 plot area at (10, 10), for x and y in
/// 0..=16: every column is filled from the first segment spanning it down to
/// the bottom of the plot.
fn expected_fill(points: &[(i32, i32)]) -> Pixels {
    let screen: Vec<(i32, i32)> = points
        .iter()
        .map(|&(x, y)| (10 + 8 * x, 74 - 4 * y))
        .collect();
    let mut expected = Pixels::new();
    for x in 10..=138 {
        let segment = screen
            .windows(2)
            .find(|s| (s[0].0.min(s[1].0)..=s[0].0.max(s[1].0)).contains(&x));
        if let Some(&[a, b]) = segment {
            let dx = b.0 - a.0;
            let top = a.1 + ((x - a.0) * (b.1 - a.1) * dx.signum()).div_euclid(dx.abs());
            expected.extend((top..=74).map(|y| (x, y)));
        }
    }
    expected
}

fn assert_fill(points: &[(i32, i32)]) {
    let chart = builder().fill_area(FILL).build().unwrap();
    let data: Vec<(f32, f32)> = points.iter().map(|&(x, y)| (x as f32, y as f32)).collect();
    let got = draw_with(&chart, &data, Margins::all(10), rect(0, 0, 149, 85)).filled;
    let expected = expected_fill(points);
    let missing: Vec<_> = expected.difference(&got).take(5).collect();
    let extra: Vec<_> = got.difference(&expected).take(5).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "{points:?}: missing {missing:?}, extra {extra:?}"
    );
}

#[test]
fn two_points_are_filled() {
    assert_fill(&[(0, 0), (16, 16)]);
}

#[test]
fn fill_of_back_and_forth_data_follows_the_first_segment_of_each_column() {
    assert_fill(&[(0, 2), (8, 14), (4, 0), (16, 16), (12, 4)]);
    assert_fill(&[(16, 16), (0, 0), (12, 2)]);
}

#[test]
fn fill_stops_at_the_right_edge_of_the_plot() {
    let axis = LinearAxis::new(0.0, 8.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
    let chart = builder().fill_area(FILL).with_x_axis(axis).build().unwrap();
    // x in order, and x going back and forth: the two ways the fill is walked.
    for points in [
        &[(0.0, 0.0), (8.0, 8.0), (16.0, 16.0)][..],
        &[(0.0, 0.0), (16.0, 16.0), (4.0, 2.0)][..],
    ] {
        let got = draw_with(&chart, points, Margins::all(10), rect(0, 0, 149, 85)).filled;
        assert_eq!(got.iter().map(|p| p.0).max(), Some(138), "{points:?}");
    }
}

#[test]
fn a_very_tall_area_fill_does_not_panic() {
    let chart = builder().fill_area(FILL).build().unwrap();
    let mut target = Recorder::default();
    let result = chart.draw(
        &series(&[(0.0, 0.0), (1.0, 1.0)]),
        &config(Margins::all(10)),
        rect(0, 0, 40, 40_000),
        &mut target,
    );
    assert_eq!(result, Ok(()));
}

// ---- smoothing ----

#[test]
fn a_smoothed_curve_holds_256_points_and_no_more() {
    let result = |points: u32, subdivisions: u32| {
        let data: Vec<(f32, f32)> = (0..points).map(|i| (i as f32, (i % 2) as f32)).collect();
        // `set_style`, because the builder limits the subdivisions to 16.
        let mut chart = builder().smooth(true).build().unwrap();
        let mut style = chart.style().clone();
        style.smooth_subdivisions = subdivisions;
        chart.set_style(style);
        chart.draw(
            &series(&data),
            &config(Margins::all(10)),
            rect(0, 0, 300, 100),
            &mut Recorder::default(),
        )
    };
    // 15 * 17 + 1 = 256 and 16 * 16 + 1 = 257.
    assert_eq!(result(16, 17), Ok(()));
    assert_eq!(result(17, 16), Err(ChartError::MemoryFull));
}

// ---- markers ----

/// The marker pixels around the data point (0, 0), at (10, 74), with the
/// other point of the series far to the right.
fn first_marker(shape: MarkerShape, size: u32) -> Pixels {
    let chart = builder().with_markers(marker(shape, size)).build().unwrap();
    let got = draw_with(
        &chart,
        &[(0.0, 0.0), (1.0, 1.0)],
        Margins::all(10),
        rect(0, 0, 121, 85),
    );
    let mut pixels = got.of(MARKER);
    pixels.retain(|p| p.0 < 60);
    pixels
}

#[test]
fn a_square_marker_is_centred_on_its_point() {
    let expected: Pixels = (71..77)
        .flat_map(|y| (7..13).map(move |x| (x, y)))
        .collect();
    assert_eq!(first_marker(MarkerShape::Square, 6), expected);
}

#[test]
fn a_triangle_marker_points_up_and_is_centred_on_its_point() {
    let pixels = first_marker(MarkerShape::Triangle, 8);
    let row = |y| -> Vec<i32> { pixels.iter().filter(|p| p.1 == y).map(|p| p.0).collect() };
    assert_eq!(pixels.iter().map(|p| p.1).min(), Some(70));
    assert_eq!(row(70), [10]);
    // The vertices are 4 pixels out; today the bottom row (78) is not filled,
    // which is not pinned here.
    let bottom = pixels.iter().map(|p| p.1).max().unwrap();
    assert!((77..=78).contains(&bottom), "{bottom}");
    let (first, last) = (row(bottom)[0], *row(bottom).last().unwrap());
    assert_eq!(first + last, 20);
    assert!(last - first >= 6);
}

// ---- the animated chart ----

#[cfg(feature = "animations")]
mod animated {
    use super::*;
    use embedded_charts::animation::EasingFunction;
    use embedded_charts::axes::Axis;
    use embedded_charts::chart::{
        traits::{AnimatedChart, AxisChart},
        AnimatedLineChart,
    };

    const BACKGROUND: Rgb565 = Rgb565::new(0, 0, 0);

    #[test]
    fn builder_options_are_kept() {
        let x = LinearAxis::new(0.0, 8.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
        let y = LinearAxis::new(0.0, 9.0, AxisOrientation::Vertical, AxisPosition::Left);
        // Each option is followed by all the later ones, so none may reset the
        // ones before it.
        let start = AnimatedLineChart::<Rgb565>::builder();
        #[cfg(feature = "anti-aliasing")]
        let start = start.anti_alias(BACKGROUND);
        let chart = start
            .line_color(LINE)
            .line_width(3)
            .fill_area(FILL)
            .with_markers(marker(MarkerShape::Square, 4))
            .with_title("title")
            .background_color(BACKGROUND)
            .margins(Margins::all(3))
            .smooth(true)
            .smooth_subdivisions(5)
            .with_grid(GridSystem::new())
            .with_x_axis(x)
            .with_y_axis(y)
            .frame_rate(30)
            .build()
            .unwrap();
        let style = chart.style();
        #[cfg(feature = "anti-aliasing")]
        assert!(style.anti_alias.is_some());
        assert_eq!(style.line_color, LINE);
        assert_eq!(style.line_width, 3);
        assert!(style.fill_area);
        assert_eq!(style.fill_color, Some(FILL));
        assert_eq!(style.markers.map(|m| m.size), Some(4));
        assert!(style.smooth);
        assert_eq!(style.smooth_subdivisions, 5);
        assert_eq!(chart.config().title.as_deref(), Some("title"));
        assert_eq!(chart.config().background_color, Some(BACKGROUND));
        assert_eq!(chart.config().margins, Margins::all(3));
        assert!(chart.grid().is_some());
        assert_eq!(chart.base_chart().x_axis().map(|a| a.max()), Ok(8.0));
        assert_eq!(chart.base_chart().y_axis().map(|a| a.max()), Ok(9.0));
    }

    #[test]
    fn setters_reach_the_base_chart() {
        let mut chart: AnimatedLineChart<Rgb565> = AnimatedLineChart::new();
        let mut style = chart.style().clone();
        style.line_width = 7;
        chart.set_style(style);
        assert_eq!(chart.style().line_width, 7);
        assert_eq!(chart.base_chart().style().line_width, 7);
        chart.set_config(config(Margins::all(3)));
        assert_eq!(chart.config().margins, Margins::all(3));
        assert_eq!(chart.base_chart().config().margins, Margins::all(3));
        chart.set_grid(Some(GridSystem::new()));
        assert!(chart.grid().is_some());
        assert!(chart.base_chart().grid().is_some());

        let mut style = chart.style().clone();
        style.line_width = 5;
        chart.base_chart_mut().set_style(style);
        assert_eq!(chart.style().line_width, 5);
    }

    #[test]
    fn animated_data_is_kept() {
        let mut chart: AnimatedLineChart<Rgb565> = AnimatedLineChart::new();
        chart.set_animated_data(Some(series(&[(0.0, 5.0), (1.0, 5.0)])));
        assert_eq!(chart.animated_data().map(|d| d.as_slice().len()), Some(2));
    }

    #[test]
    fn the_animator_interpolates_between_two_series() {
        let chart: AnimatedLineChart<Rgb565> = AnimatedLineChart::new();
        let animator = chart.create_transition_animator(
            series(&[(0.0, 0.0), (1.0, 2.0)]),
            series(&[(0.0, 4.0), (1.0, 6.0)]),
            EasingFunction::Linear,
        );
        let half = AnimatedLineChart::<Rgb565>::interpolate_with_animator(&animator, 50)
            .expect("an interpolated series");
        let ys: Vec<f32> = half.as_slice().iter().map(|p| p.y).collect();
        assert_eq!(ys, [2.0, 4.0]);
    }
}

// ---- the margins a curve chart draws the line with ----

#[test]
fn a_curve_chart_with_only_a_y_axis_or_a_grid_uses_the_passed_margins() {
    // Not a colour the axes draw with.
    const CURVE: Rgb565 = Rgb565::new(5, 11, 7);
    let axis = LinearAxis::new(0.0, 1.0, AxisOrientation::Vertical, AxisPosition::Left);
    let charts = [
        CurveChart::builder()
            .line_color(CURVE)
            .with_y_axis(axis)
            .build()
            .unwrap(),
        CurveChart::builder()
            .line_color(CURVE)
            .with_grid(GridSystem::new())
            .build()
            .unwrap(),
    ];
    for chart in charts {
        let mut got = Recorder::default();
        chart
            .draw(
                &series(&[(0.0, 0.0), (1.0, 1.0)]),
                &config(Margins::all(30)),
                rect(0, 0, 121, 101),
                &mut got,
            )
            .unwrap();
        // The axis is drawn over the left end, so only the right end is
        // checked; the default margins would give 110.
        assert_eq!(got.of(CURVE).iter().map(|p| p.0).max(), Some(90));
    }
}
