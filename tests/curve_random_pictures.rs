//! A few hundred random curve charts, compared pixel by pixel with a line
//! chart through the interpolated points.
//!
//! The reference for each case:
//!
//! 1. the data is interpolated with the public
//!    [`CurveInterpolator`](embedded_charts::math::interpolation::CurveInterpolator)
//!    and the configuration of the curve chart (a single point is taken as it
//!    is). With a NaN or infinite point, each run of finite points is
//!    interpolated on its own and open, with a NaN point between the runs;
//! 2. a `LineChart` with the same style, grid and axes draws those points into
//!    a target clipped to the viewport, without markers;
//! 3. the markers belong to the data points, not to the interpolated ones, so
//!    a second `LineChart` draws them alone: the data points with a gap after
//!    each, on hidden axes that hold the range of the interpolated points (or
//!    the range of the chart's own axis);
//! 4. the axes are drawn once more, as they lie on top of the markers.
//!
//! The style is adjusted as the curve chart does it: the line width is limited
//! to 1 to 10, the line is not smoothed again, and an area without a fill
//! colour takes the line colour.
//!
//! This is not a check of `LineChart`: the curve chart draws with the line
//! chart's drawing code (mapping, strokes, area fill, markers, grid and axes),
//! and the reference uses that code too, so a fault in it shows in both. The
//! interpolation itself is shared as well. What is checked is what
//! `CurveChart` adds: which points it draws, the settings it interpolates them
//! with, the range that scales them, where the markers go, the style it passes
//! on, the clipping to the viewport and its limits.
//!
//! The generator has a fixed seed, so every run draws the same charts; a
//! failure names the case, which holds all of its inputs.

#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        CurveChart, LineChart, LineChartStyle, MarkerShape, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries, DataSeries},
    error::{ChartError, ChartResult, DataError},
    grid::{GridSpacing, GridSystem},
    math::interpolation::{CurveInterpolator, InterpolationConfig, InterpolationType},
};
use embedded_graphics::{
    draw_target::DrawTargetExt, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

const SEED: u64 = 0x6375_7276_6531;
const CASES: u32 = 500;

/// Most points a curve chart draws from.
const CAPACITY: usize = 256;

/// How far the target reaches past the viewport, to catch stray pixels.
const BORDER: i32 = 16;

const LINE: Rgb565 = Rgb565::BLUE;
const FILL: Rgb565 = Rgb565::CYAN;
const MARKER: Rgb565 = Rgb565::RED;
const BACKGROUND: Rgb565 = Rgb565::WHITE;

type Series = StaticDataSeries<Point2D, CAPACITY>;

/// SplitMix64.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 to `n - 1`.
    fn below(&mut self, n: u32) -> u32 {
        (self.next() % u64::from(n)) as u32
    }

    fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.below((high - low + 1) as u32) as i32
    }

    /// True once in `n` times.
    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }

    fn real(&mut self, low: f32, high: f32) -> f32 {
        low + (self.below(1 << 24) as f32 / (1 << 24) as f32) * (high - low)
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len() as u32) as usize]
    }
}

#[derive(Debug, Clone, Copy)]
struct AxisCase {
    min: f32,
    max: f32,
    line: bool,
    ticks: bool,
    labels: bool,
    grid: bool,
}

impl AxisCase {
    /// A range around the data, inside it, or beside it.
    fn random(random: &mut Random, values: impl Iterator<Item = f32>) -> Self {
        let (low, high) = values
            .filter(|v| v.is_finite())
            .fold((0.0f32, 1.0f32), |(low, high), v| (low.min(v), high.max(v)));
        let span = high - low;
        let min = low + span * random.real(-0.5, 0.5);
        let max = min + span * random.real(0.1, 1.5);
        Self {
            min,
            max,
            line: !random.one_in(4),
            ticks: !random.one_in(3),
            labels: !random.one_in(3),
            grid: random.one_in(3),
        }
    }

    fn build(
        &self,
        orientation: AxisOrientation,
        position: AxisPosition,
    ) -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(self.min, self.max, orientation, position)
            .show_line(self.line)
            .show_ticks(self.ticks)
            .show_labels(self.labels)
            .show_grid(self.grid)
    }

    /// An axis that fixes the range and draws nothing.
    fn hidden(
        min: f32,
        max: f32,
        orientation: AxisOrientation,
        position: AxisPosition,
    ) -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(min, max, orientation, position)
            .show_line(false)
            .show_ticks(false)
            .show_labels(false)
            .show_grid(false)
    }
}

#[derive(Debug, Clone)]
struct Case {
    points: Vec<(f32, f32)>,
    kind: InterpolationType,
    subdivisions: u32,
    tension: f32,
    closed: bool,
    /// Whether the settings go through the builder, which limits them, or
    /// through `set_interpolation_config`.
    by_builder: bool,
    width: u32,
    /// Whether the style goes through `set_style`, which takes any width and
    /// an area without a fill colour.
    by_style: bool,
    fill: bool,
    /// Only with `by_style`: fill without a fill colour.
    fill_without_colour: bool,
    smooth: bool,
    markers: Option<(MarkerShape, u32, bool)>,
    background: bool,
    margins: Margins,
    /// Margins of the chart's own config, which `draw` must not use.
    stored_margins: Option<Margins>,
    grid: bool,
    x_axis: Option<AxisCase>,
    y_axis: Option<AxisCase>,
    viewport: Rectangle,
}

impl Case {
    fn random(random: &mut Random) -> Self {
        let count = match random.below(32) {
            0 | 1 => 0,
            2 | 3 => 1,
            4 | 5 => 2,
            // Around and past the capacity.
            6 | 7 => 8 + random.below(60),
            8 => 100 + random.below(157),
            _ => 3 + random.below(8),
        } as usize;

        let x_shape = random.below(6);
        let y_shape = random.below(6);
        let scale = 10f32.powi(random.between(-2, 3));
        let mut x = random.real(-50.0, 50.0) * scale;
        let constant = random.real(-50.0, 50.0) * scale;
        let mut points: Vec<(f32, f32)> = (0..count)
            .map(|_| {
                x = match x_shape {
                    // Unsorted.
                    0 => random.real(-50.0, 50.0) * scale,
                    // Repeated values.
                    1 => x + random.below(3) as f32 * scale,
                    // Backwards.
                    2 => x - random.real(0.1, 5.0) * scale,
                    _ => x + random.real(0.1, 5.0) * scale,
                };
                let y = match y_shape {
                    // All equal.
                    0 => constant,
                    // A few levels, so that neighbours are often equal.
                    1 => random.between(-2, 2) as f32 * scale,
                    // All negative.
                    2 => random.real(-50.0, -1.0) * scale,
                    _ => random.real(-50.0, 50.0) * scale,
                };
                (x, y)
            })
            .collect();
        // A ring that repeats its first point.
        if count > 2 && random.one_in(8) {
            points[count - 1] = points[0];
        }
        // Gaps, now and then all of them.
        if count > 0 && random.one_in(16) {
            let bad = random.pick(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY]);
            let all = random.one_in(4);
            let at = random.below(count as u32) as usize;
            for (i, point) in points.iter_mut().enumerate() {
                if all || i == at {
                    if random.one_in(2) {
                        point.0 = bad;
                    } else {
                        point.1 = bad;
                    }
                }
            }
        }

        let kind = random.pick(&[
            InterpolationType::Linear,
            InterpolationType::CubicSpline,
            InterpolationType::CatmullRom,
            InterpolationType::Bezier,
        ]);
        let by_builder = !random.one_in(4);
        let subdivisions = if by_builder {
            random.pick(&[0, 2, 3, 4, 5, 5, 8, 8, 8, 13, 32, 100])
        } else {
            random.pick(&[0, 0, 1, 1, 1, 4, 4, 8, 8, 40, 255, 256, u32::MAX])
        };
        let tension = random.pick(&[0.0, 0.2, 0.5, 0.8, 1.0, -1.0, 3.0, f32::NAN]);

        let by_style = random.one_in(4);
        let width = if by_style {
            random.pick(&[0, 1, 4, 10, 11, 25])
        } else {
            random.pick(&[0, 1, 1, 2, 3, 6, 10, 20])
        };
        let fill = random.one_in(3);

        let markers = random.one_in(3).then(|| {
            (
                random.pick(&[
                    MarkerShape::Circle,
                    MarkerShape::Square,
                    MarkerShape::Diamond,
                    MarkerShape::Triangle,
                ]),
                random.below(12),
                !random.one_in(6),
            )
        });

        let margins = |random: &mut Random| match random.below(4) {
            0 => Margins::all(0),
            1 => Margins::default(),
            _ => Margins::new(
                random.below(20),
                random.below(20),
                random.below(20),
                random.below(30),
            ),
        };
        let passed_margins = margins(random);
        let stored_margins = random.one_in(4).then(|| margins(random));

        let axis = |random: &mut Random, values: &mut dyn Iterator<Item = f32>| {
            random.one_in(4).then(|| AxisCase::random(random, values))
        };
        let x_axis = axis(random, &mut points.iter().map(|p| p.0));
        let y_axis = axis(random, &mut points.iter().map(|p| p.1));

        let size = if random.one_in(6) {
            Size::new(random.below(8), random.below(8))
        } else {
            Size::new(8 + random.below(120), 8 + random.below(90))
        };
        let top_left = if random.one_in(3) {
            Point::zero()
        } else {
            Point::new(random.between(-200, 200), random.between(-200, 200))
        };

        Self {
            points,
            kind,
            subdivisions,
            tension,
            closed: random.one_in(3),
            by_builder,
            width,
            by_style,
            fill,
            fill_without_colour: by_style && fill && random.one_in(2),
            smooth: by_style && random.one_in(2),
            markers,
            background: random.one_in(3),
            margins: passed_margins,
            stored_margins,
            grid: random.one_in(4),
            x_axis,
            y_axis,
            viewport: Rectangle::new(top_left, size),
        }
    }

    fn series(&self) -> Series {
        let mut series = Series::new();
        for &(x, y) in &self.points {
            series.push(Point2D::new(x, y)).unwrap();
        }
        series
    }

    /// The settings the curve chart has, after the builder's limits.
    fn interpolation(&self) -> InterpolationConfig {
        let (subdivisions, tension) = if self.by_builder {
            (self.subdivisions.clamp(2, 32), self.tension.clamp(0.0, 1.0))
        } else {
            (self.subdivisions, self.tension)
        };
        InterpolationConfig::new(self.kind)
            .with_subdivisions(subdivisions)
            .with_tension(tension)
            .with_closed(self.closed)
    }

    fn marker_style(&self) -> Option<MarkerStyle<Rgb565>> {
        self.markers.map(|(shape, size, visible)| MarkerStyle {
            shape,
            size,
            color: MARKER,
            visible,
        })
    }

    fn grid_system(&self) -> Option<GridSystem<Rgb565>> {
        self.grid.then(|| {
            GridSystem::builder()
                .horizontal_linear(GridSpacing::Pixels(9))
                .vertical_linear(GridSpacing::DataUnits(1.0))
                .build()
        })
    }

    fn x_axis(&self) -> Option<LinearAxis<f32, Rgb565>> {
        self.x_axis
            .map(|a| a.build(AxisOrientation::Horizontal, AxisPosition::Bottom))
    }

    fn y_axis(&self) -> Option<LinearAxis<f32, Rgb565>> {
        self.y_axis
            .map(|a| a.build(AxisOrientation::Vertical, AxisPosition::Left))
    }

    /// The config passed to `draw`.
    fn config(&self) -> ChartConfig<Rgb565> {
        ChartConfig {
            margins: self.margins,
            background_color: self.background.then_some(BACKGROUND),
            ..ChartConfig::default()
        }
    }

    fn curve(&self) -> CurveChart<Rgb565> {
        let mut builder = CurveChart::<Rgb565>::builder().line_color(LINE);
        if self.by_builder {
            builder = builder
                .interpolation_type(self.kind)
                .subdivisions(self.subdivisions)
                .tension(self.tension)
                .closed(self.closed);
        }
        if !self.by_style {
            builder = builder.line_width(self.width);
            if self.fill {
                builder = builder.fill_area(FILL);
            }
        }
        if let Some(marker) = self.marker_style() {
            builder = builder.with_markers(marker);
        }
        if let Some(margins) = self.stored_margins {
            builder = builder.margins(margins);
        }
        if let Some(grid) = self.grid_system() {
            builder = builder.with_grid(grid);
        }
        if let Some(axis) = self.x_axis() {
            builder = builder.with_x_axis(axis);
        }
        if let Some(axis) = self.y_axis() {
            builder = builder.with_y_axis(axis);
        }
        let mut chart = builder.build().unwrap();
        if !self.by_builder {
            chart.set_interpolation_config(self.interpolation());
        }
        if self.by_style {
            let mut style = chart.style().clone();
            style.line_width = self.width;
            style.fill_area = self.fill;
            style.fill_color = (self.fill && !self.fill_without_colour).then_some(FILL);
            style.smooth = self.smooth;
            chart.set_style(style);
        }
        chart
    }

    /// The style the reference line chart has, without markers.
    fn line_style(&self) -> LineChartStyle<Rgb565> {
        LineChartStyle {
            line_color: LINE,
            line_width: self.width.clamp(1, 10),
            fill_area: self.fill,
            fill_color: Some(if self.fill_without_colour { LINE } else { FILL }),
            ..LineChartStyle::default()
        }
    }

    /// The curve of points with gaps: see the file header.
    fn gapped_curve(&self) -> ChartResult<Series> {
        let config = self.interpolation();
        // The limit counts every point, as if all of them were finite.
        let n = self.points.len();
        let ring = self.closed && !(n > 2 && self.points[0] == self.points[n - 1]);
        let segments = n - 1 + usize::from(ring);
        let steps = config.subdivisions.max(1) as usize;
        if segments.saturating_mul(steps).saturating_add(1) > CAPACITY {
            return Err(ChartError::MemoryFull);
        }
        let mut curve = Series::new();
        let open = config.with_closed(false);
        for (i, run) in self.points.split(|p| !is_finite(p)).enumerate() {
            let run: Vec<Point2D> = run.iter().map(|&(x, y)| Point2D::new(x, y)).collect();
            if i > 0 {
                curve.push(Point2D::new(f32::NAN, f32::NAN)).unwrap();
            }
            let points = match run.len() {
                0 | 1 => run,
                _ => CurveInterpolator::interpolate(&run, &open)?.to_vec(),
            };
            for point in points {
                curve.push(point).unwrap();
            }
        }
        Ok(curve)
    }

    /// The reference picture: see the file header.
    fn reference(&self, frame: &mut Frame) -> ChartResult<()> {
        if self.points.is_empty() {
            return Err(ChartError::InsufficientData);
        }
        let data = self.series();
        let curve = if self.points.len() == 1 {
            data.clone()
        } else if !self.points.iter().all(is_finite) {
            self.gapped_curve()?
        } else {
            // Past 512 points the interpolator fails; past 256 the chart.
            let points = CurveInterpolator::interpolate(data.as_slice(), &self.interpolation())?;
            let mut curve = Series::new();
            for &point in &points {
                curve.push(point).map_err(|_| ChartError::MemoryFull)?;
            }
            curve
        };

        let config = self.config();
        let mut line = LineChart::<Rgb565>::builder();
        if let Some(grid) = self.grid_system() {
            line = line.with_grid(grid);
        }
        if let Some(axis) = self.x_axis() {
            line = line.with_x_axis(axis);
        }
        if let Some(axis) = self.y_axis() {
            line = line.with_y_axis(axis);
        }
        let mut line = line.build().unwrap();
        let mut style = self.line_style();
        // A single point with a marker gets no dot. A marker without a size
        // says so and draws nothing.
        if self.points.len() == 1 && self.marker_style().is_some_and(|m| m.visible) {
            style.markers = Some(MarkerStyle {
                shape: MarkerShape::Square,
                size: 0,
                color: LINE,
                visible: true,
            });
        }
        line.set_style(style);
        let target = &mut frame.clipped(&self.viewport);
        line.draw(&curve, &config, self.viewport, target)?;

        let plot = config.margins.apply_to(self.viewport);
        let Some(marker) = self.marker_style() else {
            return Ok(());
        };
        if plot.is_zero_sized() {
            return Ok(());
        }

        // The markers alone.
        let range = |axis: Option<AxisCase>, value: fn(&Point2D) -> f32| match axis {
            Some(axis) => (axis.min, axis.max),
            None => curve
                .as_slice()
                .iter()
                .filter(|p| p.x.is_finite() && p.y.is_finite())
                .map(value)
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), v| {
                    (low.min(v), high.max(v))
                }),
        };
        let (x_min, x_max) = range(self.x_axis, |p| p.x);
        let (y_min, y_max) = range(self.y_axis, |p| p.y);
        let markers = LineChart::<Rgb565>::builder()
            .with_markers(marker)
            .with_x_axis(AxisCase::hidden(
                x_min,
                x_max,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ))
            .with_y_axis(AxisCase::hidden(
                y_min,
                y_max,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            ))
            .build()
            .unwrap();
        let mut alone = Series::new();
        for &point in data.as_slice() {
            // A chart with more points than this has been refused already.
            alone.push(point).unwrap();
            if alone.len() < CAPACITY {
                alone.push(Point2D::new(f32::NAN, f32::NAN)).unwrap();
            }
        }
        let mut transparent = config.clone();
        transparent.background_color = None;
        markers.draw(&alone, &transparent, self.viewport, target)?;

        // The axes again, on top of the markers.
        if let Some(axis) = self.x_axis() {
            axis.draw_axis_only(plot, target)?;
        }
        if let Some(axis) = self.y_axis() {
            axis.draw_axis_only(plot, target)?;
        }
        Ok(())
    }
}

fn is_finite(point: &(f32, f32)) -> bool {
    point.0.is_finite() && point.1.is_finite()
}

/// A display somewhat larger than the viewport.
#[derive(PartialEq)]
struct Frame {
    area: Rectangle,
    /// The first pixel drawn off the display.
    off: Option<Point>,
    pixels: Vec<Option<Rgb565>>,
}

impl Frame {
    fn around(viewport: Rectangle) -> Self {
        let area = Rectangle::new(
            viewport.top_left - Point::new(BORDER, BORDER),
            viewport.size + Size::new_equal(2 * BORDER as u32),
        );
        Self {
            area,
            off: None,
            pixels: vec![None; (area.size.width * area.size.height) as usize],
        }
    }

    fn index(&self, at: Point) -> Option<usize> {
        let offset = at - self.area.top_left;
        self.area
            .contains(at)
            .then(|| offset.y as usize * self.area.size.width as usize + offset.x as usize)
    }

    /// Every drawn pixel on the display.
    fn drawn(&self) -> impl Iterator<Item = (Point, Rgb565)> + '_ {
        let width = self.area.size.width as usize;
        self.pixels.iter().enumerate().filter_map(move |(i, c)| {
            let at = Point::new((i % width) as i32, (i / width) as i32);
            c.map(|c| (self.area.top_left + at, c))
        })
    }

    /// The first pixel that differs from `other`.
    fn difference(&self, other: &Frame) -> Option<(Point, Option<Rgb565>, Option<Rgb565>)> {
        let width = self.area.size.width as usize;
        let i = (0..self.pixels.len()).find(|&i| self.pixels[i] != other.pixels[i])?;
        let at = Point::new((i % width) as i32, (i / width) as i32);
        Some((self.area.top_left + at, self.pixels[i], other.pixels[i]))
    }
}

impl Dimensions for Frame {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(at, colour) in pixels {
            match self.index(at) {
                Some(i) => self.pixels[i] = Some(colour),
                None => {
                    self.off.get_or_insert(at);
                }
            }
        }
        Ok(())
    }

    // Row by row: a background a pixel at a time is slow in a debug build.
    fn fill_solid(&mut self, area: &Rectangle, colour: Rgb565) -> Result<(), Self::Error> {
        let on = area.intersection(&self.area);
        if on != *area && !area.is_zero_sized() {
            self.off.get_or_insert(area.top_left);
        }
        if let Some(first) = self.index(on.top_left) {
            let stride = self.area.size.width as usize;
            for row in 0..on.size.height as usize {
                let from = first + row * stride;
                self.pixels[from..from + on.size.width as usize].fill(Some(colour));
            }
        }
        Ok(())
    }
}

/// How often each kind of case was met, to see that the generator reaches them.
#[derive(Debug, Default)]
struct Seen {
    drawn: u32,
    empty: u32,
    single: u32,
    pair: u32,
    too_long: u32,
    long: u32,
    no_finite: u32,
    closed: u32,
    filled: u32,
    markers: u32,
    axes: u32,
    plain: u32,
    tiny: u32,
}

#[test]
fn random_curves_look_like_lines_through_their_interpolated_points() {
    let mut random = Random(SEED);
    let mut seen = Seen::default();
    for number in 0..CASES {
        let case = Case::random(&mut random);
        let chart = case.curve();
        let data = case.series();
        let config = case.config();

        let draw = |frame: &mut Frame| chart.draw(&data, &config, case.viewport, frame);
        let mut frame = Frame::around(case.viewport);
        let result = draw(&mut frame);
        let mut expected = Frame::around(case.viewport);
        let expected_result = case.reference(&mut expected);

        assert_eq!(result, expected_result, "case {number}: {case:?}");
        assert_eq!(
            frame.off, None,
            "case {number}: drawn off the display: {case:?}"
        );
        if let Some((at, _)) = frame.drawn().find(|&(at, _)| !case.viewport.contains(at)) {
            panic!("case {number}: {at:?} is outside the viewport: {case:?}");
        }
        if let Some((at, got, wanted)) = frame.difference(&expected) {
            panic!("case {number}: pixel {at:?} is {got:?}, not {wanted:?}: {case:?}");
        }

        // A second draw of the same chart gives the same frame.
        let mut again = Frame::around(case.viewport);
        assert_eq!(draw(&mut again), result, "case {number}: {case:?}");
        assert!(again == frame, "case {number}: two draws differ: {case:?}");

        match result {
            Ok(()) => {
                seen.drawn += u32::from(frame.drawn().next().is_some());
                seen.single += u32::from(case.points.len() == 1);
                seen.pair += u32::from(case.points.len() == 2);
                seen.long += u32::from(case.points.len() > 32);
                seen.closed += u32::from(case.closed && case.points.len() > 2);
                seen.filled += u32::from(case.fill);
                seen.markers += u32::from(case.markers.is_some_and(|m| m.2));
                seen.axes += u32::from(case.x_axis.is_some() || case.y_axis.is_some());
                seen.plain += u32::from(
                    case.x_axis.is_none()
                        && case.y_axis.is_none()
                        && !case.grid
                        && !case.fill
                        && case.markers.is_none(),
                );
                seen.tiny +=
                    u32::from(case.viewport.size.width < 8 && case.viewport.size.height < 8);
            }
            Err(error) => {
                assert!(
                    frame.drawn().next().is_none(),
                    "case {number}: {error:?}, but something is drawn: {case:?}"
                );
                match error {
                    ChartError::InsufficientData => seen.empty += 1,
                    ChartError::MemoryFull => seen.too_long += 1,
                    ChartError::DataError(DataError::InsufficientData) => seen.no_finite += 1,
                    other => panic!("case {number}: {other:?}: {case:?}"),
                }
            }
        }
    }
    // The generator still reaches every kind of case.
    assert!(
        seen.drawn > 300
            && seen.empty > 10
            && seen.single > 10
            && seen.pair > 10
            && seen.too_long > 20
            && seen.long > 5
            && seen.no_finite > 0
            && seen.closed > 60
            && seen.filled > 80
            && seen.markers > 80
            && seen.axes > 100
            && seen.plain > 50
            && seen.tiny > 30,
        "{seen:?}"
    );
}

/// A curve chart draws nothing in a viewport that reaches beyond +-2^20, which
/// is no display, and does not panic there.
#[test]
fn a_curve_in_a_viewport_far_outside_any_display_draws_nothing() {
    const LIMIT: i32 = 1 << 20;
    let mut random = Random(SEED ^ 1);
    for number in 0..100 {
        let mut case = Case::random(&mut random);
        case.points = vec![(0.0, 1.0), (1.0, 3.0), (2.0, 2.0)];
        case.subdivisions = 8;
        let far = random.pick(&[i32::MIN, -LIMIT - 1, LIMIT, i32::MAX - 100]);
        let near = random.between(-100, 100);
        let top_left = if random.one_in(2) {
            Point::new(far, near)
        } else {
            Point::new(near, far)
        };
        case.viewport = Rectangle::new(top_left, Size::new(64, 48));

        // A display at the origin: there is none that holds such a viewport.
        let mut frame = Frame::around(Rectangle::new(Point::zero(), Size::new(64, 48)));
        let result = case
            .curve()
            .draw(&case.series(), &case.config(), case.viewport, &mut frame);
        assert_eq!(result, Ok(()), "case {number}: {case:?}");
        assert!(
            frame.off.is_none() && frame.drawn().next().is_none(),
            "case {number}: something is drawn: {case:?}"
        );
    }
}
