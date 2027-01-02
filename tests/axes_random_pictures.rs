//! Random linear axes and grids against a reference picture made here, pixel by
//! pixel.
//!
//! Every case comes from a seed, which a failure prints with the settings. Tick
//! values and label texts come from the public tick API, a position is the
//! place of the value between `min` (first pixel) and `max` (last pixel),
//! worked out in `f64`, labels are `embedded_graphics::text::Text` in
//! `FONT_6X10`, and lines are per-pixel loops. Each label is also parsed back
//! and compared with its tick value.
//!
//! # What the generator leaves out, because the documentation leaves it open
//!
//! * Where a tick between two pixels goes. Every tick of a case lies on a whole
//!   pixel. Where `f32` cannot hold the value or its ratio exactly and
//!   `transform_value` gives the pixel before, the case is drawn again; where it
//!   can, that is a failure.
//! * Lines of even width (which side gets the extra pixel), ticks of length 0,
//!   and lines one pixel long with a width above 1 across a vertical axis or a
//!   vertical grid line.
//! * `max <= min`, the four orientation and position pairs that fall back to
//!   another, empty viewports, patterns on axis lines and ticks, patterned lines
//!   of width 0, `GridSpacing::Auto`, spacings of 0 pixels and
//!   `TickBasedGrid::draw` without an axis.
//! * Whether a grid line ends on the last pixel of its area or one past it
//!   (`tests/grid_value_gaps.rs` calls the latter known). Either is accepted.
//!
//! # Conventions the rustdoc does not state, taken from the pinned tests
//!
//! * A `Bottom` or `Top` axis line is the last or first row of the viewport, a
//!   `Left` or `Right` one its first or last column.
//! * A tick of length `n` covers `n + 1` pixels, downwards from a horizontal
//!   axis and leftwards from a vertical one, at either position.
//! * A label lies `label_offset` pixels outwards of its tick, centred, with its
//!   baseline there.
//! * The axis line is drawn first, then the ticks, then the labels; horizontal
//!   grid lines before vertical ones, except that `draw_with_axes` draws those
//!   of the x axis first.
//! * A linear grid has a line at every multiple of its spacing from the first
//!   row or column of the viewport, not at 0, and at most 64.
//! * Every 12 pixels a dash covers the pixels 0 to 8. Dots are 2x2 pixels, 6
//!   apart, up and left of their point. Every 16 pixels dash-dot has a dash
//!   over 0 to 8 and a dot at 11.

use embedded_charts::axes::{
    traits::{Axis, AxisValue, Tick, TickGenerator},
    AxisOrientation, AxisPosition, AxisStyle, LabelStyle, LinearAxis, LinearTickGenerator,
    TickStyle,
};
use embedded_charts::grid::{
    style::GridStyle, types::LinearGrid, GridContainer, GridOrientation, GridSpacing, GridSystem,
    TickAlignedGrid, TickBasedGrid,
};
use embedded_charts::heapless;
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Alignment, Text},
};
use std::fmt::{Debug, Write};

use AxisOrientation::{Horizontal, Vertical};
use AxisPosition::{Bottom, Left, Right, Top};

const AXIS_CASES: u64 = 3_000;
const GRID_CASES: u64 = 3_000;

const BG: Rgb565 = Rgb565::new(0, 0, 0);
const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const MAJOR: Rgb565 = Rgb565::new(0, 63, 0);
const MINOR: Rgb565 = Rgb565::new(0, 0, 31);
const LABEL: Rgb565 = Rgb565::new(31, 63, 31);
const GRID_Y: Rgb565 = Rgb565::new(31, 63, 0);
const GRID_X: Rgb565 = Rgb565::new(0, 63, 31);

/// SplitMix64.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// `lo..=hi`
    fn int(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }

    fn one_in(&mut self, n: i64) -> bool {
        self.int(1, n) == 1
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.int(0, of.len() as i64 - 1) as usize]
    }
}

// ---- targets ----

/// A frame buffer with any bounding box.
struct Frame {
    area: Rectangle,
    pixels: Vec<Rgb565>,
    /// Pixels drawn outside the area
    outside: usize,
}

impl Frame {
    fn new(area: Rectangle) -> Self {
        Self {
            area,
            pixels: vec![BG; (area.size.width * area.size.height) as usize],
            outside: 0,
        }
    }

    fn set(&mut self, point: Point, color: Rgb565) {
        if self.area.contains(point) {
            let at = point - self.area.top_left;
            self.pixels[at.y as usize * self.area.size.width as usize + at.x as usize] = color;
        } else {
            self.outside += 1;
        }
    }

    fn get(&self, point: Point) -> Rgb565 {
        let at = point - self.area.top_left;
        self.pixels[at.y as usize * self.area.size.width as usize + at.x as usize]
    }

    /// Every pixel of `x0..=x1` by `y0..=y1`.
    fn block(&mut self, (x0, x1): (i32, i32), (y0, y1): (i32, i32), color: Rgb565) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(Point::new(x, y), color);
            }
        }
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
        for Pixel(point, color) in pixels {
            self.set(point, color);
        }
        Ok(())
    }
}

fn rectangle(x: i64, y: i64, width: i64, height: i64) -> Rectangle {
    Rectangle::new(
        Point::new(x as i32, y as i32),
        Size::new(width as u32, height as u32),
    )
}

/// A target: often at the origin, else anywhere near it.
fn window(random: &mut Random) -> Rectangle {
    let (mut x, mut y) = (0, 0);
    if random.one_in(2) {
        (x, y) = (random.int(-70, 50), random.int(-70, 50));
    }
    let largest = random.pick(&[12, 60, 200]);
    rectangle(x, y, random.int(1, largest), random.int(1, largest))
}

/// The origin of a span of `size` pixels: before, across, inside or after the
/// span of the window.
fn place(random: &mut Random, (start, length): (i32, u32), size: i64) -> i64 {
    let (start, length) = (i64::from(start), i64::from(length));
    match random.int(0, 6) {
        0 => start - size - random.int(0, 20),
        1 => start - random.int(0, size),
        2 => start + length - random.int(0, size),
        3 => start + length + random.int(0, 20),
        4 => start + length - size,
        _ => start + random.int(0, (length - size).max(0)),
    }
}

fn viewport(random: &mut Random, window: Rectangle, (width, height): (i64, i64)) -> Rectangle {
    let x = place(random, (window.top_left.x, window.size.width), width);
    let y = place(random, (window.top_left.y, window.size.height), height);
    rectangle(x, y, width, height)
}

/// A target that holds the window and everything a case can draw.
fn canvas(window: Rectangle, areas: &[Rectangle]) -> Rectangle {
    const MARGIN: i32 = 100;
    let mut low = window.top_left;
    let mut high = low + window.size;
    for area in areas {
        let (from, to) = (area.top_left, area.top_left + area.size);
        low = Point::new(low.x.min(from.x - MARGIN), low.y.min(from.y - MARGIN));
        high = Point::new(high.x.max(to.x + MARGIN), high.y.max(to.y + MARGIN));
    }
    Rectangle::new(
        low,
        Size::new((high.x - low.x) as u32, (high.y - low.y) as u32),
    )
}

// ---- comparisons ----

/// `actual` must have, at every pixel, the colour of one of the references.
#[track_caller]
fn assert_picture(actual: &Frame, expected: &[&Frame], what: &str, context: &str) {
    assert_eq!(
        actual.outside, expected[0].outside,
        "{what}: pixels outside the target, {context}"
    );
    for point in actual.area.points() {
        let color = actual.get(point);
        assert!(
            expected.iter().any(|frame| frame.get(point) == color),
            "{what}: pixel ({}, {}) is {color:?}, expected {:?}, {context}",
            point.x,
            point.y,
            expected[0].get(point),
        );
    }
}

/// The picture on the window is that part of the picture on the canvas.
#[track_caller]
fn assert_part(part: &Frame, whole: &Frame, context: &str) {
    for point in part.area.points() {
        assert!(
            part.get(point) == whole.get(point),
            "small target: pixel ({}, {}) is {:?}, on the large one {:?}, {context}",
            point.x,
            point.y,
            part.get(point),
            whole.get(point),
        );
    }
}

/// Names the case if anything panics, the library included.
struct Named<'a>(u64, &'a dyn Debug);

impl Drop for Named<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("failed: seed {}, {:?}", self.0, self.1);
        }
    }
}

// ---- values ----

/// A value whose label starts with a backtick, the one glyph of the font with a
/// pixel in the top row of its cell, so that a label one row above the bottom
/// of the target shows.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Marked(f32);

impl core::fmt::Display for Marked {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.0, f)
    }
}

impl AxisValue for Marked {
    fn to_f32(self) -> f32 {
        self.0
    }

    fn from_f32(value: f32) -> Self {
        Self(value)
    }

    fn nice_step(range: Self) -> Self {
        Self(f32::nice_step(range.0))
    }

    fn format(&self) -> heapless::String<16> {
        let mut label = heapless::String::new();
        write!(label, "`{}", self.0.format().as_str()).unwrap();
        label
    }
}

/// The label reads as its value, to half a unit of its last digit and, so that
/// `5e9` cannot stand for 5.4e9, to a thousandth of the tick step. A [`Marked`]
/// label has the six digits of `f32::format`, whatever the step.
#[track_caller]
fn check_label(label: &str, value: f32, step: Option<f64>, context: &str) {
    let marked = label.strip_prefix('`');
    let step = step.filter(|_| marked.is_none());
    let text = marked.unwrap_or(label);
    let number: f64 = text
        .parse()
        .unwrap_or_else(|_| panic!("label {label:?} is no number, {context}"));
    let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
    let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len() as i32);
    let unit = 10f64.powi(exponent.parse::<i32>().unwrap() - decimals);
    let value = f64::from(value);
    let noise = value.abs() * 2f64.powi(-23);
    let error = (number - value).abs();
    assert!(
        error <= unit * 0.500_001 + noise && step.is_none_or(|s| error <= s / 1000.0 + noise),
        "label {label:?} for the tick {value}, {context}"
    );
}

// ---- axes ----

#[derive(Debug, Clone, Copy)]
struct Marks {
    length: u32,
    width: u32,
    visible: bool,
}

#[derive(Debug, Clone)]
struct AxisCase {
    min: f64,
    max: f64,
    count: usize,
    minor: Option<usize>,
    orientation: AxisOrientation,
    position: AxisPosition,
    viewport: Rectangle,
    window: Rectangle,
    show_line: bool,
    show_ticks: bool,
    show_labels: bool,
    line_width: u32,
    major_marks: Marks,
    minor_marks: Marks,
    labels_visible: bool,
    offset: u32,
    /// Width and area of the lines of `draw_grid_lines`
    grid: Option<(u32, Rectangle)>,
}

impl AxisCase {
    fn build<V: AxisValue>(&self) -> LinearAxis<V, Rgb565> {
        let mut generator = LinearTickGenerator::new(self.count);
        if let Some(ratio) = self.minor {
            generator = generator.with_minor_ticks(ratio);
        }
        let marks = |color, marks: Marks| {
            let style = TickStyle::new(color, marks.length).with_width(marks.width);
            if marks.visible {
                style
            } else {
                style.hidden()
            }
        };
        let labels = LabelStyle::new(LABEL);
        let mut style = AxisStyle::new()
            .with_axis_line(LineStyle::solid(LINE).width(self.line_width))
            .with_major_ticks(marks(MAJOR, self.major_marks))
            .with_minor_ticks(marks(MINOR, self.minor_marks))
            .with_labels(if self.labels_visible {
                labels
            } else {
                labels.hidden()
            })
            .with_label_offset(self.offset);
        if let Some((width, _)) = self.grid {
            style = style.with_grid_lines(LineStyle::solid(GRID_X).width(width));
        }
        LinearAxis::new(
            V::from_f32(self.min as f32),
            V::from_f32(self.max as f32),
            self.orientation,
            self.position,
        )
        .with_tick_generator(generator)
        .with_style(style)
        .show_line(self.show_line)
        .show_ticks(self.show_ticks)
        .show_labels(self.show_labels)
        .show_grid(self.grid.is_some())
    }

    /// Pixels from the first to the last along the axis
    fn span(&self) -> u32 {
        match self.orientation {
            Horizontal => self.viewport.size.width - 1,
            Vertical => self.viewport.size.height - 1,
        }
    }

    /// The column or row `along` pixels from that of `min`
    fn coordinate(&self, along: i32) -> i32 {
        match self.orientation {
            Horizontal => self.viewport.top_left.x + along,
            // `min` is at the bottom
            Vertical => self.viewport.top_left.y + self.span() as i32 - along,
        }
    }
}

/// All ticks an axis draws, in order: those of `generate_ticks`, and the minor
/// ones for which its list of 32 has no room, worked out here in `f64`.
fn all_ticks<V: AxisValue>(case: &AxisCase, axis: &LinearAxis<V, Rgb565>) -> Vec<Tick<V>> {
    let listed = axis
        .tick_generator()
        .generate_ticks(axis.min(), axis.max(), 32);
    let value = |tick: &Tick<V>| f64::from(tick.value.to_f32());
    let majors: Vec<f64> = listed.iter().filter(|t| t.is_major).map(value).collect();
    let (Some(ratio), [first, second, ..]) = (case.minor, majors.as_slice()) else {
        return listed.into_iter().collect();
    };
    if listed.len() < 32 {
        return listed.into_iter().collect();
    }
    let step = (second - first) / (ratio as f64 + 1.0);
    let steps = |limit: V| (f64::from(limit.to_f32()) - first) / step;
    let (low, high) = (steps(axis.min()) - 0.01, steps(axis.max()) + 0.01);
    (low.ceil() as i64..=high.floor() as i64)
        .map(|number| {
            let wanted = first + number as f64 * step;
            let listed = listed
                .iter()
                .find(|t| (value(t) - wanted).abs() < step / 8.0);
            listed
                .cloned()
                .unwrap_or_else(|| Tick::minor(V::from_f32(wanted as f32)))
        })
        .collect()
}

/// The ticks, each with its pixels from that of `min`, or `None` for a case the
/// documentation leaves open. With a limit, those of a list of that length,
/// otherwise all that the axis draws.
fn place_ticks<V: AxisValue>(
    case: &AxisCase,
    axis: &LinearAxis<V, Rgb565>,
    limit: Option<usize>,
    context: &str,
) -> Option<Vec<(Tick<V>, i32)>> {
    let (min, max) = (axis.min().to_f32(), axis.max().to_f32());
    if max <= min {
        return None;
    }
    let ticks = match limit {
        Some(limit) => axis
            .tick_generator()
            .generate_ticks(axis.min(), axis.max(), limit)
            .into_iter()
            .collect(),
        None => all_ticks(case, axis),
    };
    let mut placed = Vec::new();
    for tick in ticks {
        let value = tick.value.to_f32();
        let exact = (f64::from(value) - f64::from(min)) / (f64::from(max) - f64::from(min))
            * f64::from(case.span());
        let along = exact.round();
        if (exact - along).abs() > 1.0 / 64.0 {
            return None;
        }
        let along = along as i32;
        let got = axis.transform_value(tick.value, case.viewport);
        if got != case.coordinate(along) {
            // In halves, the values of a whole or half step are integers, and a
            // ratio with a power of two below it is exact in `f32`.
            let halves = [value, min, max].map(|v| f64::from(v) * 2.0);
            let exact_in_f32 = halves
                .iter()
                .all(|h| h.fract() == 0.0 && h.abs() < 2f64.powi(20))
                && {
                    let [v, min, max] = halves.map(|h| h as i64);
                    let (mut a, mut b) = (v - min, max - min);
                    let whole = b;
                    while a != 0 {
                        (a, b) = (b % a, a);
                    }
                    ((whole / b.abs()) as u64).is_power_of_two()
                };
            assert!(
                !exact_in_f32 && got == case.coordinate(along - 1),
                "tick {value} is at {got}, expected {}, {context}",
                case.coordinate(along)
            );
            return None;
        }
        placed.push((tick, along));
    }
    Some(placed)
}

/// The picture of `draw_grid_lines` followed by `draw`.
fn axis_reference<V: AxisValue>(
    case: &AxisCase,
    ticks: &[(Tick<V>, i32)],
    grid_ticks: &[(Tick<V>, i32)],
    area: Rectangle,
) -> Frame {
    let mut frame = Frame::new(area);
    let viewport = case.viewport;
    let (left, top) = (viewport.top_left.x, viewport.top_left.y);
    let right = left + viewport.size.width as i32 - 1;
    let bottom = top + viewport.size.height as i32 - 1;

    if let Some((width, chart)) = case.grid {
        let (half, width) = ((width / 2) as i32, width);
        for (tick, along) in grid_ticks {
            if !tick.is_major || width == 0 || chart.is_zero_sized() {
                continue;
            }
            let at = case.coordinate(*along);
            let end = chart.top_left + chart.size - Point::new(1, 1);
            match case.orientation {
                Horizontal => {
                    frame.block((at - half, at + half), (chart.top_left.y, end.y), GRID_X)
                }
                Vertical => frame.block((chart.top_left.x, end.x), (at - half, at + half), GRID_X),
            }
        }
    }

    // The column or row of the axis line
    let base = match (case.orientation, case.position) {
        (Horizontal, Top) => top,
        (Horizontal, _) => bottom,
        (Vertical, Right) => right,
        (Vertical, _) => left,
    };
    if case.show_line && case.line_width > 0 {
        let half = (case.line_width / 2) as i32;
        match case.orientation {
            Horizontal => frame.block((left, right), (base - half, base + half), LINE),
            Vertical => frame.block((base - half, base + half), (top, bottom), LINE),
        }
    }

    for (tick, along) in ticks {
        let (marks, color) = if tick.is_major {
            (case.major_marks, MAJOR)
        } else {
            (case.minor_marks, MINOR)
        };
        if !case.show_ticks || !marks.visible || marks.width == 0 {
            continue;
        }
        let at = case.coordinate(*along);
        let (half, length) = ((marks.width / 2) as i32, marks.length as i32);
        match case.orientation {
            Horizontal => frame.block((at - half, at + half), (base, base + length), color),
            Vertical => frame.block((base - length, base), (at - half, at + half), color),
        }
    }

    if case.show_labels && case.labels_visible {
        let offset = case.offset as i32;
        let style = MonoTextStyle::new(&FONT_6X10, LABEL);
        for (tick, along) in ticks.iter().filter(|(tick, _)| tick.is_major) {
            let at = case.coordinate(*along);
            let position = match (case.orientation, case.position) {
                (Horizontal, Top) => Point::new(at, base - offset),
                (Horizontal, _) => Point::new(at, base + offset),
                (Vertical, Right) => Point::new(base + offset, at),
                (Vertical, _) => Point::new(base - offset, at),
            };
            let label = tick.label.as_ref().expect("a major tick has a label");
            Text::with_alignment(label, position, style, Alignment::Center)
                .draw(&mut frame)
                .unwrap();
        }
    }
    frame
}

/// Draws the axis as `LineChart` does: its grid lines, then the axis.
fn draw_axis<V: AxisValue>(
    axis: &LinearAxis<V, Rgb565>,
    viewport: Rectangle,
    chart: Option<(u32, Rectangle)>,
    area: Rectangle,
) -> Frame {
    let mut frame = Frame::new(area);
    if let Some((_, chart)) = chart {
        axis.draw_grid_lines(viewport, chart, &mut frame).unwrap();
    }
    axis.draw(viewport, &mut frame).unwrap();
    frame
}

/// The settings of an axis. `whole` limits the values to integers.
fn axis_case(random: &mut Random, whole: bool) -> AxisCase {
    let intervals = match random.int(0, 2) {
        0 => random.pick(&[1, 2, 4, 8, 16]),
        _ => random.int(1, 19),
    };
    let exponent = match random.int(0, 9) {
        _ if whole => random.pick(&[0, 0, 0, 1, 2, 3, 6]),
        0 => random.pick(&[-20, -12, -10, 9, 12, 20, 30]),
        _ => random.int(-3, 3) as i32,
    };
    let step = random.pick(&[1.0, 2.0, 5.0]) * 10f64.powi(exponent);
    let first = match random.int(0, 9) {
        // Far from 0, where `f32` holds few pixels of a tick exactly
        0 => random.pick(&[-100_000, -1_000, 1_000, 100_000]) + random.int(-5, 5),
        1..=3 => 0,
        4..=5 => -random.int(0, intervals),
        _ => random.int(-30, 30),
    };
    // Half a step off: the ends of the axis are between two ticks
    let shift = if !whole && random.one_in(6) { 0.5 } else { 0.0 };
    let min = (first as f64 + shift) * step;
    let max = (first as f64 + shift + intervals as f64) * step;

    let minor = random.one_in(3).then(|| random.pick(&[1, 1, 3, 4]));
    let orientation = random.pick(&[Horizontal, Vertical]);
    let position = match orientation {
        Horizontal => random.pick(&[Bottom, Top]),
        Vertical => random.pick(&[Left, Right]),
    };

    // A whole number of pixels for every tick
    let unit =
        intervals * minor.map_or(1, |ratio| ratio as i64 + 1) * if shift == 0.0 { 1 } else { 2 };
    let length = if unit > 160 || random.one_in(20) {
        1
    } else {
        unit * random.int(1, 160 / unit) + 1
    };
    let across = random.pick(&[1, 2, 10, 40, 100]);
    let across = random.int(1, across);
    let size = match orientation {
        Horizontal => (length, across),
        Vertical => (across, length),
    };
    let window = window(random);
    let viewport = viewport(random, window, size);

    let marks = |random: &mut Random| Marks {
        length: random.pick(&[1, 2, 3, 5, 10, 20]),
        width: random.pick(&[0, 1, 1, 1, 3, 5]),
        visible: !random.one_in(6),
    };
    // A line of one pixel has no direction
    let mut line_width = random.pick(&[0, 1, 1, 3, 5, 7]);
    if orientation == Vertical && size.1 == 1 {
        line_width = line_width.min(1);
    }
    let grid = random.one_in(3).then(|| {
        let largest = random.pick(&[1, 20, 100]);
        let size = (random.int(0, largest), random.int(0, largest));
        let chart = self::viewport(random, window, size);
        let mut width = random.pick(&[0, 1, 1, 3, 5]);
        if orientation == Horizontal && size.1 == 1 {
            width = width.min(1);
        }
        (width, chart)
    });

    AxisCase {
        min,
        max,
        count: intervals as usize + 1,
        minor,
        orientation,
        position,
        viewport,
        window,
        show_line: !random.one_in(6),
        show_ticks: !random.one_in(6),
        show_labels: !random.one_in(6),
        line_width,
        major_marks: marks(random),
        minor_marks: marks(random),
        labels_visible: !random.one_in(8),
        offset: random.pick(&[0, 1, 4, 8, 8, 10, 12, 20, 40]),
        grid,
    }
}

/// Checks one case; `false` if the documentation leaves it open.
fn check_axis<V: AxisValue>(seed: u64, case: &AxisCase, other: Rectangle) -> bool {
    let context = format!("seed {seed}, {case:?}");
    let _named = Named(seed, case);
    let axis = case.build::<V>();
    let (Some(ticks), Some(grid_ticks)) = (
        place_ticks(case, &axis, None, &context),
        place_ticks(case, &axis, Some(20), &context),
    ) else {
        return false;
    };

    let majors: Vec<_> = ticks.iter().filter(|(tick, _)| tick.is_major).collect();
    let step = majors
        .windows(2)
        .map(|w| f64::from(w[1].0.value.to_f32()) - f64::from(w[0].0.value.to_f32()))
        .next();
    for (tick, _) in &majors {
        let label = tick.label.as_ref().expect("a major tick has a label");
        check_label(label, tick.value.to_f32(), step, &context);
    }
    for w in majors.windows(2) {
        let marked = w[0].0.label.as_ref().is_some_and(|l| l.starts_with('`'));
        assert!(
            marked || w[0].0.label != w[1].0.label,
            "equal labels, {context}"
        );
    }

    let area = canvas(
        case.window,
        &[case.viewport, case.grid.map_or(case.viewport, |g| g.1)],
    );
    let expected = axis_reference(case, &ticks, &grid_ticks, area);
    let actual = draw_axis(&axis, case.viewport, case.grid, area);
    assert_picture(&actual, &[&expected], "axis", &context);

    let small = draw_axis(&axis, case.viewport, case.grid, case.window);
    assert_part(&small, &actual, &context);

    // The same object again, after another viewport
    draw_axis(&axis, other, case.grid, area);
    let again = draw_axis(&axis, case.viewport, case.grid, area);
    let fresh = draw_axis(&case.build::<V>(), case.viewport, case.grid, area);
    assert_picture(&again, &[&fresh], "drawn again", &context);
    true
}

#[test]
fn random_axes() {
    let mut checked = [0u64; 3];
    for seed in 0..AXIS_CASES {
        let mut random = Random(seed);
        let kind = random.int(0, 2) as usize;
        let case = axis_case(&mut random, kind == 1);
        let size = (random.int(1, 100), random.int(1, 100));
        let other = viewport(&mut random, case.window, size);
        let done = match kind {
            0 => check_axis::<f32>(seed, &case, other),
            1 => check_axis::<i32>(seed, &case, other),
            _ => check_axis::<Marked>(seed, &case, other),
        };
        checked[kind] += u64::from(done);
    }
    // The cases left open must not hollow out the test
    println!("checked per kind: {checked:?} of {AXIS_CASES}");
    for (kind, count) in checked.iter().enumerate() {
        assert!(
            *count > AXIS_CASES / 3 * 3 / 5,
            "kind {kind}: only {count} of the cases are checked ({checked:?})"
        );
    }
}

// ---- grids ----

#[derive(Debug, Clone, Copy)]
struct Stroke {
    pattern: LinePattern,
    width: u32,
}

impl Stroke {
    fn random(random: &mut Random) -> Self {
        let pattern = random.pick(&[
            LinePattern::Solid,
            LinePattern::Solid,
            LinePattern::Custom,
            LinePattern::Dashed,
            LinePattern::Dotted,
            LinePattern::DashDot,
        ]);
        let mut width = random.pick(&[1, 1, 3, 5]);
        if matches!(pattern, LinePattern::Solid | LinePattern::Custom) && random.one_in(10) {
            width = 0;
        }
        Self { pattern, width }
    }

    fn style(self, color: Rgb565) -> GridStyle<Rgb565> {
        let mut style = GridStyle::<Rgb565>::new();
        style.major.line.line_style = LineStyle::solid(color)
            .width(self.width)
            .pattern(self.pattern);
        style
    }

    /// A grid line along the row or column `at`, from `start` on, `length`
    /// pixels after which comes its end point.
    fn draw(
        self,
        frame: &mut Frame,
        orientation: GridOrientation,
        at: i32,
        start: i32,
        length: i32,
        color: Rgb565,
    ) {
        let half = (self.width / 2) as i32;
        let block = |frame: &mut Frame, along: (i32, i32), across: (i32, i32)| {
            let along = (start + along.0, start + along.1);
            match orientation {
                GridOrientation::Horizontal => frame.block(along, across, color),
                GridOrientation::Vertical => frame.block(across, along, color),
            }
        };
        let run = |frame: &mut Frame, from: i32, to: i32| {
            if self.width > 0 {
                block(frame, (from, to), (at - half, at + half));
            }
        };
        // A dot ends at `from`
        let dot = |frame: &mut Frame, from: i32| block(frame, (from - 1, from), (at - 1, at));
        match self.pattern {
            LinePattern::Dashed => {
                for from in (0..length).step_by(12) {
                    run(frame, from, (from + 8).min(length));
                }
            }
            LinePattern::Dotted => {
                // A line of no length has no pattern; a dot may lie on the end
                for from in (0..=length).step_by(6).filter(|_| length > 0) {
                    dot(frame, from);
                }
            }
            LinePattern::DashDot => {
                for from in (0..length).step_by(16) {
                    run(frame, from, (from + 8).min(length));
                    if from + 11 < length {
                        dot(frame, from + 11);
                    }
                }
            }
            _ => run(frame, 0, length),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Spacing {
    Pixels(u32),
    DataUnits,
}

/// An axis for tick-aligned lines: range, tick count and minor ticks.
#[derive(Debug, Clone, Copy)]
struct Range {
    min: f32,
    max: f32,
    count: usize,
    minor: Option<usize>,
}

impl Range {
    /// An axis whose ticks lie on whole pixels in `length` pixels.
    fn random(random: &mut Random, length: &mut i64) -> Self {
        let intervals = random.int(1, 12);
        let minor = random.one_in(3).then(|| random.pick(&[1, 3, 4]));
        let unit = intervals * minor.map_or(1, |ratio| ratio as i64 + 1);
        *length = unit * random.int(1, (160 / unit).max(1)) + 1;
        let step = random.pick(&[1.0, 2.0, 5.0]) * 10f64.powi(random.int(-2, 3) as i32);
        let first = random.int(-20, 20);
        Self {
            min: (first as f64 * step) as f32,
            max: ((first + intervals) as f64 * step) as f32,
            count: intervals as usize + 1,
            minor,
        }
    }

    fn axis(self, orientation: AxisOrientation) -> LinearAxis<f32, Rgb565> {
        let mut generator = LinearTickGenerator::new(self.count);
        if let Some(ratio) = self.minor {
            generator = generator.with_minor_ticks(ratio);
        }
        let position = match orientation {
            Horizontal => Bottom,
            Vertical => Left,
        };
        LinearAxis::new(self.min, self.max, orientation, position).with_tick_generator(generator)
    }
}

#[derive(Debug, Clone)]
enum Lines {
    /// `GridSystem::draw` with a linear grid for one or both directions:
    /// horizontal lines, then vertical ones
    Linear([Option<(Spacing, Stroke)>; 2]),
    /// `TickBasedGrid::draw_with_axis`
    Aligned {
        horizontal: bool,
        range: Range,
        major_only: bool,
        stroke: Stroke,
    },
    /// `GridSystem::draw_with_axes`: x axis and y axis
    Axes {
        ranges: [Option<Range>; 2],
        stroke: Stroke,
    },
}

#[derive(Debug, Clone)]
struct GridCase {
    lines: Lines,
    viewport: Rectangle,
    window: Rectangle,
}

fn grid_case(random: &mut Random) -> GridCase {
    let window = window(random);
    let largest = random.pick(&[3, 30, 200]);
    let (mut width, mut height) = (random.int(1, largest), random.int(1, largest));
    let lines = match random.int(0, 2) {
        0 => {
            let grid = |random: &mut Random, side: i64| {
                let spacing = if random.one_in(5) && side >= 10 {
                    Spacing::DataUnits
                } else {
                    let largest = random.pick(&[3, 16, 60]);
                    Spacing::Pixels(random.int(1, largest) as u32)
                };
                (!random.one_in(4)).then(|| (spacing, Stroke::random(random)))
            };
            Lines::Linear([grid(random, height), grid(random, width)])
        }
        1 => {
            let horizontal = random.one_in(2);
            // The lines of a horizontal grid follow the ticks of a y axis
            let length = if horizontal { &mut height } else { &mut width };
            Lines::Aligned {
                horizontal,
                range: Range::random(random, length),
                major_only: random.one_in(2),
                stroke: Stroke::random(random),
            }
        }
        _ => {
            let x = (!random.one_in(4)).then(|| Range::random(random, &mut width));
            let y = (!random.one_in(4)).then(|| Range::random(random, &mut height));
            Lines::Axes {
                ranges: [x, y],
                stroke: Stroke::random(random),
            }
        }
    };
    let viewport = viewport(random, window, (width, height));
    GridCase {
        lines,
        viewport,
        window,
    }
}

/// The grid objects of a case, to draw any number of times.
#[allow(clippy::large_enum_variant)]
enum Built {
    System(GridSystem<Rgb565>),
    Aligned(TickBasedGrid<f32, Rgb565>, LinearAxis<f32, Rgb565>),
    Axes(GridSystem<Rgb565>, [Option<LinearAxis<f32, Rgb565>>; 2]),
}

impl Built {
    fn new(case: &GridCase) -> Self {
        match case.lines {
            Lines::Linear(grids) => {
                let mut system = GridSystem::<Rgb565>::new();
                let spacing = |spacing| match spacing {
                    Spacing::Pixels(pixels) => GridSpacing::Pixels(pixels),
                    Spacing::DataUnits => GridSpacing::DataUnits(2.5),
                };
                if let Some((s, stroke)) = grids[0] {
                    let grid = LinearGrid::horizontal(spacing(s)).with_style(stroke.style(GRID_Y));
                    system.set_horizontal_grid(GridContainer::Linear(grid));
                }
                if let Some((s, stroke)) = grids[1] {
                    let grid = LinearGrid::vertical(spacing(s)).with_style(stroke.style(GRID_X));
                    system.set_vertical_grid(GridContainer::Linear(grid));
                }
                Self::System(system)
            }
            Lines::Aligned {
                horizontal,
                range,
                major_only,
                stroke,
            } => {
                let (grid, orientation, color) = if horizontal {
                    (TickBasedGrid::horizontal(), Vertical, GRID_Y)
                } else {
                    (TickBasedGrid::vertical(), Horizontal, GRID_X)
                };
                let grid = grid
                    .with_style(stroke.style(color))
                    .with_major_ticks_only(major_only);
                Self::Aligned(grid, range.axis(orientation))
            }
            Lines::Axes { ranges, stroke } => {
                let mut system = GridSystem::<Rgb565>::new();
                system.set_style(stroke.style(GRID_X));
                let axes = [
                    ranges[0].map(|r| r.axis(Horizontal)),
                    ranges[1].map(|r| r.axis(Vertical)),
                ];
                Self::Axes(system, axes)
            }
        }
    }

    fn draw(&self, viewport: Rectangle, area: Rectangle) -> Frame {
        let mut frame = Frame::new(area);
        match self {
            Self::System(system) => system.draw(viewport, &mut frame).unwrap(),
            Self::Aligned(grid, axis) => {
                grid.draw_with_axis(viewport, axis, &mut frame).unwrap();
            }
            Self::Axes(system, [x, y]) => system
                .draw_with_axes(viewport, x.as_ref(), y.as_ref(), &mut frame)
                .unwrap(),
        }
        frame
    }
}

/// The columns or rows, from that of the viewport on, of the lines at the ticks
/// of an axis; `None` if a tick is not on a whole pixel.
fn tick_lines(
    range: Range,
    orientation: AxisOrientation,
    viewport: Rectangle,
    major_only: bool,
    context: &str,
) -> Option<Vec<i32>> {
    let case = AxisCase {
        min: f64::from(range.min),
        max: f64::from(range.max),
        count: range.count,
        minor: range.minor,
        orientation,
        position: Bottom,
        viewport,
        window: viewport,
        show_line: false,
        show_ticks: false,
        show_labels: false,
        line_width: 0,
        major_marks: Marks {
            length: 1,
            width: 0,
            visible: false,
        },
        minor_marks: Marks {
            length: 1,
            width: 0,
            visible: false,
        },
        labels_visible: false,
        offset: 0,
        grid: None,
    };
    let ticks = place_ticks(&case, &range.axis(orientation), Some(32), context)?;
    Some(
        ticks
            .into_iter()
            .filter(|(tick, _)| tick.is_major || !major_only)
            .map(|(_, along)| case.coordinate(along))
            .collect(),
    )
}

/// The reference picture, its lines ending `past` pixels after the last pixel
/// of the viewport; `None` for a case the documentation leaves open.
fn grid_reference(case: &GridCase, area: Rectangle, past: i32, context: &str) -> Option<Frame> {
    use GridOrientation as G;
    let mut frame = Frame::new(area);
    let viewport = case.viewport;
    let (left, top) = (viewport.top_left.x, viewport.top_left.y);
    let (width, height) = (viewport.size.width as i32, viewport.size.height as i32);
    // Length of a line up to its end point
    let across = |orientation| match orientation {
        G::Horizontal => (left, width - 1 + past),
        G::Vertical => (top, height - 1 + past),
    };
    let mut draw = |stroke: Stroke, orientation, at, color| {
        let (start, length) = across(orientation);
        // One pixel long, a vertical line has no direction
        if length == 0 && orientation == G::Vertical && stroke.width > 1 {
            return;
        }
        stroke.draw(&mut frame, orientation, at, start, length, color);
    };

    match case.lines {
        Lines::Linear(grids) => {
            let sides = [
                (G::Horizontal, top, height, GRID_Y),
                (G::Vertical, left, width, GRID_X),
            ];
            for (grid, (orientation, first, side, color)) in grids.into_iter().zip(sides) {
                if let Some((spacing, stroke)) = grid {
                    let spacing = match spacing {
                        Spacing::Pixels(pixels) => pixels as i32,
                        Spacing::DataUnits => side / 10,
                    };
                    for k in (1..=64).take_while(|k| k * spacing < side) {
                        draw(stroke, orientation, first + k * spacing, color);
                    }
                }
            }
        }
        Lines::Aligned {
            horizontal,
            range,
            major_only,
            stroke,
        } => {
            let (orientation, axis, color) = if horizontal {
                (G::Horizontal, Vertical, GRID_Y)
            } else {
                (G::Vertical, Horizontal, GRID_X)
            };
            for at in tick_lines(range, axis, viewport, major_only, context)? {
                draw(stroke, orientation, at, color);
            }
        }
        Lines::Axes { ranges, stroke } => {
            let axes = [(Horizontal, G::Vertical), (Vertical, G::Horizontal)];
            for (range, (axis, orientation)) in ranges.into_iter().zip(axes) {
                if let Some(range) = range {
                    for at in tick_lines(range, axis, viewport, false, context)? {
                        draw(stroke, orientation, at, GRID_X);
                    }
                }
            }
        }
    }
    Some(frame)
}

/// A vertical line that ends one pixel long with a width above 1 is left out.
fn has_no_direction(case: &GridCase) -> bool {
    let wide_vertical = match case.lines {
        Lines::Linear([_, x]) => x.is_some_and(|(_, stroke)| stroke.width > 1),
        Lines::Aligned {
            horizontal, stroke, ..
        } => !horizontal && stroke.width > 1,
        Lines::Axes { ranges, stroke } => ranges[0].is_some() && stroke.width > 1,
    };
    case.viewport.size.height == 1 && wide_vertical
}

#[test]
fn random_grids() {
    let mut checked = 0;
    for seed in 0..GRID_CASES {
        let mut random = Random(seed);
        let case = grid_case(&mut random);
        if has_no_direction(&case) {
            continue;
        }
        let context = format!("seed {seed}, {case:?}");
        let _named = Named(seed, &case);
        let area = canvas(case.window, &[case.viewport]);
        let (Some(past), Some(inside)) = (
            grid_reference(&case, area, 1, &context),
            grid_reference(&case, area, 0, &context),
        ) else {
            continue;
        };
        checked += 1;

        let built = Built::new(&case);
        let actual = built.draw(case.viewport, area);
        assert_picture(&actual, &[&past, &inside], "grid", &context);

        let small = built.draw(case.viewport, case.window);
        assert_part(&small, &actual, &context);

        // The same objects again, after another viewport
        let size = (random.int(1, 100), random.int(1, 100));
        built.draw(viewport(&mut random, case.window, size), area);
        let again = built.draw(case.viewport, area);
        let fresh = Built::new(&case).draw(case.viewport, area);
        assert_picture(&again, &[&fresh], "drawn again", &context);
    }
    println!("checked: {checked} of {GRID_CASES}");
    assert!(
        checked > GRID_CASES * 3 / 4,
        "only {checked} of the cases are checked"
    );
}
