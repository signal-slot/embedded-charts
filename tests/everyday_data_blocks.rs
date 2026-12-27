//! Heatmaps, box plots, gauges, error bars, anti-aliased lines, axes and Unix
//! time must show everyday sensor data in the right place with every maths
//! backend.
//!
//! This continues `everyday_data.rs`. Each case draws through the public API,
//! reads the result back from the draw target and compares it with positions,
//! cells and colours computed here in `f64`. Positions may differ by one pixel
//! unless a comment names a documented rounding that allows more.
//!
//! Unix time in `f32`: between 2^30 and 2^31 (2004 to 2038) an `f32` holds
//! multiples of 128 s only, so a sample passed as raw Unix time is moved by up
//! to 64 s before the chart sees it. A user can expect the chart to draw the
//! rounded times correctly, and no better. Subtract the start time first (in
//! integers) and pass seconds since the start: that is exact up to 2^24 s.
// Which helpers are used depends on the chart features.
#![allow(dead_code, unused_imports)]

use embedded_charts::chart::traits::Margins;
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIZE: Size = Size::new(320, 240);

const A: Rgb565 = Rgb565::new(1, 2, 3);
const B: Rgb565 = Rgb565::new(4, 5, 6);
const C: Rgb565 = Rgb565::new(7, 8, 9);
const D: Rgb565 = Rgb565::new(10, 11, 12);
const E: Rgb565 = Rgb565::new(13, 14, 15);

/// A frame buffer that also keeps the rectangles filled in one colour.
struct Canvas {
    pixels: Vec<Option<Rgb565>>,
    fills: Vec<(Rectangle, Rgb565)>,
}

impl Canvas {
    fn new() -> Self {
        Self {
            pixels: vec![None; (SIZE.width * SIZE.height) as usize],
            fills: Vec::new(),
        }
    }

    fn at(&self, x: i32, y: i32) -> Option<Rgb565> {
        if x < 0 || y < 0 || x >= SIZE.width as i32 || y >= SIZE.height as i32 {
            return None;
        }
        self.pixels[(y * SIZE.width as i32 + x) as usize]
    }

    /// All pixels that show `color`.
    fn pixels_of(&self, color: Rgb565) -> Vec<Point> {
        Rectangle::new(Point::zero(), SIZE)
            .points()
            .filter(|p| self.at(p.x, p.y) == Some(color))
            .collect()
    }

    /// The filled rectangles of `color`, in drawing order, as
    /// `[left, top, right, bottom]` pixels.
    fn fills_of(&self, color: Rgb565) -> Vec<[f64; 4]> {
        self.fills
            .iter()
            .filter(|f| f.1 == color)
            .map(|(r, _)| {
                let last = r.bottom_right().expect("empty fill");
                [r.top_left.x, r.top_left.y, last.x, last.y].map(f64::from)
            })
            .collect()
    }

    fn put(&mut self, p: Point, color: Rgb565) {
        if Rectangle::new(Point::zero(), SIZE).contains(p) {
            self.pixels[(p.y * SIZE.width as i32 + p.x) as usize] = Some(color);
        }
    }
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        SIZE
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            self.put(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fills.push((*area, color));
        for p in area.points() {
            self.put(p, color);
        }
        Ok(())
    }
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), SIZE)
}

/// The plot area: the screen without its margins.
#[derive(Clone, Copy)]
struct Plot {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

impl Plot {
    const fn with_margin(margin: u32) -> Self {
        Self {
            left: margin as f64,
            top: margin as f64,
            width: (SIZE.width - 2 * margin) as f64,
            height: (SIZE.height - 2 * margin) as f64,
        }
    }

    /// Exact column of `v`: the ends of `range` are the first and last pixel.
    fn x(&self, v: f64, (lo, hi): (f64, f64)) -> f64 {
        self.left + (v - lo) / (hi - lo) * (self.width - 1.0)
    }

    /// Exact row of `v`, the highest value on top.
    fn y(&self, v: f64, (lo, hi): (f64, f64)) -> f64 {
        self.top + self.height - 1.0 - (v - lo) / (hi - lo) * (self.height - 1.0)
    }
}

/// The default margins of 10 px.
const PLOT: Plot = Plot::with_margin(10);

fn range(values: impl IntoIterator<Item = f64>) -> (f64, f64) {
    values
        .into_iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        })
}

#[track_caller]
fn assert_within(what: &str, drawn: &[f64], exact: &[f64], tol: f64) {
    assert_eq!(drawn.len(), exact.len(), "{what}: number of positions");
    for (i, (d, e)) in drawn.iter().zip(exact).enumerate() {
        assert!(
            (d - e).abs() <= tol,
            "{what} [{i}]: drawn {d}, exact {e:.3} (all drawn {drawn:?}, exact {exact:.1?})"
        );
    }
}

fn series<const N: usize>(data: &[(f64, f64)]) -> StaticDataSeries<Point2D, N> {
    let mut series = StaticDataSeries::new();
    for &(x, y) in data {
        series.push(Point2D::new(x as f32, y as f32)).unwrap();
    }
    series
}

fn hourly(values: &[f64]) -> Vec<(f64, f64)> {
    values
        .iter()
        .enumerate()
        .map(|(i, &v)| (i as f64, v))
        .collect()
}

const TEMPERATURE: [f64; 9] = [19.4, 19.1, 19.8, 20.7, 21.9, 22.4, 21.6, 20.5, 19.9];
const PRESSURE: [f64; 9] = [
    1008.2, 1009.0, 1010.6, 1012.9, 1013.25, 1014.8, 1017.1, 1016.0, 1014.4,
];
const BATTERY: [f64; 9] = [4.2, 4.08, 3.97, 3.88, 3.79, 3.71, 3.55, 3.31, 3.0];
const CO2: [f64; 9] = [
    420.0, 455.0, 610.0, 980.0, 1450.0, 2000.0, 1320.0, 760.0, 400.0,
];

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    const RAMP: [Rgb565; 5] = [A, B, C, D, E];

    /// Six columns by four rows, row by row. A cell is a whole number of
    /// pixels (`HeatmapChart::cell_size` rounds down), so the grid is computed
    /// from that whole cell size.
    fn check(values: [[f64; 6]; 4], fixed: Option<(f64, f64)>, gap: u32) {
        let mut data = HeatmapData::<6, 4>::new();
        for (row, cells) in values.iter().enumerate() {
            for (col, &v) in cells.iter().enumerate() {
                data.set(col, row, v as f32).unwrap();
            }
        }
        let mut builder = HeatmapChart::<Rgb565, 5>::builder()
            .ramp(ColorRamp::from_colors(&RAMP).unwrap())
            .cell_gap(gap)
            .margins(Margins::all(10));
        if let Some((lo, hi)) = fixed {
            builder = builder.value_range(lo as f32, hi as f32);
        }
        let mut canvas = Canvas::new();
        builder
            .build()
            .unwrap()
            .draw(&data, viewport(), &mut canvas)
            .unwrap();

        let (lo, hi) = fixed.unwrap_or_else(|| range(values.iter().flatten().copied()));
        let gap = f64::from(gap);
        let width = ((PLOT.width - 5.0 * gap) / 6.0).floor();
        let height = ((PLOT.height - 3.0 * gap) / 4.0).floor();
        assert_eq!(canvas.fills.len(), 24, "number of cells");
        for (i, (cell, color)) in canvas.fills.iter().enumerate() {
            let (row, col) = (i / 6, i % 6);
            let left = PLOT.left + col as f64 * (width + gap);
            let top = PLOT.top + row as f64 * (height + gap);
            let last = cell.bottom_right().unwrap();
            assert_within(
                &format!("cell ({col}, {row})"),
                &[cell.top_left.x, cell.top_left.y, last.x, last.y].map(f64::from),
                &[left, top, left + width - 1.0, top + height - 1.0],
                1.0,
            );
            // Each of the five colours starts a quarter of the range later.
            let step = (values[row][col] - lo) / (hi - lo) * 4.0;
            assert!(
                step == 0.0 || step == 4.0 || (step - step.round()).abs() > 1e-3,
                "the data must not lie between two colours"
            );
            assert_eq!(
                *color, RAMP[step as usize],
                "cell ({col}, {row}), value {}",
                values[row][col]
            );
        }
    }

    #[test]
    fn temperatures_over_their_own_range() {
        check(
            [
                [18.0, 18.3, 19.2, 20.4, 21.3, 22.0],
                [18.6, 19.4, 20.2, 21.1, 21.7, 19.7],
                [20.6, 18.9, 19.9, 20.9, 18.2, 21.9],
                [21.4, 20.8, 19.6, 18.7, 20.1, 19.1],
            ],
            None,
            0,
        );
    }

    #[test]
    fn pressure_over_a_fixed_range_with_gaps() {
        check(
            [
                [991.0, 996.5, 1001.2, 1006.0, 1009.1, 1013.25],
                [1014.8, 1018.0, 1021.5, 1027.0, 1029.0, 1030.0],
                [990.0, 1011.0, 1022.0, 999.0, 1019.0, 1003.0],
                [1013.0, 1012.0, 1008.0, 1024.0, 995.0, 1015.0],
            ],
            Some((990.0, 1030.0)),
            2,
        );
    }

    #[test]
    fn battery_voltage_over_a_fixed_range() {
        check(
            [
                [4.2, 4.15, 4.07, 3.99, 3.93, 3.86],
                [3.83, 3.77, 3.72, 3.68, 3.64, 3.57],
                [3.52, 3.47, 3.41, 3.35, 3.27, 3.19],
                [3.15, 3.11, 3.08, 3.05, 3.02, 3.0],
            ],
            Some((3.0, 4.2)),
            1,
        );
    }

    #[test]
    fn co2_over_a_fixed_range() {
        check(
            [
                [400.0, 450.0, 520.0, 700.0, 790.0, 815.0],
                [900.0, 1100.0, 1185.0, 1215.0, 1400.0, 1590.0],
                [1610.0, 1800.0, 1950.0, 2000.0, 1300.0, 950.0],
                [650.0, 850.0, 1250.0, 1650.0, 500.0, 420.0],
            ],
            Some((400.0, 2000.0)),
            4,
        );
    }
}

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    const CATEGORIES: usize = 5;

    /// The quartile by linear interpolation between closest ranks, as the
    /// module documents it.
    fn quantile(sorted: &[f64], p: f64) -> f64 {
        let pos = p * (sorted.len() - 1) as f64;
        let i = pos as usize;
        let next = sorted[(i + 1).min(sorted.len() - 1)];
        sorted[i] + (next - sorted[i]) * (pos - i as f64)
    }

    /// Five categories of nine samples: `base` shifted by a multiple of
    /// `shift`.
    fn check(base: [f64; 9], shift: f64, fixed: Option<(f64, f64)>) {
        let mut data = BoxPlotData::<CATEGORIES>::new();
        let mut exact = Vec::new();
        for i in 0..CATEGORIES {
            let offset = shift * [0.0, 2.0, 1.0, 4.0, 3.0][i];
            let mut samples = base.map(|v| v + offset);
            let mut single = samples.map(|v| v as f32);
            data.push(BoxPlotStats::from_samples(&mut single).unwrap())
                .unwrap();
            samples.sort_by(f64::total_cmp);
            exact.push([0.0, 0.25, 0.5, 0.75, 1.0].map(|p| quantile(&samples, p)));
        }
        let mut builder = BoxPlotChart::<Rgb565>::builder()
            .box_color(A)
            .median_color(B)
            .whisker_color(C);
        if let Some((lo, hi)) = fixed {
            builder = builder.value_range(lo as f32, hi as f32);
        }
        let mut canvas = Canvas::new();
        builder
            .build()
            .unwrap()
            .draw(&data, viewport(), &mut canvas)
            .unwrap();

        let values = fixed.unwrap_or_else(|| range(exact.iter().flatten().copied()));
        let (boxes, medians, lines) = (canvas.fills_of(A), canvas.fills_of(B), canvas.fills_of(C));
        assert_eq!(boxes.len(), CATEGORIES, "boxes");
        assert_eq!(medians.len(), CATEGORIES, "medians");
        // Upper whisker, lower whisker, upper cap and lower cap.
        assert_eq!(lines.len(), 4 * CATEGORIES, "whiskers and caps");

        let slot = PLOT.width / CATEGORIES as f64;
        // The default box is 0.6 of its slot, the default cap 5 px wide.
        let half = 0.6 * slot / 2.0;
        for (i, stats) in exact.iter().enumerate() {
            let [min, q1, median, q3, max] = stats.map(|v| PLOT.y(v, values));
            let x = PLOT.left + (i as f64 + 0.5) * slot;
            let check = |what: &str, drawn: [f64; 4], exact: [f64; 4]| {
                assert_within(&format!("category {i}, {what}"), &drawn, &exact, 1.0);
            };
            check("box", boxes[i], [x - half, q3, x + half - 1.0, q1]);
            check(
                "median",
                medians[i],
                [x - half, median, x + half - 1.0, median],
            );
            // A whisker ends next to the box.
            check("upper whisker", lines[4 * i], [x, max, x, q3 - 1.0]);
            check("lower whisker", lines[4 * i + 1], [x, q1 + 1.0, x, min]);
            check("upper cap", lines[4 * i + 2], [x - 2.0, max, x + 2.0, max]);
            check("lower cap", lines[4 * i + 3], [x - 2.0, min, x + 2.0, min]);
        }
    }

    #[test]
    fn temperatures() {
        check(TEMPERATURE, 0.4, None);
    }

    #[test]
    fn pressure() {
        check(PRESSURE, 1.5, None);
    }

    #[test]
    fn battery_voltage_over_a_fixed_range() {
        check(BATTERY, -0.02, Some((2.8, 4.4)));
    }

    #[test]
    fn co2() {
        check(CO2, 75.0, None);
    }
}

#[cfg(feature = "error-bars")]
mod error_bars {
    use super::*;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    use embedded_charts::data::DataBounds;

    const POINTS: usize = 9;

    fn data(values: &[(f64, f64)], error: (f64, f64), x_error: f64) -> ErrorBarData<POINTS> {
        let mut data = ErrorBarData::new();
        for &(x, y) in values {
            let mut e = ErrorValue::asymmetric(error.0 as f32, error.1 as f32);
            if x_error > 0.0 {
                e = e.with_x(x_error as f32);
            }
            data.push(ErrorPoint::new(Point2D::new(x as f32, y as f32), e))
                .unwrap();
        }
        data
    }

    /// Compare the whiskers and caps (5 px by default) with their exact places.
    fn check_bars(
        canvas: &Canvas,
        plot: Plot,
        (xs, ys): ((f64, f64), (f64, f64)),
        values: &[(f64, f64)],
        (minus, plus): (f64, f64),
        x_error: f64,
    ) {
        let drawn = canvas.fills_of(A);
        let per_point = if x_error > 0.0 { 6 } else { 3 };
        assert_eq!(drawn.len(), per_point * values.len(), "whiskers and caps");
        for (i, (&(x, y), bar)) in values.iter().zip(drawn.chunks(per_point)).enumerate() {
            let (cx, cy) = (plot.x(x, xs), plot.y(y, ys));
            let (top, bottom) = (plot.y(y + plus, ys), plot.y(y - minus, ys));
            let mut exact = vec![
                [cx, top, cx, bottom],
                [cx - 2.0, top, cx + 2.0, top],
                [cx - 2.0, bottom, cx + 2.0, bottom],
            ];
            if x_error > 0.0 {
                let (l, r) = (plot.x(x - x_error, xs), plot.x(x + x_error, xs));
                exact.extend([
                    [l, cy, r, cy],
                    [l, cy - 2.0, l, cy + 2.0],
                    [r, cy - 2.0, r, cy + 2.0],
                ]);
            }
            for (part, (d, e)) in bar.iter().zip(&exact).enumerate() {
                assert_within(&format!("point {i}, part {part}"), d, e, 1.0);
            }
        }
    }

    /// Bounds taken from the data and its errors.
    fn check_alone(values: &[f64], error: (f64, f64), x_error: f64) {
        let values = hourly(values);
        let mut canvas = Canvas::new();
        ErrorBarRenderer::<Rgb565>::builder()
            .color(A)
            .build()
            .draw(&data(&values, error, x_error), viewport(), &mut canvas)
            .unwrap();
        let xs = range(values.iter().flat_map(|p| [p.0 - x_error, p.0 + x_error]));
        let ys = range(values.iter().flat_map(|p| [p.1 - error.0, p.1 + error.1]));
        check_bars(&canvas, PLOT, (xs, ys), &values, error, x_error);
    }

    #[test]
    fn temperatures() {
        check_alone(&TEMPERATURE, (0.5, 0.5), 0.0);
    }

    #[test]
    fn pressure_with_time_uncertainty() {
        check_alone(&PRESSURE, (1.0, 1.0), 0.25);
    }

    #[test]
    fn battery_voltage_with_unequal_errors() {
        check_alone(&BATTERY, (0.05, 0.1), 0.0);
    }

    #[test]
    fn co2() {
        check_alone(&CO2, (50.0, 80.0), 0.0);
    }

    /// The documented use: on top of a line chart that has the same bounds.
    #[cfg(feature = "line")]
    #[test]
    fn co2_over_a_line_chart() {
        use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
        use embedded_charts::chart::{traits::*, LineChart, MarkerShape, MarkerStyle};

        let values = hourly(&CO2);
        let (xs, ys) = ((0.0, 8.0), (0.0, 2500.0));
        let x_axis = LinearAxis::new(0.0, 8.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
            .show_line(false)
            .show_ticks(false)
            .show_labels(false);
        let y_axis = LinearAxis::new(0.0, 2500.0, AxisOrientation::Vertical, AxisPosition::Left)
            .show_line(false)
            .show_ticks(false)
            .show_labels(false);
        let chart = LineChart::builder()
            .line_color(B)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Square,
                size: 1,
                color: C,
                visible: true,
            })
            .with_x_axis(x_axis)
            .with_y_axis(y_axis)
            .build()
            .unwrap();
        let mut canvas = Canvas::new();
        chart
            .draw(
                &series::<256>(&values),
                &ChartConfig::default(),
                viewport(),
                &mut canvas,
            )
            .unwrap();
        let markers = canvas.fills_of(C);
        ErrorBarRenderer::<Rgb565>::builder()
            .color(A)
            .bounds(DataBounds {
                min_x: 0.0,
                max_x: 8.0,
                min_y: 0.0,
                max_y: 2500.0,
            })
            .build()
            .draw(&data(&values, (100.0, 100.0), 0.0), viewport(), &mut canvas)
            .unwrap();

        check_bars(&canvas, PLOT, (xs, ys), &values, (100.0, 100.0), 0.0);
        let whiskers: Vec<_> = canvas.fills_of(A).iter().step_by(3).map(|r| r[0]).collect();
        let marker_columns: Vec<_> = markers.iter().map(|r| r[0]).collect();
        assert_eq!(whiskers, marker_columns, "bars do not sit on the markers");
    }
}

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{traits::*, GaugeChart, GaugeType, NeedleShape};

    /// The middle of the screen.
    const CENTRE: (f64, f64) = (160.0, 120.0);
    /// The default arc radius.
    const RADIUS: f64 = 80.0;

    /// Angles of the two ends, in degrees clockwise from "3 o'clock" (screen
    /// coordinates), as `value_to_angle` of each gauge type defines them.
    fn sweep(gauge: GaugeType) -> (f64, f64) {
        match gauge {
            GaugeType::Semicircle => (-90.0, 90.0),
            GaugeType::ThreeQuarter => (-135.0, 135.0),
            GaugeType::FullCircle => (0.0, 360.0),
            GaugeType::Custom {
                start_angle,
                end_angle,
            } => (f64::from(start_angle), f64::from(end_angle)),
        }
    }

    fn angle(gauge: GaugeType, value: f64, (min, max): (f64, f64)) -> f64 {
        let (start, end) = sweep(gauge);
        (start + (value - min) / (max - min) * (end - start)).to_radians()
    }

    fn draw(chart: &GaugeChart<Rgb565>, value: f64) -> Canvas {
        let mut canvas = Canvas::new();
        chart
            .draw(
                &series::<1>(&[(0.0, value)]),
                &ChartConfig::default(),
                viewport(),
                &mut canvas,
            )
            .unwrap();
        canvas
    }

    /// The far end of a one pixel needle of 60 px.
    fn check_needle(gauge: GaugeType, limits: (f64, f64), values: &[f64]) {
        let chart = GaugeChart::builder()
            .gauge_type(gauge)
            .value_range(limits.0 as f32, limits.1 as f32)
            .clear_threshold_zones()
            .needle_style(NeedleShape::Line, A, 0.75, 1)
            .build()
            .unwrap();
        for &value in values {
            let tip = draw(&chart, value)
                .pixels_of(A)
                .into_iter()
                .map(|p| (f64::from(p.x), f64::from(p.y)))
                .max_by(|a, b| {
                    let d = |p: &(f64, f64)| (p.0 - CENTRE.0).hypot(p.1 - CENTRE.1);
                    d(a).total_cmp(&d(b))
                })
                .expect("no needle");
            let (sin, cos) = angle(gauge, value, limits).sin_cos();
            assert_within(
                &format!("needle tip at {value}"),
                &[tip.0, tip.1],
                &[CENTRE.0 + 60.0 * cos, CENTRE.1 + 60.0 * sin],
                1.0,
            );
        }
    }

    #[test]
    fn temperature_needle() {
        check_needle(
            GaugeType::Semicircle,
            (-10.0, 50.0),
            &[-10.0, 18.5, 20.0, 21.7, 50.0],
        );
    }

    #[test]
    fn pressure_needle() {
        check_needle(
            GaugeType::ThreeQuarter,
            (950.0, 1050.0),
            &[960.0, 1008.2, 1013.25, 1031.0],
        );
    }

    #[test]
    fn battery_needle() {
        check_needle(
            GaugeType::Custom {
                start_angle: 135.0,
                end_angle: 405.0,
            },
            (3.0, 4.2),
            &[3.0, 3.31, 3.7, 4.08, 4.2],
        );
    }

    #[test]
    fn co2_needle() {
        check_needle(
            GaugeType::FullCircle,
            (400.0, 2000.0),
            &[420.0, 760.0, 980.0, 1450.0, 1900.0],
        );
    }

    /// Each zone has its colour in its middle and up to 1.5 px from its ends:
    /// 1 px for the arc, whose chords end on whole pixels, and half a pixel for
    /// rounding the place looked at to a pixel.
    fn check_zones(gauge: GaugeType, limits: (f64, f64), borders: [f64; 4]) {
        let zones = [A, B, C];
        let mut builder = GaugeChart::builder()
            .gauge_type(gauge)
            .value_range(limits.0 as f32, limits.1 as f32)
            .clear_threshold_zones();
        for (i, &color) in zones.iter().enumerate() {
            builder = builder.add_threshold_zone(borders[i] as f32, borders[i + 1] as f32, color);
        }
        let canvas = draw(&builder.build().unwrap(), limits.0);
        for (i, &color) in zones.iter().enumerate() {
            let start = angle(gauge, borders[i], limits);
            let end = angle(gauge, borders[i + 1], limits);
            let inside = 1.5 / RADIUS;
            for at in [start + inside, (start + end) / 2.0, end - inside] {
                let x = (CENTRE.0 + RADIUS * at.cos()).round() as i32;
                let y = (CENTRE.1 + RADIUS * at.sin()).round() as i32;
                assert_eq!(
                    canvas.at(x, y),
                    Some(color),
                    "zone {i} at {:.1} degrees, pixel ({x}, {y})",
                    at.to_degrees()
                );
            }
        }
    }

    #[test]
    fn temperature_zones() {
        check_zones(
            GaugeType::Semicircle,
            (-10.0, 50.0),
            [-10.0, 18.0, 24.0, 50.0],
        );
    }

    #[test]
    fn co2_zones() {
        check_zones(
            GaugeType::ThreeQuarter,
            (400.0, 2000.0),
            [400.0, 1000.0, 1500.0, 2000.0],
        );
    }
}

#[cfg(all(feature = "line", feature = "anti-aliasing"))]
mod anti_aliased_line {
    use super::*;
    use embedded_charts::chart::{traits::*, LineChart};

    /// Distance from `p` to the segment `a`-`b`.
    fn distance(p: (f64, f64), (a, b): ((f64, f64), (f64, f64))) -> f64 {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (a.0 + t * dx - p.0).hypot(a.1 + t * dy - p.1)
    }

    /// White on black: the green channel is the coverage of a pixel.
    ///
    /// A 1 px anti-aliased line covers the pixels whose centre is less than
    /// 1 px from it, so no lit pixel may be farther away than that, and every
    /// place on the line needs a pixel with a quarter of the colour or more
    /// within 1 px.
    fn check(values: &[f64]) {
        let values = hourly(values);
        let chart = LineChart::builder()
            .line_color(Rgb565::WHITE)
            .line_width(1)
            .anti_alias(Rgb565::BLACK)
            .build()
            .unwrap();
        let mut canvas = Canvas::new();
        chart
            .draw(
                &series::<256>(&values),
                &ChartConfig::default(),
                viewport(),
                &mut canvas,
            )
            .unwrap();

        let xs = range(values.iter().map(|p| p.0));
        let ys = range(values.iter().map(|p| p.1));
        let exact: Vec<_> = values
            .iter()
            .map(|p| (PLOT.x(p.0, xs), PLOT.y(p.1, ys)))
            .collect();
        let lit: Vec<(f64, f64, u8)> = Rectangle::new(Point::zero(), SIZE)
            .points()
            .filter_map(|p| {
                let green = canvas.at(p.x, p.y)?.g();
                (green > 0).then_some((f64::from(p.x), f64::from(p.y), green))
            })
            .collect();

        for &(x, y, _) in &lit {
            let nearest = exact
                .windows(2)
                .map(|s| distance((x, y), (s[0], s[1])))
                .fold(f64::INFINITY, f64::min);
            assert!(
                nearest <= 1.0 + 0.01,
                "pixel ({x}, {y}) is {nearest:.2} px from the line"
            );
        }
        for segment in exact.windows(2) {
            let (a, b) = (segment[0], segment[1]);
            let steps = ((b.0 - a.0).hypot(b.1 - a.1) * 2.0).ceil() as u32;
            for step in 0..=steps {
                let t = f64::from(step) / f64::from(steps);
                let (x, y) = (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
                assert!(
                    lit.iter()
                        .any(|&(px, py, g)| g >= 16 && (px - x).hypot(py - y) <= 1.0),
                    "the line is missing at ({x:.1}, {y:.1})"
                );
            }
        }
    }

    #[test]
    fn temperatures() {
        check(&TEMPERATURE);
    }

    #[test]
    fn pressure() {
        check(&PRESSURE);
    }

    #[test]
    fn battery_voltage() {
        check(&BATTERY);
    }

    #[test]
    fn co2() {
        check(&CO2);
    }
}

/// Line charts with an x and a y axis, and Unix time on x.
#[cfg(feature = "line")]
mod axes {
    use super::*;
    use embedded_charts::axes::{
        style::{AxisStyle, TickStyle},
        AxisOrientation, AxisPosition, LinearAxis,
    };
    use embedded_charts::chart::{traits::*, LineChart, MarkerShape, MarkerStyle};
    use embedded_charts::style::LineStyle;
    use embedded_graphics::{
        mono_font::{ascii::FONT_6X10, MonoTextStyle},
        text::{Alignment, Text},
    };

    const MARK: Rgb565 = A;
    const LINE: Rgb565 = B;
    const AXIS: Rgb565 = C;
    const TICK: Rgb565 = D;

    /// Room for the labels.
    const MARGIN: u32 = 40;
    const INNER: Plot = Plot::with_margin(MARGIN);
    /// The default distance from the axis to the anchor of a label.
    const LABEL_OFFSET: f64 = 8.0;

    /// Which parts of the axes to draw.
    #[derive(Clone, Copy, PartialEq)]
    enum Show {
        LinesAndTicks,
        Labels,
    }

    fn axis(
        (min, max): (f64, f64),
        orientation: AxisOrientation,
        position: AxisPosition,
        show: Show,
    ) -> LinearAxis<f32, Rgb565> {
        let style = AxisStyle::new()
            .with_axis_line(LineStyle::solid(AXIS))
            .with_major_ticks(TickStyle::new(TICK, 5));
        LinearAxis::new(min as f32, max as f32, orientation, position)
            .with_style(style)
            .show_line(show == Show::LinesAndTicks)
            .show_ticks(show == Show::LinesAndTicks)
            .show_labels(show == Show::Labels)
    }

    fn draw(data: &[(f64, f64)], xs: (f64, f64), ys: (f64, f64), show: Show) -> Canvas {
        let chart = LineChart::builder()
            .line_color(LINE)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Square,
                size: 1,
                color: MARK,
                visible: true,
            })
            .with_x_axis(axis(
                xs,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
                show,
            ))
            .with_y_axis(axis(
                ys,
                AxisOrientation::Vertical,
                AxisPosition::Left,
                show,
            ))
            .build()
            .unwrap();
        let config = ChartConfig {
            margins: Margins::all(MARGIN),
            ..ChartConfig::default()
        };
        let mut canvas = Canvas::new();
        chart
            .draw(&series::<256>(data), &config, viewport(), &mut canvas)
            .unwrap();
        canvas
    }

    /// The multiples within `lo..=hi` of the smallest step of the form 1, 2 or
    /// 5 times a power of ten that needs no more than five ticks' four gaps.
    fn ticks((lo, hi): (f64, f64)) -> Vec<f64> {
        let rough = (hi - lo) / 4.0;
        let decade = 10f64.powf(rough.log10().floor());
        let step = decade
            * [1.0, 2.0, 5.0, 10.0]
                .into_iter()
                .find(|m| m * decade >= rough * (1.0 - 1e-9))
                .unwrap();
        let first = (lo / step - 1e-9).ceil() as i64;
        let last = (hi / step + 1e-9).floor() as i64;
        (first..=last).map(|i| i as f64 * step).collect()
    }

    /// The data points, the two axis lines and the tick marks.
    fn check_positions(data: &[(f64, f64)], xs: (f64, f64), ys: (f64, f64)) {
        let canvas = draw(data, xs, ys, Show::LinesAndTicks);

        let markers = canvas.fills_of(MARK);
        assert_eq!(markers.len(), data.len(), "markers");
        for (i, (marker, &(x, y))) in markers.iter().zip(data).enumerate() {
            assert_within(
                &format!("marker {i}"),
                &marker[..2],
                &[INNER.x(x, xs), INNER.y(y, ys)],
                1.0,
            );
        }

        // The axis lines run along the left and the bottom edge of the plot.
        let bottom = INNER.top + INNER.height - 1.0;
        let axis = canvas.pixels_of(AXIS);
        let middle = (SIZE.width as i32 / 2, SIZE.height as i32 / 2);
        let row: Vec<_> = axis
            .iter()
            .filter(|p| p.x == middle.0)
            .map(|p| f64::from(p.y))
            .collect();
        assert_within("x axis line", &row, &[bottom], 1.0);
        let column: Vec<_> = axis
            .iter()
            .filter(|p| p.y == middle.1)
            .map(|p| f64::from(p.x))
            .collect();
        assert_within("y axis line", &column, &[INNER.left], 1.0);

        // Three pixels outside the plot only the tick marks are left.
        let marks = canvas.pixels_of(TICK);
        let mut columns: Vec<_> = marks
            .iter()
            .filter(|p| p.y == bottom as i32 + 3)
            .map(|p| f64::from(p.x))
            .collect();
        columns.sort_by(f64::total_cmp);
        let exact: Vec<_> = ticks(xs).iter().map(|&t| INNER.x(t, xs)).collect();
        assert_within("x ticks", &columns, &exact, 1.0);

        let mut rows: Vec<_> = marks
            .iter()
            .filter(|p| p.x == INNER.left as i32 - 3)
            .map(|p| f64::from(p.y))
            .collect();
        // Lowest value first.
        rows.sort_by(|a, b| b.total_cmp(a));
        let exact: Vec<_> = ticks(ys).iter().map(|&t| INNER.y(t, ys)).collect();
        assert_within("y ticks", &rows, &exact, 1.0);
    }

    /// Every tick has its label, and nothing else is written. A label is
    /// centred on its anchor: below the tick on x, left of it on y.
    fn check_labels(
        data: &[(f64, f64)],
        xs: (f64, f64),
        ys: (f64, f64),
        (x_text, y_text): (&[&str], &[&str]),
    ) {
        let canvas = draw(data, xs, ys, Show::Labels);
        let bottom = INNER.top + INNER.height - 1.0;
        let mut labels = Vec::new();
        assert_eq!(ticks(xs).len(), x_text.len(), "x ticks of the test");
        assert_eq!(ticks(ys).len(), y_text.len(), "y ticks of the test");
        for (&t, &text) in ticks(xs).iter().zip(x_text) {
            labels.push((text, INNER.x(t, xs), bottom + LABEL_OFFSET));
        }
        for (&t, &text) in ticks(ys).iter().zip(y_text) {
            labels.push((text, INNER.left - LABEL_OFFSET, INNER.y(t, ys)));
        }

        let written = canvas.pixels_of(Rgb565::BLACK);
        let mut explained = 0;
        for (texts, x, y) in labels {
            // "a|b" allows either text.
            let glyphs = texts.split('|').find_map(|text| {
                let mut expected = Canvas::new();
                Text::with_alignment(
                    text,
                    Point::new(x.round() as i32, y.round() as i32),
                    MonoTextStyle::new(&FONT_6X10, Rgb565::BLACK),
                    Alignment::Center,
                )
                .draw(&mut expected)
                .unwrap();
                let glyphs = expected.pixels_of(Rgb565::BLACK);
                let area = expected_area(&glyphs);
                let found = (-1..=1).any(|dx| {
                    (-1..=1).any(|dy| {
                        let shift = Point::new(dx, dy);
                        let moved = Rectangle::new(area.top_left + shift, area.size);
                        moved
                            .points()
                            .all(|p| written.contains(&p) == glyphs.contains(&(p - shift)))
                    })
                });
                found.then_some(glyphs.len())
            });
            assert!(
                glyphs.is_some(),
                "label {texts:?} is not at ({x:.1}, {y:.1})"
            );
            explained += glyphs.unwrap_or(0);
        }
        assert_eq!(written.len(), explained, "more text than the labels");
    }

    fn expected_area(pixels: &[Point]) -> Rectangle {
        let min = |f: fn(&Point) -> i32| pixels.iter().map(f).min().unwrap();
        let max = |f: fn(&Point) -> i32| pixels.iter().map(f).max().unwrap();
        Rectangle::with_corners(
            Point::new(min(|p| p.x), min(|p| p.y)),
            Point::new(max(|p| p.x), max(|p| p.y)),
        )
    }

    fn every_third_hour(values: &[f64]) -> Vec<(f64, f64)> {
        values
            .iter()
            .enumerate()
            .map(|(i, &v)| (i as f64 * 3.0, v))
            .collect()
    }

    const DAY: (f64, f64) = (0.0, 24.0);

    #[test]
    fn temperatures() {
        let data = every_third_hour(&TEMPERATURE);
        check_positions(&data, DAY, (15.0, 27.0));
        check_labels(
            &data,
            DAY,
            (15.0, 27.0),
            (&["0", "10", "20"], &["15", "20", "25"]),
        );
    }

    #[test]
    fn pressure() {
        let data = every_third_hour(&PRESSURE);
        check_positions(&data, DAY, (980.0, 1040.0));
        check_labels(
            &data,
            DAY,
            (980.0, 1040.0),
            (&["0", "10", "20"], &["980", "1000", "1020", "1040"]),
        );
    }

    #[test]
    #[cfg_attr(
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math",
            feature = "integer-math"
        )),
        ignore = "known fault: without a math backend feature the tick step is inexact, ticks are lost or moved"
    )]
    fn co2() {
        let data = every_third_hour(&CO2);
        check_positions(&data, DAY, (400.0, 2000.0));
        check_labels(
            &data,
            DAY,
            (400.0, 2000.0),
            (&["0", "10", "20"], &["500", "1000", "1500", "2000"]),
        );
    }

    /// The points and axis lines are right; only ticks and labels fail.
    #[test]
    fn battery_voltage_points_and_axis_lines() {
        let data = every_third_hour(&BATTERY);
        let ys = (3.0, 4.2);
        let canvas = draw(&data, DAY, ys, Show::LinesAndTicks);
        let markers = canvas.fills_of(MARK);
        assert_eq!(markers.len(), data.len());
        for (marker, &(x, y)) in markers.iter().zip(&data) {
            assert_within(
                "marker",
                &marker[..2],
                &[INNER.x(x, DAY), INNER.y(y, ys)],
                1.0,
            );
        }
        assert!(!canvas.pixels_of(AXIS).is_empty());
    }

    #[test]
    #[ignore = "known fault: a tick step below 1 loses its decade, 3.0..4.2 V gets no y ticks"]
    fn battery_voltage_ticks() {
        check_positions(&every_third_hour(&BATTERY), DAY, (3.0, 4.2));
    }

    #[test]
    #[ignore = "known fault: 3.0..4.2 V gets no y labels, and f32 labels drop the fraction"]
    fn battery_voltage_labels() {
        check_labels(
            &every_third_hour(&BATTERY),
            DAY,
            (3.0, 4.2),
            (&["0", "10", "20"], &["3.0", "3.5", "4.0"]),
        );
    }

    #[test]
    #[ignore = "known fault: y labels of 3 or more characters are written across the y axis"]
    fn y_labels_stay_left_of_the_y_axis() {
        let data = every_third_hour(&PRESSURE);
        let canvas = draw(&data, DAY, (980.0, 1040.0), Show::Labels);
        let bottom = (INNER.top + INNER.height) as i32;
        let rightmost = canvas
            .pixels_of(Rgb565::BLACK)
            .into_iter()
            .filter(|p| p.y < bottom - 1)
            .map(|p| p.x)
            .max()
            .unwrap();
        assert!(
            f64::from(rightmost) < INNER.left,
            "a y label reaches column {rightmost}, the axis is at {}",
            INNER.left
        );
    }

    /// 2026-01-01 00:00:37 UTC: not a multiple of 128.
    const START: u64 = 1_767_225_637;

    /// What an `f32` holds of a Unix time.
    fn held(t: u64) -> f64 {
        f64::from(t as f32)
    }

    /// `(seconds since START, value)`, the values repeating.
    fn samples(step: u64, count: u64) -> Vec<(u64, f64)> {
        (0..count)
            .map(|i| (i * step, CO2[i as usize % CO2.len()]))
            .collect()
    }

    fn marker_columns(data: &[(f64, f64)]) -> Vec<f64> {
        let chart = LineChart::builder()
            .line_color(LINE)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Square,
                size: 1,
                color: MARK,
                visible: true,
            })
            .build()
            .unwrap();
        let mut canvas = Canvas::new();
        chart
            .draw(
                &series::<256>(data),
                &ChartConfig::default(),
                viewport(),
                &mut canvas,
            )
            .unwrap();
        canvas.fills_of(MARK).iter().map(|r| r[0]).collect()
    }

    /// The working way: subtract the start in integers, then plot seconds.
    #[test]
    fn time_since_the_start_is_exact() {
        for (step, count) in [(10, 200), (60, 61), (900, 97), (3600, 169)] {
            let samples = samples(step, count);
            let data: Vec<_> = samples.iter().map(|&(t, v)| (t as f64, v)).collect();
            let span = (0.0, (step * (count - 1)) as f64);
            let exact: Vec<_> = data.iter().map(|p| PLOT.x(p.0, span)).collect();
            assert_within(
                &format!("time since start, step {step} s"),
                &marker_columns(&data),
                &exact,
                1.0,
            );
        }
    }

    /// Raw Unix time: the chart draws the rounded times, so compared with the
    /// true times a column is off by 1 px plus what 128 s are on this axis (the
    /// sample and the start of the axis are each moved by up to 64 s).
    #[test]
    fn raw_unix_time_is_drawn_as_f32_holds_it() {
        // Ten seconds for half an hour, a minute for an hour, a quarter of an
        // hour for a day and an hour for a week.
        for (step, count) in [(10, 181), (60, 61), (900, 97), (3600, 169)] {
            let samples = samples(step, count);
            let data: Vec<_> = samples
                .iter()
                .map(|&(t, v)| ((START + t) as f64, v))
                .collect();
            let drawn = marker_columns(&data);
            let span = (step * (count - 1)) as f64;

            let ends = (held(START), held(START + span as u64));
            let rounded: Vec<_> = samples
                .iter()
                .map(|&(t, _)| PLOT.x(held(START + t), ends))
                .collect();
            assert_within(
                &format!("rounded times, step {step} s"),
                &drawn,
                &rounded,
                1.0,
            );

            let exact: Vec<_> = samples
                .iter()
                .map(|&(t, _)| PLOT.x(t as f64, (0.0, span)))
                .collect();
            // The end of the axis is rounded too, which changes its length.
            let bound = 1.0 + 2.0 * 128.0 / (span - 128.0) * (PLOT.width - 1.0);
            assert_within(&format!("true times, step {step} s"), &drawn, &exact, bound);
        }
    }

    /// What the rounding looks like: ten-second samples share their places.
    #[test]
    fn raw_unix_times_10_s_apart_collapse() {
        let times: Vec<_> = (0..181).map(|i| (START + i * 10) as f32).collect();
        let mut distinct = times.clone();
        distinct.dedup();
        assert_eq!(distinct.len(), 15, "half an hour has 15 places only");
        for (i, &t) in times.iter().enumerate() {
            assert!((f64::from(t) - (START + i as u64 * 10) as f64).abs() <= 64.0);
        }
    }

    #[test]
    #[cfg_attr(
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math",
            feature = "integer-math"
        )),
        ignore = "known fault: without a math backend feature the tick step is inexact, ticks are lost or moved"
    )]
    fn an_hour_since_the_start_on_the_x_axis() {
        let data: Vec<_> = (0..=12)
            .map(|i| (f64::from(i) * 300.0, CO2[i as usize % CO2.len()]))
            .collect();
        let (xs, ys) = ((0.0, 3600.0), (400.0, 2000.0));
        check_positions(&data, xs, ys);
        check_labels(
            &data,
            xs,
            ys,
            (
                &["0", "1000", "2000", "3000"],
                &["500", "1000", "1500", "2000"],
            ),
        );
    }

    /// A day of raw Unix time on the x axis. Points and ticks are within 1 px:
    /// 128 s are less than half a pixel here. A label shows an `f32`, not the
    /// round number of its tick: up to 128 s (one step) from it.
    #[test]
    #[cfg_attr(
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math",
            feature = "integer-math"
        )),
        ignore = "known fault: without a math backend feature the tick step is inexact, ticks are lost or moved"
    )]
    fn a_day_of_unix_time_on_the_x_axis() {
        let data: Vec<_> = (0..=8)
            .map(|i| (held(START + i * 10_800), TEMPERATURE[i as usize]))
            .collect();
        let xs = (held(START), held(START + 86_400));
        let ys = (15.0, 27.0);
        check_positions(&data, xs, ys);
        assert_eq!(ticks(xs), [1_767_250_000.0, 1_767_300_000.0]);
        // The multiples of 128 within 128 s of the two ticks.
        check_labels(
            &data,
            xs,
            ys,
            (
                &["1767249920|1767250048", "1767299968|1767300096"],
                &["15", "20", "25"],
            ),
        );
    }
}
