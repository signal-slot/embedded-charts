//! Every chart that can draw `BinaryColor` must be readable on a 1-bit display.
//!
//! Each chart is drawn into a 128x64 frame buffer and checked for properties,
//! not hashes:
//!
//! - the picture is neither blank nor filled, with `On` data on an `Off`
//!   display and with `Off` data on an `On` display;
//! - changing one data value changes the picture;
//! - the data is where it belongs. Expected positions are worked out here from
//!   the viewport and margins, with a pixel of slack where the maths backends
//!   may round differently.
//!
//! Colours that carry data are set to `On` (or `Off` on an `On` display). Where
//! neighbouring data can only be told apart by colour (pie slices, stacked
//! layers, box and median) one of the two is given the background colour.
//!
//! The `#[ignore = "known: ..."]` tests record defects. Run them with
//! `cargo test --all-features --test one_bit_display -- --ignored`.
//!
//! `CustomChart` has no draw method, so there is nothing to test for it.

#![cfg(any(
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "scatter",
    feature = "gauge",
    feature = "stacked-bars",
    feature = "stacked-lines",
    feature = "heatmap",
    feature = "box-plot",
    feature = "error-bars"
))]
// Which helpers are used depends on the chart features.
#![allow(dead_code)]

use embedded_charts::chart::Margins;
use embedded_graphics::{
    pixelcolor::BinaryColor::{self, Off, On},
    prelude::*,
    primitives::Rectangle,
};

const W: i32 = 128;
const H: i32 = 64;

/// Margins given to every chart that takes them: the plot area is
/// x 4..=123, y 4..=59.
const MARGIN: u32 = 4;
const LEFT: i32 = 4;
const RIGHT: i32 = 123;
const TOP: i32 = 4;
const BOTTOM: i32 = 59;

fn margins() -> Margins {
    Margins::all(MARGIN)
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W as u32, H as u32))
}

#[derive(Clone, PartialEq)]
struct Fb {
    px: Vec<BinaryColor>,
}

impl Fb {
    fn new(cleared_to: BinaryColor) -> Self {
        Self {
            px: vec![cleared_to; (W * H) as usize],
        }
    }

    fn get(&self, x: i32, y: i32) -> BinaryColor {
        assert!((0..W).contains(&x) && (0..H).contains(&y), "({x}, {y})");
        self.px[(y * W + x) as usize]
    }

    fn count(&self, color: BinaryColor) -> usize {
        self.px.iter().filter(|&&c| c == color).count()
    }

    /// Whether any pixel within `slack` of `(x, y)` has `color`.
    fn near(&self, x: i32, y: i32, slack: i32, color: BinaryColor) -> bool {
        (y - slack..=y + slack).any(|py| {
            (x - slack..=x + slack)
                .any(|px| (0..W).contains(&px) && (0..H).contains(&py) && self.get(px, py) == color)
        })
    }

    fn pixels(&self, color: BinaryColor) -> impl Iterator<Item = (i32, i32)> + '_ {
        (0..H)
            .flat_map(|y| (0..W).map(move |x| (x, y)))
            .filter(move |&(x, y)| self.get(x, y) == color)
    }

    fn art(&self) -> String {
        let mut s = String::from("\n");
        for y in 0..H {
            for x in 0..W {
                s.push(if self.get(x, y) == On { '#' } else { '.' });
            }
            s.push('\n');
        }
        s
    }

    /// Neither blank nor filled: both colours cover more than a stray dot.
    #[track_caller]
    fn assert_readable(&self) {
        let on = self.count(On);
        let off = self.count(Off);
        assert!(
            on >= 16 && off >= 16,
            "blank or filled picture: {on} On, {off} Off{}",
            self.art()
        );
    }

    #[track_caller]
    fn assert_color(&self, x: i32, y: i32, color: BinaryColor) {
        assert!(
            self.get(x, y) == color,
            "expected {color:?} at ({x}, {y}){}",
            self.art()
        );
    }

    /// Every pixel of the inclusive rectangle has `color`.
    #[track_caller]
    fn assert_block(&self, x: (i32, i32), y: (i32, i32), color: BinaryColor) {
        for py in y.0..=y.1 {
            for px in x.0..=x.1 {
                self.assert_color(px, py, color);
            }
        }
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(p, c) in pixels {
            if (0..W).contains(&p.x) && (0..H).contains(&p.y) {
                self.px[(p.y * W + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

#[cfg(any(feature = "line", feature = "bar", feature = "scatter"))]
type Series = embedded_charts::data::StaticDataSeries<embedded_charts::data::Point2D, 256>;

#[cfg(any(
    feature = "line",
    feature = "bar",
    feature = "scatter",
    feature = "pie"
))]
fn series_of(
    values: &[f32],
) -> embedded_charts::data::StaticDataSeries<embedded_charts::data::Point2D, 256> {
    let mut s = embedded_charts::data::StaticDataSeries::new();
    for (i, &y) in values.iter().enumerate() {
        s.push(embedded_charts::data::Point2D::new(i as f32, y))
            .unwrap();
    }
    s
}

/// Screen position of value `i` of `values` in a chart that spreads the index
/// over the plot width and the value range over the plot height.
fn plot_point(values: &[f32], i: usize, margin: u32) -> (i32, i32) {
    let (left, right) = (margin as i32, W - 1 - margin as i32);
    let (top, bottom) = (margin as i32, H - 1 - margin as i32);
    let min = values.iter().copied().fold(f32::INFINITY, f32::min);
    let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let x = i as f32 / (values.len() - 1) as f32 * (right - left) as f32;
    let y = (values[i] - min) / (max - min) * (bottom - top) as f32;
    (left + x as i32, bottom - y as i32)
}

/// A polyline through `plot_point` of every value: an `ink` pixel near each
/// vertex, in every column near the straight segment, and none outside the plot.
#[cfg(feature = "line")]
#[track_caller]
fn assert_polyline(fb: &Fb, values: &[f32], ink: BinaryColor, margin: u32) {
    for i in 0..values.len() - 1 {
        let (x0, y0) = plot_point(values, i, margin);
        let (x1, y1) = plot_point(values, i + 1, margin);
        for x in x0..=x1 {
            let y = y0 + ((x - x0) as f32 / (x1 - x0) as f32 * (y1 - y0) as f32).round() as i32;
            assert!(
                (y - 2..=y + 2).any(|py| (0..H).contains(&py) && fb.get(x, py) == ink),
                "no line pixel in column {x} near y {y}{}",
                fb.art()
            );
        }
        assert!(fb.near(x0, y0, 1, ink), "vertex {i}{}", fb.art());
        assert!(fb.near(x1, y1, 1, ink), "vertex {}{}", i + 1, fb.art());
    }
    for (x, y) in fb.pixels(ink) {
        assert!(
            (margin as i32 - 1..=W - margin as i32).contains(&x)
                && (margin as i32 - 1..=H - margin as i32).contains(&y),
            "ink outside the plot at ({x}, {y}){}",
            fb.art()
        );
    }
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::chart::{Chart, ChartBuilder, LineChart};

    const VALUES: [f32; 7] = [0.0, 30.0, 10.0, 40.0, 20.0, 35.0, 5.0];

    fn draw(values: &[f32], ink: BinaryColor, paper: BinaryColor) -> Fb {
        let chart = LineChart::<BinaryColor>::builder()
            .line_color(ink)
            .background_color(paper)
            .margins(margins())
            .build()
            .unwrap();
        let mut fb = Fb::new(paper);
        chart
            .draw(&series_of(values), chart.config(), viewport(), &mut fb)
            .unwrap();
        fb
    }

    #[test]
    fn on_data_is_readable_and_in_place() {
        let fb = draw(&VALUES, On, Off);
        fb.assert_readable();
        assert_polyline(&fb, &VALUES, On, MARGIN);
    }

    #[test]
    fn off_data_is_readable_and_in_place() {
        let fb = draw(&VALUES, Off, On);
        fb.assert_readable();
        assert_polyline(&fb, &VALUES, Off, MARGIN);
    }

    #[test]
    fn a_changed_value_changes_the_picture() {
        let mut changed = VALUES;
        changed[2] = 25.0;
        assert!(draw(&VALUES, On, Off) != draw(&changed, On, Off));
    }

    #[test]
    #[ignore = "known: the default line colour Rgb565::BLUE converts to Off, so an unstyled line chart is blank on an Off display"]
    fn default_colours_are_visible_on_an_off_display() {
        let chart = LineChart::<BinaryColor>::new();
        let mut fb = Fb::new(Off);
        let data: Series = series_of(&VALUES);
        chart
            .draw(&data, chart.config(), viewport(), &mut fb)
            .unwrap();
        fb.assert_readable();
    }
}

#[cfg(feature = "line")]
mod curve {
    use super::*;
    use embedded_charts::chart::{Chart, CurveChart, MarkerShape, MarkerStyle};
    use embedded_charts::math::interpolation::InterpolationType;

    /// Rising values: no interpolation has to leave the data range.
    const VALUES: [f32; 5] = [0.0, 10.0, 20.0, 30.0, 40.0];
    const BENT: [f32; 5] = [0.0, 4.0, 12.0, 24.0, 40.0];

    /// The curve itself always uses the default margins (see
    /// `the_curve_uses_the_builder_margins`), so the tests use them too.
    const CURVE_MARGIN: u32 = 10;

    /// Without Bezier, which is covered by `a_bezier_curve_has_no_loops`.
    const KINDS: [InterpolationType; 3] = [
        InterpolationType::Linear,
        InterpolationType::CubicSpline,
        InterpolationType::CatmullRom,
    ];

    fn draw(values: &[f32], kind: InterpolationType, ink: BinaryColor, paper: BinaryColor) -> Fb {
        let chart = CurveChart::<BinaryColor>::builder()
            .line_color(ink)
            .background_color(paper)
            .margins(Margins::all(CURVE_MARGIN))
            .interpolation_type(kind)
            .build()
            .unwrap();
        let mut fb = Fb::new(paper);
        chart
            .draw(&series_of(values), chart.config(), viewport(), &mut fb)
            .unwrap();
        fb
    }

    /// An `ink` pixel in every column of the plot and at every data point.
    #[track_caller]
    fn assert_curve(fb: &Fb, values: &[f32], ink: BinaryColor) {
        let margin = CURVE_MARGIN as i32;
        for x in margin..W - margin {
            assert!(
                (margin - 1..=H - margin).any(|y| fb.get(x, y) == ink),
                "no curve pixel in column {x}{}",
                fb.art()
            );
        }
        for i in 0..values.len() {
            let (x, y) = plot_point(values, i, CURVE_MARGIN);
            assert!(fb.near(x, y, 2, ink), "data point {i}{}", fb.art());
        }
    }

    #[test]
    fn on_data_is_readable_and_in_place() {
        for kind in KINDS {
            let fb = draw(&BENT, kind, On, Off);
            fb.assert_readable();
            assert_curve(&fb, &BENT, On);
        }
    }

    #[test]
    fn a_straight_line_is_drawn_straight() {
        let fb = draw(&VALUES, InterpolationType::Linear, On, Off);
        assert_polyline(&fb, &VALUES, On, CURVE_MARGIN);
    }

    #[test]
    fn off_data_is_readable_and_in_place() {
        for kind in KINDS {
            let fb = draw(&BENT, kind, Off, On);
            fb.assert_readable();
            assert_curve(&fb, &BENT, Off);
        }
    }

    #[test]
    fn a_changed_value_changes_the_picture() {
        let mut changed = BENT;
        changed[2] = 20.0;
        for kind in KINDS {
            assert!(draw(&BENT, kind, On, Off) != draw(&changed, kind, On, Off));
        }
    }

    #[test]
    #[ignore = "known: the Bezier control points mix x and y units, so the curve loops, runs past the data and misses the last point"]
    fn a_bezier_curve_has_no_loops() {
        let fb = draw(&BENT, InterpolationType::Bezier, On, Off);
        assert_curve(&fb, &BENT, On);
    }

    #[test]
    fn markers_are_on_the_data_points() {
        let chart = CurveChart::<BinaryColor>::builder()
            .line_color(On)
            .margins(Margins::all(CURVE_MARGIN))
            .with_markers(MarkerStyle {
                shape: MarkerShape::Circle,
                size: 7,
                color: On,
                visible: true,
            })
            .build()
            .unwrap();
        let mut fb = Fb::new(Off);
        chart
            .draw(&series_of(&BENT), chart.config(), viewport(), &mut fb)
            .unwrap();
        for i in 0..BENT.len() {
            let (x, y) = plot_point(&BENT, i, CURVE_MARGIN);
            // The inside of the disc.
            fb.assert_block((x - 1, x + 1), (y - 1, y + 1), On);
        }
    }

    #[test]
    #[ignore = "known: the curve is drawn with the default margins of 10, not the builder's, while the markers use the builder's"]
    fn the_curve_uses_the_builder_margins() {
        let chart = CurveChart::<BinaryColor>::builder()
            .line_color(On)
            .margins(margins())
            .interpolation_type(InterpolationType::Linear)
            .build()
            .unwrap();
        let mut fb = Fb::new(Off);
        chart
            .draw(&series_of(&VALUES), chart.config(), viewport(), &mut fb)
            .unwrap();
        assert_polyline(&fb, &VALUES, On, MARGIN);
    }

    #[test]
    #[ignore = "known: a spline that overshoots is scaled to its own bounds, not the data's, so it misses the data points where the markers are"]
    fn an_overshooting_spline_passes_through_the_data_points() {
        let values = [0.0, 40.0, 40.0, 0.0];
        let fb = draw(&values, InterpolationType::CatmullRom, On, Off);
        assert_curve(&fb, &values, On);
    }

    #[test]
    #[ignore = "known: the default line colour Rgb565::BLUE converts to Off, so an unstyled curve chart is blank on an Off display"]
    fn default_colours_are_visible_on_an_off_display() {
        let chart = CurveChart::<BinaryColor>::new();
        let mut fb = Fb::new(Off);
        let data: Series = series_of(&BENT);
        chart
            .draw(&data, chart.config(), viewport(), &mut fb)
            .unwrap();
        fb.assert_readable();
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{
        BarChart, BarOrientation, BarWidth, Chart, ChartBuilder, ChartConfig,
    };

    /// Starts with 0 so that every bar's length is its value's share of the
    /// largest one.
    const VALUES: [f32; 5] = [0.0, 10.0, 20.0, 40.0, 30.0];
    const GAP: i32 = 2;

    fn draw(
        values: &[f32],
        orientation: BarOrientation,
        ink: BinaryColor,
        paper: BinaryColor,
    ) -> Fb {
        let mut chart = BarChart::<BinaryColor>::builder()
            .orientation(orientation)
            .bar_width(BarWidth::Auto)
            .spacing(GAP as u32)
            .colors(&[ink])
            .build()
            .unwrap();
        let config = ChartConfig {
            background_color: Some(paper),
            margins: margins(),
            ..ChartConfig::default()
        };
        chart.set_config(config.clone());
        let mut fb = Fb::new(paper);
        chart
            .draw(&series_of(values), &config, viewport(), &mut fb)
            .unwrap();
        fb
    }

    /// Vertical bars: slot (120 - 4 * 2) / 5 = 22 columns, plot height 56.
    #[track_caller]
    fn assert_columns(fb: &Fb, ink: BinaryColor, paper: BinaryColor) {
        const WIDTH: i32 = 22;
        for (i, v) in VALUES.iter().enumerate() {
            let x0 = LEFT + i as i32 * (WIDTH + GAP);
            let columns = (x0, x0 + WIDTH - 1);
            let height = ((v / 40.0 * 56.0) as i32).max(1);
            let top = BOTTOM + 1 - height;
            fb.assert_block(columns, ((top + 1).min(BOTTOM), BOTTOM), ink);
            if top - 2 >= 0 {
                fb.assert_block(columns, (0, top - 2), paper);
            }
            if i + 1 < VALUES.len() {
                fb.assert_block((x0 + WIDTH, x0 + WIDTH + GAP - 1), (0, H - 1), paper);
            }
        }
    }

    /// Horizontal bars: slot (56 - 4 * 2) / 5 = 9 rows, plot width 120.
    #[track_caller]
    fn assert_rows(fb: &Fb, ink: BinaryColor, paper: BinaryColor) {
        const HEIGHT: i32 = 9;
        for (i, v) in VALUES.iter().enumerate() {
            let y0 = TOP + i as i32 * (HEIGHT + GAP);
            let rows = (y0, y0 + HEIGHT - 1);
            let length = ((v / 40.0 * 120.0) as i32).max(1);
            let end = LEFT + length - 1;
            fb.assert_block((LEFT, (end - 1).max(LEFT)), rows, ink);
            if end + 2 < W {
                fb.assert_block((end + 2, W - 1), rows, paper);
            }
        }
    }

    #[test]
    fn on_columns_reach_their_height() {
        let fb = draw(&VALUES, BarOrientation::Vertical, On, Off);
        fb.assert_readable();
        assert_columns(&fb, On, Off);
    }

    #[test]
    fn off_columns_reach_their_height() {
        let fb = draw(&VALUES, BarOrientation::Vertical, Off, On);
        fb.assert_readable();
        assert_columns(&fb, Off, On);
    }

    #[test]
    fn horizontal_bars_reach_their_length() {
        for (ink, paper) in [(On, Off), (Off, On)] {
            let fb = draw(&VALUES, BarOrientation::Horizontal, ink, paper);
            fb.assert_readable();
            assert_rows(&fb, ink, paper);
        }
    }

    #[test]
    fn a_changed_value_changes_the_picture() {
        let mut changed = VALUES;
        changed[2] = 25.0;
        for orientation in [BarOrientation::Vertical, BarOrientation::Horizontal] {
            assert!(draw(&VALUES, orientation, On, Off) != draw(&changed, orientation, On, Off));
        }
    }

    #[test]
    #[ignore = "known: the default bar colours BLUE and RED convert to Off, so every other default bar vanishes on an Off display"]
    fn default_colours_show_every_bar_on_an_off_display() {
        let chart = BarChart::<BinaryColor>::new();
        let mut fb = Fb::new(Off);
        let data: Series = series_of(&[10.0, 20.0, 30.0, 40.0]);
        chart
            .draw(&data, chart.config(), viewport(), &mut fb)
            .unwrap();
        // Default margins of 10 and spacing of 2: bars of 25 columns, 27
        // apart, standing on row 53.
        for i in 0..4 {
            fb.assert_color(10 + i * 27 + 12, 53, On);
        }
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::{Chart, ChartBuilder, PieChart, PieChartBuilder};
    use std::f32::consts::TAU;

    const R: i32 = 28;
    const CENTRE: (i32, i32) = (64, 32);
    const QUARTERS: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

    fn builder() -> PieChartBuilder<BinaryColor> {
        PieChart::<BinaryColor>::builder()
            .center(Point::new(CENTRE.0, CENTRE.1))
            .radius(R as u32)
    }

    fn draw(values: &[f32], chart: PieChartBuilder<BinaryColor>, paper: BinaryColor) -> Fb {
        let chart = chart.build().unwrap();
        let mut fb = Fb::new(paper);
        chart
            .draw(&series_of(values), chart.config(), viewport(), &mut fb)
            .unwrap();
        fb
    }

    /// Calls `check` for points all round the arc of radius `r`, with the angle
    /// as a fraction of a turn counter-clockwise from the right.
    fn round(r: i32, mut check: impl FnMut(i32, i32, f32)) {
        for step in 0..360 {
            let turn = step as f32 / 360.0;
            let (sin, cos) = (turn * TAU).sin_cos();
            let x = CENTRE.0 + (r as f32 * cos).round() as i32;
            let y = CENTRE.1 - (r as f32 * sin).round() as i32;
            check(x, y, turn);
        }
    }

    #[test]
    fn a_disc_of_on_slices_is_on_over_its_whole_arc() {
        let fb = draw(&QUARTERS, builder().colors(&[On]), Off);
        fb.assert_readable();
        for r in [3, 10, 20, R - 1] {
            round(r, |x, y, _| fb.assert_color(x, y, On));
        }
        round(R + 2, |x, y, _| fb.assert_color(x, y, Off));
    }

    #[test]
    fn a_disc_of_off_slices_is_off_on_an_on_display() {
        let chart = builder().colors(&[Off]).background_color(On);
        let fb = draw(&QUARTERS, chart, On);
        fb.assert_readable();
        for r in [3, 10, 20, R - 1] {
            round(r, |x, y, _| fb.assert_color(x, y, Off));
        }
        round(R + 2, |x, y, _| fb.assert_color(x, y, On));
    }

    #[test]
    fn alternating_slices_are_where_their_shares_put_them() {
        // Shares of 1/8, 3/8, 2/8 and 2/8 of the turn.
        let values = [1.0, 3.0, 2.0, 2.0];
        let edges = [0.0, 0.125, 0.5, 0.75, 1.0];
        let fb = draw(&values, builder().colors(&[On, Off]), Off);
        fb.assert_readable();
        for r in [10, 20, R - 2] {
            // 1.5 pixels, as a fraction of the circle of radius r.
            let slack = 1.5 / (TAU * r as f32);
            round(r, |x, y, turn| {
                if edges.iter().all(|e| (turn - e).abs() > slack) {
                    let slice = edges[1..].iter().position(|&e| turn < e).unwrap();
                    fb.assert_color(x, y, if slice % 2 == 0 { On } else { Off });
                }
            });
        }
    }

    #[test]
    fn a_changed_value_changes_the_picture() {
        let draw = |values: &[f32]| draw(values, builder().colors(&[On, Off]), Off);
        assert!(draw(&QUARTERS) != draw(&[1.0, 2.0, 1.0, 1.0]));
    }

    #[test]
    fn a_donut_with_an_off_background_keeps_its_hole() {
        let chart = builder().colors(&[On]).donut(14).background_color(Off);
        let fb = draw(&QUARTERS, chart, Off);
        fb.assert_readable();
        for r in [17, 21, R - 1] {
            round(r, |x, y, _| fb.assert_color(x, y, On));
        }
        for r in [0, 5, 12] {
            round(r, |x, y, _| fb.assert_color(x, y, Off));
        }
    }

    #[test]
    #[ignore = "known: without a background colour the donut hole is filled WHITE, which is On, so the donut is a solid disc"]
    fn a_donut_without_a_background_keeps_its_hole() {
        let fb = draw(&QUARTERS, builder().colors(&[On]).donut(14), Off);
        fb.assert_color(CENTRE.0, CENTRE.1, Off);
    }

    #[test]
    #[ignore = "known: the default slice colours BLUE, RED and MAGENTA convert to Off, so slices vanish on an Off display"]
    fn default_colours_show_every_slice_on_an_off_display() {
        let fb = draw(&QUARTERS, builder(), Off);
        // The middle of each quarter.
        for (dx, dy) in [(12, -12), (-12, -12), (-12, 12), (12, 12)] {
            fb.assert_color(CENTRE.0 + dx, CENTRE.1 + dy, On);
        }
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{Chart, PointShape, ScatterChart};

    const VALUES: [f32; 5] = [0.0, 30.0, 10.0, 40.0, 20.0];
    const SIZE: u32 = 6;
    const SHAPES: [PointShape; 7] = [
        PointShape::Circle,
        PointShape::Square,
        PointShape::Diamond,
        PointShape::Triangle,
        PointShape::Cross,
        PointShape::X,
        PointShape::Star,
    ];

    fn draw(values: &[f32], shape: PointShape, ink: BinaryColor, paper: BinaryColor) -> Fb {
        let chart = ScatterChart::<BinaryColor>::builder()
            .point_shape(shape)
            .point_size(SIZE)
            .point_color(ink)
            .background_color(paper)
            .margins(margins())
            .build()
            .unwrap();
        let mut fb = Fb::new(paper);
        chart
            .draw(&series_of(values), chart.config(), viewport(), &mut fb)
            .unwrap();
        fb
    }

    /// Ink at every data point and nowhere else.
    #[track_caller]
    fn assert_points(fb: &Fb, ink: BinaryColor) {
        let points: Vec<_> = (0..VALUES.len())
            .map(|i| plot_point(&VALUES, i, MARGIN))
            .collect();
        for &(x, y) in &points {
            assert!(fb.near(x, y, 1, ink), "point at ({x}, {y}){}", fb.art());
        }
        let reach = SIZE as i32 / 2 + 1;
        for (x, y) in fb.pixels(ink) {
            assert!(
                points
                    .iter()
                    .any(|&(px, py)| (x - px).abs() <= reach && (y - py).abs() <= reach),
                "ink away from every point at ({x}, {y}){}",
                fb.art()
            );
        }
    }

    #[test]
    fn every_shape_marks_the_data_points() {
        for shape in SHAPES {
            for (ink, paper) in [(On, Off), (Off, On)] {
                let fb = draw(&VALUES, shape, ink, paper);
                fb.assert_readable();
                assert_points(&fb, ink);
            }
        }
    }

    #[test]
    fn a_changed_value_changes_the_picture() {
        let mut changed = VALUES;
        changed[2] = 25.0;
        for shape in SHAPES {
            assert!(draw(&VALUES, shape, On, Off) != draw(&changed, shape, On, Off));
        }
    }

    #[test]
    #[ignore = "known: the default point colour Rgb565::BLUE converts to Off, so an unstyled scatter chart is blank on an Off display"]
    fn default_colours_are_visible_on_an_off_display() {
        let chart = ScatterChart::<BinaryColor>::new();
        let mut fb = Fb::new(Off);
        let data: Series = series_of(&VALUES);
        chart
            .draw(&data, chart.config(), viewport(), &mut fb)
            .unwrap();
        fb.assert_readable();
    }
}

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{Chart, ChartConfig, GaugeChart, GaugeType, NeedleShape};
    use embedded_charts::data::{Point2D, StaticDataSeries};

    const R: i32 = 24;
    /// Middle of the viewport.
    const CENTRE: (i32, i32) = (64, 32);
    /// Gauge type with its first and last angle, in degrees clockwise from the
    /// right.
    const TYPES: [(GaugeType, i32, i32); 3] = [
        (GaugeType::Semicircle, -90, 90),
        (GaugeType::ThreeQuarter, -135, 135),
        (GaugeType::FullCircle, 0, 360),
    ];

    fn render(chart: &GaugeChart<BinaryColor>, value: f32, paper: BinaryColor) -> Fb {
        let mut data: StaticDataSeries<Point2D, 1> = StaticDataSeries::new();
        data.push(Point2D::new(0.0, value)).unwrap();
        let config = ChartConfig {
            background_color: Some(paper),
            ..ChartConfig::default()
        };
        let mut fb = Fb::new(paper);
        chart.draw(&data, &config, viewport(), &mut fb).unwrap();
        fb
    }

    /// The default zones cannot be removed, so a zone over the whole range is
    /// added on top of them to give the arc the data colour.
    fn draw(gauge: GaugeType, value: f32, ink: BinaryColor, paper: BinaryColor) -> Fb {
        let chart = GaugeChart::<BinaryColor>::builder()
            .gauge_type(gauge)
            .radius(R as u32)
            .needle_style(NeedleShape::Line, ink, 0.75, 1)
            .add_threshold_zone(0.0, 100.0, ink)
            .build()
            .unwrap();
        render(&chart, value, paper)
    }

    /// Pixel at `radius` from the centre.
    fn at(radius: i32, degrees: f32) -> (i32, i32) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        (
            CENTRE.0 + (radius as f32 * cos).round() as i32,
            CENTRE.1 + (radius as f32 * sin).round() as i32,
        )
    }

    /// The arc is `ink` over its whole length, two degrees in from its ends,
    /// at its middle and near both edges. One-pixel holes are allowed here; see
    /// `the_arc_has_no_holes`.
    #[track_caller]
    fn assert_arc(fb: &Fb, (from, to): (i32, i32), ink: BinaryColor) {
        for degrees in from + 2..=to - 2 {
            for radius in [R - 2, R, R + 1] {
                let (x, y) = at(radius, degrees as f32);
                assert!(
                    fb.near(x, y, 1, ink),
                    "gap in the arc at {degrees} degrees, radius {radius}{}",
                    fb.art()
                );
            }
        }
    }

    /// Needle of length 18 at `value`'s angle, seen between the hub and its tip.
    #[track_caller]
    fn assert_needle(fb: &Fb, (from, to): (i32, i32), value: f32, ink: BinaryColor) {
        let degrees = from as f32 + value / 100.0 * (to - from) as f32;
        for radius in 8..=16 {
            let (x, y) = at(radius, degrees);
            assert!(
                fb.near(x, y, 1, ink),
                "needle at radius {radius}{}",
                fb.art()
            );
        }
    }

    #[test]
    fn arc_and_needle_are_in_place() {
        for (gauge, from, to) in TYPES {
            for (ink, paper) in [(On, Off), (Off, On)] {
                let fb = draw(gauge, 25.0, ink, paper);
                fb.assert_readable();
                assert_arc(&fb, (from, to), ink);
                assert_needle(&fb, (from, to), 25.0, ink);
            }
        }
    }

    #[test]
    #[ignore = "known: the 8 pixel wide arc strokes leave one-pixel holes where segments meet"]
    fn the_arc_has_no_holes() {
        let fb = draw(GaugeType::Semicircle, 25.0, On, Off);
        // The right half, where the arc is: no Off pixel enclosed by On ones.
        for y in 1..H - 1 {
            for x in CENTRE.0 + 1..W - 1 {
                let neighbours = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
                if neighbours.iter().all(|&(x, y)| fb.get(x, y) == On) {
                    fb.assert_color(x, y, On);
                }
            }
        }
    }

    #[test]
    fn nothing_is_drawn_outside_the_sweep() {
        let fb = draw(GaugeType::Semicircle, 50.0, On, Off);
        // Left of the centre, clear of the hub and the arc's end caps.
        fb.assert_block((0, CENTRE.0 - 8), (0, H - 1), Off);
    }

    #[test]
    fn a_changed_value_moves_the_needle() {
        for (gauge, _, _) in TYPES {
            assert!(draw(gauge, 25.0, On, Off) != draw(gauge, 60.0, On, Off));
        }
    }

    #[test]
    #[ignore = "known: the default zone colour Rgb565::RED converts to Off and erases the arc from 70 to 100 % on an Off display"]
    fn the_default_arc_is_on_over_its_whole_length() {
        let chart = GaugeChart::<BinaryColor>::builder()
            .radius(R as u32)
            .build()
            .unwrap();
        let fb = render(&chart, 50.0, Off);
        assert_arc(&fb, (-90, 90), On);
    }

    #[test]
    #[ignore = "known: the default needle colour Rgb565::BLACK converts to Off, so the default gauge shows no value on an Off display"]
    fn the_default_needle_shows_the_value() {
        let chart = GaugeChart::<BinaryColor>::builder()
            .radius(R as u32)
            .build()
            .unwrap();
        assert!(render(&chart, 25.0, Off) != render(&chart, 60.0, Off));
    }
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked_data {
    use embedded_charts::chart::StackedData;
    use embedded_charts::data::{Point2D, StaticDataSeries};
    use embedded_graphics::pixelcolor::{BinaryColor, Rgb565};

    /// Stacked data holds `Rgb565` colours, converted when drawn.
    pub fn rgb(color: BinaryColor) -> Rgb565 {
        Rgb565::from(color)
    }

    pub fn data(layers: &[([f32; 4], BinaryColor)]) -> StackedData<Point2D, 256> {
        let mut data = StackedData::new();
        for (values, color) in layers {
            let mut series = StaticDataSeries::new();
            for (i, &y) in values.iter().enumerate() {
                series.push(Point2D::new(i as f32, y)).unwrap();
            }
            data.add_layer(series, "layer", rgb(*color)).unwrap();
        }
        data
    }
}

#[cfg(feature = "stacked-bars")]
mod stacked_bar {
    use super::stacked_data::data;
    use super::*;
    use embedded_charts::chart::{AnimatedStackedBarChart, Chart, ChartConfig};

    const LOWER: [f32; 4] = [10.0, 20.0, 5.0, 15.0];
    const UPPER: [f32; 4] = [10.0, 20.0, 5.0, 5.0];

    fn draw(layers: &[([f32; 4], BinaryColor)], paper: BinaryColor) -> Fb {
        let chart = AnimatedStackedBarChart::<BinaryColor>::builder()
            .spacing(2)
            .background_color(paper)
            .margins(margins())
            .build()
            .unwrap();
        let config = ChartConfig {
            background_color: Some(paper),
            margins: margins(),
            ..ChartConfig::default()
        };
        let mut fb = Fb::new(paper);
        chart
            .draw(&data(layers), &config, viewport(), &mut fb)
            .unwrap();
        fb
    }

    /// Bars are 28 columns wide, 2 apart, centred: the first starts at x 5.
    /// The plot is 56 rows high and the largest total is 40.
    const WIDTH: i32 = 28;

    fn columns(i: usize) -> (i32, i32) {
        let x0 = LEFT + 1 + i as i32 * (WIDTH + 2);
        (x0, x0 + WIDTH - 1)
    }

    fn top_of(value: f32) -> i32 {
        BOTTOM + 1 - (value / 40.0 * 55.0) as i32
    }

    #[test]
    fn columns_reach_their_totals() {
        for (ink, paper) in [(On, Off), (Off, On)] {
            let fb = draw(&[(LOWER, ink), (UPPER, ink)], paper);
            fb.assert_readable();
            for i in 0..4 {
                let top = top_of(LOWER[i] + UPPER[i]);
                fb.assert_block(columns(i), (top + 1, BOTTOM), ink);
                fb.assert_block(columns(i), (0, top - 2), paper);
                if i < 3 {
                    let x = columns(i).1 + 1;
                    fb.assert_block((x, x + 1), (0, H - 1), paper);
                }
            }
        }
    }

    #[test]
    fn layers_of_different_colours_meet_at_the_lower_value() {
        let fb = draw(&[(LOWER, On), (UPPER, Off)], Off);
        fb.assert_readable();
        for (i, &lower) in LOWER.iter().enumerate() {
            let top = top_of(lower);
            fb.assert_block(columns(i), (top + 1, BOTTOM), On);
            fb.assert_block(columns(i), (0, top - 2), Off);
        }
    }

    #[test]
    fn a_changed_value_changes_the_picture() {
        let mut changed = UPPER;
        changed[0] = 15.0;
        assert!(draw(&[(LOWER, On), (UPPER, On)], Off) != draw(&[(LOWER, On), (changed, On)], Off));
    }
}

#[cfg(feature = "stacked-lines")]
mod stacked_line {
    use super::stacked_data::data;
    use super::*;
    use embedded_charts::chart::{AnimatedStackedLineChart, Chart, ChartConfig};

    const LOWER: [f32; 4] = [10.0, 20.0, 5.0, 15.0];
    const UPPER: [f32; 4] = [10.0, 20.0, 5.0, 5.0];

    fn draw(layers: &[([f32; 4], BinaryColor)], paper: BinaryColor) -> Fb {
        let chart = AnimatedStackedLineChart::<BinaryColor>::builder()
            .background_color(paper)
            .margins(margins())
            .build()
            .unwrap();
        let config = ChartConfig {
            background_color: Some(paper),
            margins: margins(),
            ..ChartConfig::default()
        };
        let mut fb = Fb::new(paper);
        chart
            .draw(&data(layers), &config, viewport(), &mut fb)
            .unwrap();
        fb
    }

    /// Row of the top edge of the area whose values are `values`, in column `x`;
    /// the largest total is 40.
    fn edge(values: [f32; 4], x: i32) -> f32 {
        let at = |i: usize| {
            let px = LEFT as f32 + i as f32 / 3.0 * (RIGHT - LEFT) as f32;
            let py = BOTTOM as f32 - (values[i] / 40.0 * (BOTTOM - TOP) as f32);
            (px as i32 as f32, py)
        };
        let i = (0..3).find(|&i| x as f32 <= at(i + 1).0).unwrap_or(2);
        let ((x0, y0), (x1, y1)) = (at(i), at(i + 1));
        y0 + (x as f32 - x0) / (x1 - x0) * (y1 - y0)
    }

    fn total() -> [f32; 4] {
        std::array::from_fn(|i| LOWER[i] + UPPER[i])
    }

    #[test]
    fn the_area_is_filled_up_to_the_totals() {
        for (ink, paper) in [(On, Off), (Off, On)] {
            let fb = draw(&[(LOWER, ink), (UPPER, ink)], paper);
            fb.assert_readable();
            for x in LEFT..RIGHT {
                let top = edge(total(), x);
                // Two pixels of slack for the 2 pixel wide outline.
                fb.assert_block((x, x), (top.ceil() as i32 + 2, BOTTOM), ink);
                fb.assert_block((x, x), (0, top.floor() as i32 - 3), paper);
            }
        }
    }

    #[test]
    #[ignore = "known: the area fill leaves out the last column of the plot"]
    fn the_area_reaches_the_last_column() {
        let fb = draw(&[(LOWER, On), (UPPER, On)], Off);
        let top = edge(total(), RIGHT);
        fb.assert_block((RIGHT, RIGHT), (top.ceil() as i32 + 2, BOTTOM), On);
    }

    #[test]
    fn layers_of_different_colours_meet_at_the_lower_values() {
        let fb = draw(&[(LOWER, On), (UPPER, Off)], Off);
        fb.assert_readable();
        for x in LEFT..RIGHT {
            let top = edge(LOWER, x);
            // The upper layer's area ends on the lower layer's edge.
            fb.assert_block((x, x), (top.ceil() as i32 + 2, BOTTOM), On);
            fb.assert_block((x, x), (0, top.floor() as i32 - 3), Off);
        }
    }

    #[test]
    fn a_changed_value_changes_the_picture() {
        let mut changed = UPPER;
        changed[2] = 15.0;
        assert!(draw(&[(LOWER, On), (UPPER, On)], Off) != draw(&[(LOWER, On), (changed, On)], Off));
    }
}

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    const CELLS: [[f32; 4]; 2] = [[1.0, 0.0, 1.0, 0.0], [0.0, 1.0, 1.0, 0.0]];

    /// Value 1 is drawn `ink`, value 0 `paper`.
    fn draw(cells: [[f32; 4]; 2], ink: BinaryColor, paper: BinaryColor) -> Fb {
        let ramp = ColorRamp::<BinaryColor, 2>::from_colors(&[paper, ink]).unwrap();
        let chart = HeatmapChart::<BinaryColor, 2>::builder()
            .ramp(ramp)
            .value_range(0.0, 1.0)
            .cell_gap(1)
            .background(paper)
            .build()
            .unwrap();
        let mut fb = Fb::new(paper);
        chart
            .draw(&HeatmapData::from_rows(cells), viewport(), &mut fb)
            .unwrap();
        fb
    }

    #[test]
    fn every_cell_has_the_colour_of_its_value() {
        for (ink, paper) in [(On, Off), (Off, On)] {
            let fb = draw(CELLS, ink, paper);
            fb.assert_readable();
            // Cells of (128 - 3) / 4 = 31 by (64 - 1) / 2 = 31, one apart.
            for (row, values) in CELLS.iter().enumerate() {
                for (col, &v) in values.iter().enumerate() {
                    let (x, y) = (col as i32 * 32, row as i32 * 32);
                    let color = if v > 0.5 { ink } else { paper };
                    fb.assert_block((x, x + 30), (y, y + 30), color);
                }
            }
        }
    }

    #[test]
    fn a_changed_value_changes_the_picture() {
        let mut changed = CELLS;
        changed[1][3] = 1.0;
        assert!(draw(CELLS, On, Off) != draw(changed, On, Off));
    }
}

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    /// min, q1, median, q3, max
    type Stats = [[f32; 5]; 3];
    const STATS: Stats = [
        [10.0, 30.0, 50.0, 70.0, 90.0],
        [0.0, 20.0, 30.0, 60.0, 100.0],
        [20.0, 40.0, 60.0, 80.0, 90.0],
    ];

    /// The median takes the background colour, or it would not show in the box.
    fn draw(stats: Stats, ink: BinaryColor, paper: BinaryColor) -> Fb {
        let mut data = BoxPlotData::<3>::new();
        for [a, b, c, d, e] in stats {
            data.push(BoxPlotStats::new(a, b, c, d, e).unwrap())
                .unwrap();
        }
        let chart = BoxPlotChart::<BinaryColor>::builder()
            .box_color(ink)
            .whisker_color(ink)
            .median_color(paper)
            .background_color(paper)
            .margins(margins())
            .value_range(0.0, 100.0)
            .build()
            .unwrap();
        let mut fb = Fb::new(paper);
        chart.draw(&data, viewport(), &mut fb).unwrap();
        fb
    }

    #[test]
    fn whiskers_boxes_and_medians_are_in_place() {
        let y = |v: f32| BOTTOM - (v / 100.0 * 55.0).round() as i32;
        for (ink, paper) in [(On, Off), (Off, On)] {
            let fb = draw(STATS, ink, paper);
            fb.assert_readable();
            for (i, [min, q1, median, q3, max]) in STATS.into_iter().enumerate() {
                // Slots of 40 columns, box 24 wide, caps 5 wide.
                let cx = LEFT + 20 + i as i32 * 40;
                fb.assert_block((cx, cx), (y(max), y(q3)), ink);
                fb.assert_block((cx, cx), (y(q1), y(min)), ink);
                fb.assert_block((cx - 2, cx + 2), (y(max), y(max)), ink);
                fb.assert_block((cx - 2, cx + 2), (y(min), y(min)), ink);
                fb.assert_block((cx - 12, cx + 11), (y(q3), y(median) - 1), ink);
                fb.assert_block((cx - 12, cx + 11), (y(median), y(median)), paper);
                fb.assert_block((cx - 12, cx + 11), (y(median) + 1, y(q1)), ink);
                // Nothing beyond the whisker ends.
                if y(max) > 0 {
                    fb.assert_block((cx - 12, cx + 11), (0, y(max) - 1), paper);
                }
                fb.assert_block((cx - 12, cx + 11), (y(min) + 1, H - 1), paper);
            }
        }
    }

    #[test]
    fn a_changed_value_changes_the_picture() {
        for field in 0..5 {
            let mut changed = STATS;
            // Stays in order: every step of the first box is 20.
            changed[0][field] += 5.0;
            assert!(
                draw(STATS, On, Off) != draw(changed, On, Off),
                "field {field}"
            );
        }
    }

    #[test]
    #[ignore = "known: the default box and whisker colours CSS_STEEL_BLUE and BLACK convert to Off, so only the median shows on an Off display"]
    fn default_colours_are_visible_on_an_off_display() {
        let mut data = BoxPlotData::<1>::new();
        data.push(BoxPlotStats::new(10.0, 30.0, 50.0, 70.0, 90.0).unwrap())
            .unwrap();
        let chart = BoxPlotChart::<BinaryColor>::new();
        let mut fb = Fb::new(Off);
        chart.draw(&data, viewport(), &mut fb).unwrap();
        // The lower whisker, halfway between min and q1 with default margins.
        assert!(fb.near(64, 45, 1, On), "no whisker{}", fb.art());
    }
}

#[cfg(feature = "error-bars")]
mod error_bars {
    use super::*;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    use embedded_charts::data::{DataBounds, Point2D};

    const VALUES: [f32; 3] = [30.0, 60.0, 50.0];
    const ERROR: f32 = 20.0;

    fn data(values: [f32; 3]) -> ErrorBarData<3> {
        let mut data = ErrorBarData::new();
        for (i, y) in values.into_iter().enumerate() {
            data.push(ErrorPoint::new(
                Point2D::new(i as f32 + 1.0, y),
                ErrorValue::symmetric(ERROR),
            ))
            .unwrap();
        }
        data
    }

    /// The renderer has no background colour: the display is cleared to
    /// `paper` first.
    fn draw(values: [f32; 3], ink: BinaryColor, paper: BinaryColor) -> Fb {
        let renderer = ErrorBarRenderer::<BinaryColor>::builder()
            .color(ink)
            .cap_width(5)
            .margins(margins())
            .bounds(DataBounds {
                min_x: 0.0,
                max_x: 4.0,
                min_y: 0.0,
                max_y: 100.0,
            })
            .build();
        let mut fb = Fb::new(paper);
        renderer.draw(&data(values), viewport(), &mut fb).unwrap();
        fb
    }

    #[test]
    fn whiskers_and_caps_are_in_place() {
        let y = |v: f32| BOTTOM - (v / 100.0 * 55.0) as i32;
        for (ink, paper) in [(On, Off), (Off, On)] {
            let fb = draw(VALUES, ink, paper);
            fb.assert_readable();
            let mut expected = 0;
            for (i, v) in VALUES.into_iter().enumerate() {
                let x = LEFT + ((i as f32 + 1.0) / 4.0 * 119.0) as i32;
                let (top, bottom) = (y(v + ERROR), y(v - ERROR));
                fb.assert_block((x, x), (top, bottom), ink);
                fb.assert_block((x - 2, x + 2), (top, top), ink);
                fb.assert_block((x - 2, x + 2), (bottom, bottom), ink);
                // Stem plus the two caps' four other pixels each.
                expected += (bottom - top + 1) as usize + 8;
            }
            assert_eq!(fb.count(ink), expected, "stray pixels{}", fb.art());
        }
    }

    #[test]
    fn a_changed_value_changes_the_picture() {
        assert!(draw(VALUES, On, Off) != draw([30.0, 45.0, 50.0], On, Off));
    }

    #[test]
    #[ignore = "known: the default colour Rgb565::RED converts to Off, so unstyled error bars are blank on an Off display"]
    fn default_colours_are_visible_on_an_off_display() {
        let renderer = ErrorBarRenderer::<BinaryColor>::new();
        let mut fb = Fb::new(Off);
        renderer.draw(&data(VALUES), viewport(), &mut fb).unwrap();
        fb.assert_readable();
    }
}
