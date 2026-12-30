//! Thousands of random stacked bar and stacked line charts, compared pixel by
//! pixel with what the rustdoc of `src/chart/stacked.rs` says they show.
//!
//! The generator has a fixed seed, so every run draws the same charts; a
//! failure prints the seed, the case number, all settings and the first wrong
//! pixel. Each chart is drawn on a display that holds everything, and on a small
//! one that clips and has to show the same pixels.
//!
//! The reference gives each pixel the set of colours that the documentation
//! allows there. In most places that is one colour. It is larger only where the
//! documentation leaves the pixel open. Values are small integers times a power
//! of two, so the running totals of the reference are exact. The charts do their
//! own arithmetic in `f32` and integers, so nothing here depends on the math
//! backend and no case is gated on one.
//!
//! # The rule for a pixel
//!
//! A layer that lowers the total takes nothing from the layers beneath it. So a
//! place in the plot belongs to the first layer, from the bottom, whose running
//! total is higher than that place, and to the background if there is none.
//!
//! # What the documentation leaves open, and what is accepted
//!
//! - How a total between two pixel rows is rounded: both rows are accepted. A
//!   total that falls on a row has to be there. Many charts have a scale on
//!   which every total does.
//! - Which way a `Percentage` bar width that is no whole number is rounded, and
//!   on which side the odd pixel goes when the bars are centred.
//! - The edge of a sloping layer and the ends and joints of its outline: a pixel
//!   may have the colour of any total that comes within half the line width and
//!   1 px of it (2 px sideways where a point lies between two columns). Level
//!   stretches have no such tolerance beside the width of the outline.
//!
//! # Readings of the documentation that the reference relies on
//!
//! - Bars that all fit are centred as a group; others start at the left edge,
//!   which the documentation says of `Auto` only.
//! - The points of a line chart are evenly spaced, the first in the first
//!   column of the plot and the last in the last one. (The charts do not look at
//!   the x values, which is not documented; here x always grows evenly.)
//! - A line chart has the value 0 in the last row of the plot and the largest
//!   total in the first row. A layer includes the row of its total, except that
//!   without an outline that row is left open.
//!
//! # What the generator avoids
//!
//! - A line chart with one point: nothing says what it shows. (It is empty.)
//! - Layers of different lengths, which `draw` refuses, percentages outside 0.0
//!   to 1.0, `show_grid`, and viewports far beyond any display. Other tests
//!   cover those.
//!
//! # Where the charts differ from their documentation
//!
//! - "The top of the plot is the largest running total", but the tallest bar
//!   leaves the first row of the plot empty. One bar of value 1 in a plot of
//!   1x1 px draws nothing. As this concerns every bar chart, the test accepts
//!   both heights, but one chart must use the same one throughout.
//! - Where a layer goes from above the layer beneath to below it between two
//!   points, its area also covers a triangle above both. The smallest input is
//!   layers `[0, 2]` and `[2, -2]` in a plot of 3x3 px, line width 0: the middle
//!   of the first row has the colour of the second layer, though its total there
//!   is 1 of 2. The generator removes such crossings; those in the other
//!   direction are drawn as documented and stay in.
//!
//! Not documented, but surprising: an outline of 2 px or more is not clipped to
//! the viewport (see also `tests/chart_viewport_containment.rs`). Two points of
//! value 1 with a line width of 2 and no margins draw the row above it. The
//! generator gives such charts margins that hold the outline.
#![cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        AnimatedStackedBarChart, AnimatedStackedLineChart, StackedBarWidth, StackedData,
    },
    data::{Point2D, StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

const SEED: u64 = 0x73_7461_636b;
const CASES: u64 = 3000;

/// The display that clips.
const SMALL: Rectangle = Rectangle::new(Point::zero(), Size::new(64, 48));

// ---------------------------------------------------------------- displays

struct Display {
    area: Rectangle,
    /// `None` is a pixel that was not drawn.
    pixels: Vec<Option<Rgb565>>,
    /// Whether to panic when something is drawn beside the display.
    strict: bool,
}

impl Display {
    fn new(area: Rectangle, strict: bool) -> Self {
        let pixels = vec![None; (area.size.width * area.size.height) as usize];
        Self {
            area,
            pixels,
            strict,
        }
    }

    fn index(&self, p: Point) -> Option<usize> {
        let at = p - self.area.top_left;
        let (w, h) = (self.area.size.width as i32, self.area.size.height as i32);
        (at.x >= 0 && at.y >= 0 && at.x < w && at.y < h).then(|| (at.y * w + at.x) as usize)
    }

    /// Every pixel with its place, row by row.
    fn pixels(&self) -> impl Iterator<Item = (Point, Option<Rgb565>)> + '_ {
        let width = self.area.size.width as usize;
        self.pixels.iter().enumerate().map(move |(i, &color)| {
            let at = Point::new((i % width) as i32, (i / width) as i32);
            (self.area.top_left + at, color)
        })
    }
}

impl Dimensions for Display {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, color) in pixels {
            match self.index(p) {
                Some(i) => self.pixels[i] = Some(color),
                None => assert!(!self.strict, "drawn far outside the viewport, at {p}"),
            }
        }
        Ok(())
    }

    /// The same pixels as the default, which is slow in a debug build.
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let inside = area.intersection(&self.area);
        assert!(
            !self.strict || area.is_zero_sized() || inside == *area,
            "filled far outside the viewport: {area:?}"
        );
        for y in inside.rows() {
            if let Some(start) = self.index(Point::new(inside.top_left.x, y)) {
                self.pixels[start..start + inside.size.width as usize].fill(Some(color));
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- settings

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

    fn between(&mut self, low: i64, high: i64) -> i64 {
        low + (self.next() % (high - low + 1) as u64) as i64
    }

    fn one_in(&mut self, n: i64) -> bool {
        self.between(1, n) == 1
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.between(0, from.len() as i64 - 1) as usize]
    }

    fn margins(&mut self, low: i64, high: i64) -> Margins {
        let mut side = || self.between(low, high) as u32;
        Margins::new(side(), side(), side(), side())
    }
}

#[derive(Debug, Clone, Copy)]
enum BarWidth {
    Auto,
    Fixed(u32),
    /// `Percentage` of this many eighths.
    Eighths(u32),
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Bars { width: BarWidth, spacing: u32 },
    Lines { width: u32, smooth: bool },
}

/// The settings of one chart.
#[derive(Debug)]
struct Case {
    kind: Kind,
    /// The values of each layer, from the bottom.
    layers: Vec<Vec<f32>>,
    colors: Vec<Rgb565>,
    /// The first x value and the distance to the next.
    x: (f32, f32),
    viewport: Rectangle,
    margins: Margins,
    background: Option<Rgb565>,
    title: bool,
    /// Pass `chart.config()` to `draw`. Otherwise the chart's own config is a
    /// different one, which `draw` must not use.
    own_config: bool,
}

impl Case {
    fn random(random: &mut Random, bars: bool) -> Self {
        // With `snug`, the largest total is a power of two and as many rows (or
        // half as many) lie above the baseline, so that every total (or every
        // second one) falls on a row. The points of most such line charts fall on
        // columns.
        let snug = random.one_in(2);
        let points = match random.between(0, 19) {
            0 if bars => 1,
            0..=2 => random.between(33, 256),
            3..=5 => 2,
            _ if snug => random.pick(&[3, 5, 9, 17]),
            _ => random.between(2, 24),
        };
        let (top, height) = if snug {
            let top = random.pick(&[4, 8, 16, 32, 64]);
            (top, top / random.between(1, 2) + 1)
        } else {
            (random.between(1, 200), random.between(1, 70))
        };
        let width = if snug && !bars && points <= 33 {
            (points - 1) * random.between(1, 80 / (points - 1)) + 1
        } else {
            random.between(1, 100)
        };

        let kind = if bars {
            Kind::Bars {
                width: match random.between(0, 3) {
                    0 | 1 => BarWidth::Auto,
                    2 => BarWidth::Fixed(random.pick(&[0, 1, 2, 3, 5, 8, 13, 40, u32::MAX])),
                    _ => BarWidth::Eighths(random.between(0, 8) as u32),
                },
                spacing: random.pick(&[0, 0, 1, 1, 2, 3, 5, 9, 30, u32::MAX]),
            }
        } else {
            Kind::Lines {
                width: random.pick(&[0, 1, 1, 1, 2, 2, 3, 4, 5, 6]),
                smooth: random.one_in(4),
            }
        };
        let margins = match kind {
            Kind::Lines { width, .. } if width >= 2 => {
                let reach = i64::from(width / 2 + 2);
                random.margins(reach, reach + 6)
            }
            _ => random.margins(0, 9),
        };
        let mut size = Size::new(
            width as u32 + margins.left + margins.right,
            height as u32 + margins.top + margins.bottom,
        );
        if random.one_in(20) {
            // Margins that leave no plot.
            size.width = random.between(0, i64::from(margins.left + margins.right)) as u32;
        }
        if random.one_in(20) {
            size.height = random.between(0, i64::from(margins.top + margins.bottom)) as u32;
        }
        let corner = Point::new(
            random.between(-60, 60) as i32,
            random.between(-50, 45) as i32,
        );

        let mut layers = Self::values(random, points as usize, top, !bars);
        if random.one_in(100) {
            layers.clear();
        } else if random.one_in(100) {
            layers.iter_mut().for_each(Vec::clear);
        }
        // Different colours, but now and then the same one twice.
        let first = random.next() as u16;
        let mut colors: Vec<_> = (0..9_u16)
            .map(|i| Rgb565::from(RawU16::new(first.wrapping_add(i.wrapping_mul(0x1a35)))))
            .collect();
        if random.one_in(8) {
            colors[random.between(0, 7) as usize] = colors[8];
        }
        let background = colors.pop().filter(|_| !random.one_in(3));
        colors.truncate(layers.len());

        Self {
            kind,
            layers,
            colors,
            x: random.pick(&[(0.0, 1.0), (-7.5, 0.25), (1000.0, 60.0)]),
            viewport: Rectangle::new(corner, size),
            margins,
            background,
            title: random.one_in(4),
            own_config: random.one_in(2),
        }
    }

    /// The values of up to 8 layers, whose largest total is `top` units in most
    /// charts.
    fn values(random: &mut Random, points: usize, top: i64, lines: bool) -> Vec<Vec<f32>> {
        let count = random.pick(&[1, 2, 2, 3, 3, 4, 5, 8]);
        let mut units = vec![vec![0; points]; count];
        // 200 * 2^120 is still finite, but a sum of such values may not be. The
        // small unit makes subnormal values.
        let mut unit = random.pick(&[1.0, 1.0, 0.25, 1024.0, 2_f32.powi(120), 2_f32.powi(-140)]);
        match random.between(0, 9) {
            // Rising totals up to `top`, or any totals up to `top`.
            style @ 0..=5 => {
                let falling = style == 5;
                for point in 0..points {
                    let mut total = 0;
                    for (i, layer) in units.iter_mut().enumerate() {
                        let low = if falling { -top / 4 } else { total };
                        let high = if falling {
                            top
                        } else {
                            total + (top - total) * 2 / (count - i + 1) as i64
                        };
                        let next = if random.one_in(6) {
                            total
                        } else {
                            random.between(low.min(high), high)
                        };
                        layer[point] = next - total;
                        total = next;
                    }
                }
                // Reach the top once.
                let point = random.between(0, points as i64 - 1) as usize;
                let below: i64 = units[..count - 1].iter().map(|layer| layer[point]).sum();
                units[count - 1][point] = top - below;
            }
            // Level layers.
            6 | 7 => {
                let share = top / count as i64;
                for (i, layer) in units.iter_mut().enumerate() {
                    let value = if i == 0 {
                        top - share * (count as i64 - 1)
                    } else {
                        share
                    };
                    layer.fill(value);
                }
            }
            // Anything, equal values, or nothing above zero.
            8 => {
                let equal = random.one_in(4).then(|| random.between(-9, 200));
                let high = random.pick(&[0, 9, 200]);
                for value in units.iter_mut().flatten() {
                    *value = equal.unwrap_or_else(|| random.between(-high.max(9), high));
                }
            }
            // Small beside large values.
            _ => {
                unit = 0.25;
                for value in units.iter_mut().flatten() {
                    let high = random.pick(&[0, 3, 300, 1 << 20]);
                    *value = random.between(-high / 4, high);
                }
            }
        }
        let broken = random.one_in(5);
        let mut layers: Vec<Vec<f32>> = units
            .into_iter()
            .map(|layer| {
                let value = |v: i64| match random.between(0, 11) {
                    0 if broken => random.pick(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY]),
                    _ => v as f32 * unit,
                };
                layer.into_iter().map(value).collect()
            })
            .collect();
        if lines {
            Self::remove_downward_crossings(&mut layers);
        }
        layers
    }

    /// See "Where the charts differ from their documentation".
    fn remove_downward_crossings(layers: &mut [Vec<f32>]) {
        for i in 1..layers.len() {
            let mut was_above = false;
            for point in 0..layers[i].len() {
                let below = total(layers, i - 1, point).max(0.0);
                if was_above && total(layers, i, point).max(0.0) < below {
                    layers[i][point] = 0.0;
                }
                was_above = total(layers, i, point).max(0.0) > below;
            }
        }
    }

    fn data(&self) -> StackedData<Point2D, 256> {
        let mut data = StackedData::new();
        for (values, &color) in self.layers.iter().zip(&self.colors) {
            let mut series = StaticDataSeries::new();
            for (i, &y) in values.iter().enumerate() {
                let x = self.x.0 + i as f32 * self.x.1;
                series.push(Point2D::new(x, y)).unwrap();
            }
            data.add_layer(series, "layer", color).unwrap();
        }
        data
    }

    fn draw(&self, data: &StackedData<Point2D, 256>, display: &mut Display) {
        let mut config = ChartConfig {
            margins: self.margins,
            background_color: self.background,
            show_grid: false,
            ..ChartConfig::default()
        };
        if self.title {
            config.title = Some("Title".try_into().unwrap());
        }
        let mut own = config.clone();
        if !self.own_config {
            own.margins = Margins::all(self.margins.left + 3);
            own.background_color = Some(Rgb565::MAGENTA);
        }
        match self.kind {
            Kind::Bars { width, spacing } => {
                let mut chart = AnimatedStackedBarChart::builder()
                    .bar_width(match width {
                        BarWidth::Auto => StackedBarWidth::Auto,
                        BarWidth::Fixed(width) => StackedBarWidth::Fixed(width),
                        BarWidth::Eighths(n) => StackedBarWidth::Percentage(n as f32 / 8.0),
                    })
                    .spacing(spacing)
                    .build()
                    .unwrap();
                chart.set_config(own);
                let config = if self.own_config {
                    chart.config()
                } else {
                    &config
                };
                chart.draw(data, config, self.viewport, display).unwrap();
            }
            Kind::Lines { width, smooth } => {
                let mut chart = AnimatedStackedLineChart::builder()
                    .line_width(width)
                    .smooth_lines(smooth)
                    .build()
                    .unwrap();
                chart.set_config(own);
                let config = if self.own_config {
                    chart.config()
                } else {
                    &config
                };
                chart.draw(data, config, self.viewport, display).unwrap();
            }
        }
    }
}

// ---------------------------------------------------------------- reference

/// The running total of layer `i` at `point`, exact for the values of this file.
fn total(layers: &[Vec<f32>], i: usize, point: usize) -> f64 {
    let (low, high) = (f64::from(f32::MIN), f64::from(f32::MAX));
    let values = layers[..=i].iter().map(|layer| layer[point]);
    values
        .filter(|v| v.is_finite())
        .fold(0.0, |total, v| (total + f64::from(v)).clamp(low, high))
}

/// A set of layers, by number, and [`EMPTY`].
type Set = u16;
/// The place of the background, or of nothing if the chart has none.
const EMPTY: Set = 1 << 8;

/// How many rows a layer covers, counted from the last row of the plot, without
/// regard to the other layers: at least and at most.
type Cover = (i32, i32);

/// What may be seen in the row `up` rows above the last one of the plot.
fn visible(covers: impl Iterator<Item = Cover>, up: i32) -> Set {
    let mut set = 0;
    for (i, (least, most)) in covers.enumerate() {
        if most > up {
            set |= 1 << i;
        }
        if least > up {
            return set;
        }
    }
    set | EMPTY
}

/// The heights of the running totals on a scale of `rows` rows.
struct Heights {
    /// By layer and point; negative totals are at the baseline.
    exact: Vec<Vec<f64>>,
    /// How far off a height may be before it is rounded.
    error: f64,
}

impl Heights {
    fn new(layers: &[Vec<f32>], rows: i32) -> Self {
        let mut exact: Vec<Vec<f64>> = (0..layers.len())
            .map(|i| (0..layers[i].len()).map(move |p| total(layers, i, p).max(0.0)))
            .map(Iterator::collect)
            .collect();
        let max = exact.iter().flatten().fold(0.0_f64, |a, &b| a.max(b));
        if max > 0.0 {
            for height in exact.iter_mut().flatten() {
                *height *= f64::from(rows) / max;
            }
        }
        // Dividing by a power of two is exact, also in `f32`.
        let power_of_two = max.to_bits() << 12 == 0;
        Self {
            exact,
            error: if power_of_two { 0.0 } else { 1e-3 },
        }
    }

    /// The whole rows that a height may be rounded to.
    fn rows(&self, layer: usize, point: usize) -> (i32, i32) {
        let height = self.exact[layer][point];
        if height == 0.0 {
            return (0, 0);
        }
        let low = (height - self.error).floor() as i32;
        (low, (height + self.error).ceil() as i32)
    }
}

/// The parts of a picture in the plot, by column and rows above the last row.
trait Reference {
    fn at(&self, x: i32, up: i32) -> Set;
}

struct Bars {
    start: i64,
    width: i64,
    spacing: i64,
    plot_width: i64,
    /// By bar and layer.
    covers: Vec<Vec<Cover>>,
}

impl Bars {
    /// All pictures that the documentation allows.
    fn all(layers: &[Vec<f32>], width: BarWidth, spacing: u32, plot: Size) -> Vec<Self> {
        let count = layers[0].len() as i64;
        let (plot_width, spacing) = (i64::from(plot.width), i64::from(spacing));
        let gaps = spacing * (count - 1);
        let widths = match width {
            BarWidth::Auto => [((plot_width - gaps).max(0) / count).max(1); 2],
            BarWidth::Fixed(width) => [plot_width.min(width.into()); 2],
            BarWidth::Eighths(n) => {
                let eighths = plot_width * i64::from(n);
                [eighths / 8, (eighths + 7) / 8]
            }
        };
        let mut all = Vec::new();
        for (i, &width) in widths.iter().enumerate() {
            if i == 1 && width == widths[0] {
                continue;
            }
            let free = (plot_width - gaps - width * count).max(0);
            for start in free / 2..=(free + 1) / 2 {
                for rows in [plot.height as i32 - 1, plot.height as i32] {
                    let heights = Heights::new(layers, rows);
                    let covers = (0..count as usize)
                        .map(|p| (0..layers.len()).map(|i| heights.rows(i, p)).collect())
                        .collect();
                    all.push(Self {
                        start,
                        width,
                        spacing,
                        plot_width,
                        covers,
                    });
                }
            }
        }
        all
    }
}

impl Reference for Bars {
    fn at(&self, x: i32, up: i32) -> Set {
        let x = i64::from(x);
        let from_start = x - self.start;
        let pitch = self.width + self.spacing;
        if x >= self.plot_width || from_start < 0 || pitch == 0 || from_start % pitch >= self.width
        {
            return EMPTY;
        }
        match self.covers.get((from_start / pitch) as usize) {
            Some(covers) if up >= 0 => visible(covers.iter().copied(), up),
            _ => EMPTY,
        }
    }
}

/// How far beside the plot the reference of a line chart has columns.
const BESIDE: i32 = 6;

struct Lines {
    /// By column, from [`BESIDE`] columns left of the plot, and layer: the rows
    /// covered, and the lowest row, 0 or below, that the outline may reach.
    columns: Vec<Vec<(Cover, i32)>>,
}

impl Lines {
    fn new(layers: &[Vec<f32>], line_width: u32, plot: Size) -> Self {
        let heights = Heights::new(layers, plot.height as i32 - 1);
        let last = layers[0].len() - 1;
        let last_column = plot.width as i32 - 1;
        // Points between two columns may be drawn in either.
        let on_columns = last.is_power_of_two() && (last_column as usize).is_multiple_of(last);
        let sideways = if on_columns { 1 } else { 2 };
        let half = line_width as i32 / 2;

        // Lowest and highest place of a layer's line near a column, and whether
        // the line is level there.
        let near = |layer: usize, x: i32, reach: i32| {
            let place = |x: i32| {
                let x = x.clamp(0, last_column);
                f64::from(x) * last as f64 / f64::from(last_column.max(1))
            };
            let (mut from, mut to) = (place(x - reach), place(x + reach));
            if last_column == 0 {
                (from, to) = (0.0, last as f64);
            }
            let ends = |p: usize| heights.rows(layer, p);
            let (mut low, mut high) = (f64::MAX, f64::MIN);
            let mut add = |at: f64| {
                let (a, b) = (at.floor() as usize, at.ceil() as usize);
                let part = at - a as f64;
                let mix = |a: i32, b: i32| f64::from(a) + part * f64::from(b - a);
                low = low.min(mix(ends(a).0, ends(b).0));
                high = high.max(mix(ends(a).1, ends(b).1));
            };
            add(from);
            add(to);
            (from.ceil() as usize..=to.floor() as usize).for_each(|p| add(p as f64));
            // One column more, for a slope that begins just there.
            let (from, to) = if last_column == 0 {
                (from, to)
            } else {
                (place(x - reach - 1), place(x + reach + 1))
            };
            let points = &heights.exact[layer][from.floor() as usize..=to.ceil() as usize];
            let level = points.iter().all(|&h| h == points[0]);
            (low.floor() as i32, high.ceil() as i32, level)
        };

        let columns = (-BESIDE..=last_column + BESIDE).map(|x| {
            let inside = (0..=last_column).contains(&x);
            let layer = |i| {
                let (low, _, level) = near(i, x, sideways);
                let least = match (inside, level && line_width > 0) {
                    (false, _) => 0,
                    (true, false) => low,
                    (true, true) => low + 1,
                };
                let reach = half + sideways;
                let beside = if inside { 0 } else { (-x).max(x - last_column) };
                let (low, high, level) = near(i, x, reach);
                let up_down = if level { half } else { half + 1 };
                if beside > 0 && (level || line_width < 2 || beside > reach) {
                    return ((0, 0), 0);
                }
                let lowest = if line_width < 2 { 0 } else { low - up_down };
                let more = if line_width == 0 && level { 0 } else { up_down };
                ((least, high + 1 + more), lowest)
            };
            (0..layers.len()).map(layer).collect()
        });
        Self {
            columns: columns.collect(),
        }
    }
}

impl Reference for Lines {
    fn at(&self, x: i32, up: i32) -> Set {
        let Ok(column) = usize::try_from(x + BESIDE) else {
            return EMPTY;
        };
        let Some(layers) = self.columns.get(column) else {
            return EMPTY;
        };
        if up >= 0 {
            return visible(layers.iter().map(|layer| layer.0), up);
        }
        let reached = layers.iter().zip(0..).filter(|(layer, _)| layer.1 <= up);
        reached.fold(EMPTY, |set, (_, i)| set | 1 << i)
    }
}

/// A picture with a plot where nothing is drawn.
struct Nothing;

impl Reference for Nothing {
    fn at(&self, _: i32, _: i32) -> Set {
        EMPTY
    }
}

impl Case {
    fn references(&self) -> Vec<Box<dyn Reference>> {
        let m = self.margins;
        let plot = Size::new(
            self.viewport.size.width.saturating_sub(m.left + m.right),
            self.viewport.size.height.saturating_sub(m.top + m.bottom),
        );
        if self.is_empty() || plot.width == 0 || plot.height == 0 {
            return vec![Box::new(Nothing)];
        }
        match self.kind {
            Kind::Bars { width, spacing } => Bars::all(&self.layers, width, spacing, plot)
                .into_iter()
                .map(|bars| Box::new(bars) as Box<dyn Reference>)
                .collect(),
            Kind::Lines { width, .. } => vec![Box::new(Lines::new(&self.layers, width, plot))],
        }
    }

    fn is_empty(&self) -> bool {
        self.layers.first().is_none_or(Vec::is_empty)
    }

    /// Compares the picture with a reference. Returns the number of pixels in
    /// the viewport that can have one colour only, or the first wrong pixel, its
    /// number and what is wrong.
    fn compare(&self, display: &Display, with: &dyn Reference) -> Result<usize, (usize, String)> {
        let corner = self.viewport.top_left;
        let left = corner.x + self.margins.left as i32;
        let base = corner.y + self.viewport.size.height as i32 - self.margins.bottom as i32 - 1;
        let mut certain = 0;
        for (number, (p, got)) in display.pixels().enumerate() {
            let inside = self.viewport.contains(p);
            let set = if inside {
                with.at(p.x - left, base - p.y)
            } else {
                EMPTY
            };
            certain += usize::from(inside && set.is_power_of_two());
            // "With no layers or no points nothing is drawn."
            let empty = self.background.filter(|_| inside && !self.is_empty());
            let color = |i: usize| self.colors.get(i).copied().or(empty);
            let mut allowed = (0..=8).filter(|i| set & (1 << i) != 0).map(color);
            if !allowed.clone().any(|color| color == got) {
                let wrong = format!(
                    "pixel {p} is {got:?}, allowed: {:?}",
                    allowed.by_ref().collect::<Vec<_>>()
                );
                return Err((number, wrong));
            }
        }
        Ok(certain)
    }
}

// ---------------------------------------------------------------- the tests

/// Draws and checks all cases. Returns how many pixels were checked in total,
/// and how many of them could have one colour only.
fn check_all(bars: bool) -> (usize, usize) {
    let (mut pixels, mut certain) = (0, 0);
    for number in 0..CASES {
        let case = Case::random(&mut Random(SEED ^ (number << 32)), bars);
        let _report = Report(number, &case);
        let data = case.data();
        let around = case.viewport.size + Size::new(8, 8);
        let around = Rectangle::new(case.viewport.top_left - Point::new(4, 4), around);
        let mut large = Display::new(around, true);
        case.draw(&data, &mut large);

        // The picture has to agree with one of the allowed ones; otherwise, show
        // the one that agrees for longest.
        let results: Vec<_> = case
            .references()
            .iter()
            .map(|reference| case.compare(&large, &**reference))
            .collect();
        match results.iter().find_map(|result| result.as_ref().ok()) {
            Some(n) => certain += n,
            None => {
                let furthest = results.into_iter().filter_map(Result::err).max();
                panic!("{}", furthest.expect("there is a reference").1);
            }
        }
        pixels += (case.viewport.size.width * case.viewport.size.height) as usize;

        let mut small = Display::new(SMALL, false);
        case.draw(&data, &mut small);
        for (p, got) in small.pixels() {
            let want = large.index(p).and_then(|i| large.pixels[i]);
            assert_eq!(got, want, "pixel {p} on the display that clips");
        }
    }
    (pixels, certain)
}

/// Prints the chart if the test fails or panics while it exists.
struct Report<'a>(u64, &'a Case);

impl Drop for Report<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("failed: seed {SEED:#x}, case {}: {:#?}", self.0, self.1);
        }
    }
}

#[test]
fn random_stacked_bars_match_the_reference() {
    let (pixels, certain) = check_all(true);
    // The reference would be of no use if it left most pixels open.
    assert!(certain * 100 > pixels * 90, "{certain} of {pixels}");
}

#[test]
fn random_stacked_lines_match_the_reference() {
    let (pixels, certain) = check_all(false);
    assert!(certain * 100 > pixels * 60, "{certain} of {pixels}");
}
