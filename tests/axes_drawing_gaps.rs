//! Pixels of the axis lines, where the labels stand, and tick values that no
//! other test checks. `axes_value_gaps.rs` has the ranges and scales.
//!
//! Expected values come from the documentation or from exact arithmetic, and
//! hold for every maths backend. The section at the end pins today's results
//! where the documentation leaves them open: update those values when the
//! behaviour changes on purpose.

use embedded_charts::axes::{
    range::{calculate_nice_range, RangeCalculationConfig},
    traits::{Axis, AxisRenderer, AxisValue, TickGenerator},
    AxisConfig, AxisOrientation, AxisPosition, AxisStyle, DefaultAxisRenderer, LinearAxis,
    LinearTickGenerator, LogTickGenerator,
};
use embedded_charts::style::LineStyle;
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};
use std::collections::BTreeSet;

/// Value and kind of each tick, `true` for a major one.
fn ticks<T: AxisValue>(
    generator: &LinearTickGenerator,
    min: T,
    max: T,
    max_ticks: usize,
) -> Vec<(f32, bool)> {
    let ticks = generator.generate_ticks(min, max, max_ticks);
    ticks
        .iter()
        .map(|t| (t.value.to_f32(), t.is_major))
        .collect()
}

// Linear ticks.

/// `f32` holds only even numbers here, so a minor tick can fall on the next
/// major one. It is left out. Those that fall on the major tick before them
/// stand on the same pixel: the generator gives all of them or none.
#[test]
fn a_minor_tick_that_rounds_onto_the_next_major_tick_is_left_out() {
    let start = 16_777_216.0f32;
    let generator = LinearTickGenerator::new(5).with_minor_ticks(3);
    // Minor ticks at 0.5, 1 and 1.5 after each major one; halves round to even.
    let got: Vec<_> = ticks(&generator, start, start + 8.0, 32)
        .into_iter()
        .map(|(value, major)| (value - start, major))
        .collect();
    let minor = |value| (value, false);
    let major = |value| (value, true);
    let with_repeats = [
        major(0.0),
        minor(0.0),
        minor(0.0),
        major(2.0),
        minor(2.0),
        major(4.0),
        minor(4.0),
        minor(4.0),
        major(6.0),
        minor(6.0),
        major(8.0),
    ];
    let majors_only = [0.0, 2.0, 4.0, 6.0, 8.0].map(major);
    assert!(got == with_repeats || got == majors_only, "{got:?}");
}

/// An axis value stored in whole thousands, so a step below 1000 is lost.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Thousands(i32);

impl core::fmt::Display for Thousands {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}k", self.0)
    }
}

impl AxisValue for Thousands {
    fn to_f32(self) -> f32 {
        self.0 as f32 * 1000.0
    }
    fn from_f32(value: f32) -> Self {
        Self((value / 1000.0) as i32)
    }
    fn nice_step(range: Self) -> Self {
        range
    }
    fn format(&self) -> heapless::String<16> {
        heapless::String::new()
    }
}

/// "The step was unusable: a tick at `min` and, if different, at `max`."
#[test]
fn an_axis_whose_step_cannot_be_represented_has_a_tick_at_each_end() {
    let generator = LinearTickGenerator::new(5);
    let got = |min, max| ticks(&generator, Thousands(min), Thousands(max), 32);
    assert_eq!(got(1, 2), [(1000.0, true), (2000.0, true)]);
    assert_eq!(got(3, 3), [(3000.0, true)]);
}

// Logarithmic ticks.

/// Also where the powers go beyond the numbers of the backend.
#[test]
fn logarithmic_ticks_ascend() {
    for (min, max) in [(1.0, 1.0e9), (0.5, 5.0e30), (1.0e-30, 5.0), (3.0, f32::MAX)] {
        let ticks = LogTickGenerator::new().generate_ticks(min, max, 32);
        let values: Vec<f32> = ticks.iter().map(|t| t.value).collect();
        assert!(values.windows(2).all(|w| w[0] < w[1]), "{values:?}");
    }
}

// Axis limits.

#[track_caller]
fn assert_range(got: (f32, f32), expected: (f32, f32)) {
    let slack = (expected.1 - expected.0).abs() * 1e-5;
    assert!(
        (got.0 - expected.0).abs() <= slack && (got.1 - expected.1).abs() <= slack,
        "{got:?} is not {expected:?}"
    );
}

/// The margin factor moves a negative minimum away from zero; the limit above
/// the data is a whole number of steps from there.
#[test]
fn negative_data_gets_its_margin() {
    let config = RangeCalculationConfig::new().with_negative_margin(1.5);
    assert_range(calculate_nice_range(-10.0, 35.0, config), (-15.0, 35.0));
    assert_range(calculate_nice_range(-20.0, -5.0, config), (-30.0, -5.0));
}

// Drawing.

/// Remembers every pixel it is given, also those outside its area.
struct Canvas {
    area: Rectangle,
    pixels: BTreeSet<(i32, i32)>,
}

impl Canvas {
    fn new(area: Rectangle) -> Self {
        Self {
            area,
            pixels: BTreeSet::new(),
        }
    }

    /// So large that nothing drawn here is cut.
    fn unbounded() -> Self {
        Self::new(rect(-50_000, -50_000, 100_000, 100_000))
    }
}

impl Dimensions for Canvas {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.pixels
            .extend(pixels.into_iter().map(|p| (p.0.x, p.0.y)));
        Ok(())
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// The pixels of a line drawn by the default renderer into `area`.
fn line(area: Rectangle, start: (i32, i32), end: (i32, i32), width: u32) -> BTreeSet<(i32, i32)> {
    let mut canvas = Canvas::new(area);
    let style = LineStyle::solid(Rgb565::RED).width(width);
    DefaultAxisRenderer::new()
        .draw_axis_line(start.into(), end.into(), &style, &mut canvas)
        .unwrap();
    canvas.pixels
}

/// The pixels embedded-graphics gives the same line.
fn plain_line(start: (i32, i32), end: (i32, i32), width: u32) -> BTreeSet<(i32, i32)> {
    let mut canvas = Canvas::unbounded();
    Line::new(start.into(), end.into())
        .into_styled(PrimitiveStyle::with_stroke(Rgb565::RED, width))
        .draw(&mut canvas)
        .unwrap();
    canvas.pixels
}

/// A line is cut to the target grown by half the stroke and one pixel on every
/// side. What is left are exactly the pixels of the whole line there, and a
/// line that misses the grown area is not drawn.
#[test]
fn horizontal_and_vertical_lines_are_cut_beside_the_target() {
    let area = rect(10, -20, 5, 4);
    for width in 1..=4 {
        let pad = width as i32 / 2 + 1;
        let (columns, rows) = (10 - pad..=14 + pad, -20 - pad..=-17 + pad);
        let check =
            |start: (i32, i32), end: (i32, i32), hit: bool, along: fn(&(i32, i32)) -> i32| {
                let range = if start.1 == end.1 { &columns } else { &rows };
                let mut expected = plain_line(start, end, width);
                expected.retain(|p| hit && range.contains(&along(p)));
                let mut got = line(area, start, end, width);
                let left: BTreeSet<_> = expected.iter().map(along).collect();
                if left.len() == 1 && start != end {
                    // Cut to a single pixel beside the target, a line has lost its
                    // direction, which decides where a thick stroke goes.
                    assert!(!got.is_empty());
                    let visible = |p: &(i32, i32)| area.contains(Point::new(p.0, p.1));
                    got.retain(visible);
                    expected.retain(visible);
                }
                assert_eq!(got, expected, "{start:?} to {end:?}, width {width}");
            };
        for a in -7..=11 {
            for b in -7..=11 {
                for across in -6..=10 {
                    let (x, y) = (10 + across, across - 20);
                    check((10 + a, y), (10 + b, y), rows.contains(&y), |p| p.0);
                    if a != b {
                        check((x, a - 20), (x, b - 20), columns.contains(&x), |p| p.1);
                    }
                }
            }
        }
    }
}

/// Diagonal lines keep their course when they are cut: within one pixel of the
/// exact line, without a gap, and nothing further out than the grown target.
#[test]
fn diagonal_lines_are_cut_beside_the_target() {
    let area = rect(100, -60, 30, 20);
    let (left, right, top, bottom) = (99, 130, -61, -40);
    let ends = [
        (0, -160),
        (110, -200),
        (240, -130),
        (300, -52),
        (215, 40),
        (117, 90),
        (-20, 10),
        (-90, -47),
        (104, -57),
        (127, -43),
    ];
    for start in ends {
        for end in ends {
            let (dx, dy) = (f64::from(end.0 - start.0), f64::from(end.1 - start.1));
            if dx == 0.0 || dy == 0.0 {
                continue;
            }
            let case = format!("{start:?} to {end:?}");
            let got = line(area, start, end, 1);
            let length = dx.hypot(dy);
            for &(x, y) in &got {
                let (px, py) = (f64::from(x - start.0), f64::from(y - start.1));
                assert!(
                    (px * dy - py * dx).abs() / length <= 1.1,
                    "{case}: {x}, {y}"
                );
                assert!(
                    (left..=right).contains(&x) && (top..=bottom).contains(&y),
                    "{case}: {x}, {y}"
                );
            }
            // Every pixel of the whole line in the target has one of the cut
            // line on or next to it.
            for (x, y) in plain_line(start, end, 1) {
                if area.contains(Point::new(x, y)) {
                    let near = |p: &(i32, i32)| (p.0 - x).abs() <= 1 && (p.1 - y).abs() <= 1;
                    assert!(got.iter().any(near), "{case}: {x}, {y}");
                }
            }
        }
    }
}

/// "An end inside the area is kept as it is, so a line that needs no clipping
/// is drawn exactly as before." The grown area belongs to that.
#[test]
fn diagonal_lines_inside_the_grown_target_are_not_changed() {
    let area = rect(100, -60, 30, 20);
    for (start, end) in [
        ((99, -61), (130, -40)),
        ((130, -40), (99, -61)),
        ((99, -40), (130, -61)),
        ((130, -61), (99, -40)),
        ((104, -57), (111, -43)),
        ((120, -45), (102, -50)),
    ] {
        assert_eq!(line(area, start, end, 1), plain_line(start, end, 1));
    }
}

/// A line that only touches a corner of the grown area does not miss it.
#[test]
fn a_diagonal_line_that_touches_the_grown_target_is_one_pixel() {
    let area = rect(100, -60, 30, 20);
    for (corner, away) in [
        ((99, -61), (-7, -9)),
        ((130, -61), (7, -9)),
        ((99, -40), (-7, 9)),
        ((130, -40), (7, 9)),
    ] {
        let outside = (corner.0 + away.0, corner.1 + away.1);
        let corner_only = BTreeSet::from([corner]);
        assert_eq!(line(area, corner, outside, 1), corner_only);
        assert_eq!(line(area, outside, corner, 1), corner_only);
        // One pixel further out it is gone.
        for (dx, dy) in [(away.0.signum(), 0), (0, away.1.signum())] {
            let near = (corner.0 + dx, corner.1 + dy);
            let far = (outside.0 + dx, outside.1 + dy);
            assert_eq!(line(area, near, far, 1), BTreeSet::new());
            assert_eq!(line(area, far, near, 1), BTreeSet::new());
        }
    }
}

/// embedded-graphics squares `2 * (width + 2) * length` in `i32`. A stroke for
/// which that does not fit is halved until it does.
#[test]
fn a_diagonal_stroke_is_halved_until_embedded_graphics_can_draw_it() {
    // Length 500: (2 * 46 * 500)^2 fits into an i32, (2 * 47 * 500)^2 does not.
    let (start, end) = ((0, 0), (300, 400));
    let area = Canvas::unbounded().area;
    for (width, drawn) in [(1, 1), (7, 7), (44, 44), (45, 22), (90, 22), (177, 44)] {
        let same = line(area, start, end, width) == plain_line(start, end, drawn);
        assert!(same, "width {width} is not drawn as {drawn}");
    }
    // Even a width of 1 does not fit, but the line is drawn.
    let (start, end) = ((-6000, -4500), (6000, 4500));
    for width in [1, 2, 40_000] {
        let same = line(area, start, end, width) == plain_line(start, end, 1);
        assert!(same, "width {width} is not drawn as 1");
    }
}

fn draw_label(area: Rectangle, x: i32, y: i32) -> bool {
    let mut canvas = Canvas::new(area);
    DefaultAxisRenderer::<Rgb565>::new()
        .draw_label("8", Point::new(x, y), &mut canvas)
        .unwrap();
    !canvas.pixels.is_empty()
}

/// "Skips a label that lies more than 128 px outside the target or beyond
/// ±2^29."
#[test]
fn labels_far_from_the_target_are_skipped() {
    let area = rect(1000, -500, 30, 20);
    let (left, right, top, bottom) = (872, 1158, -628, -352);
    for (x, y) in [(left, -490), (right, -490), (1010, top), (1010, bottom)] {
        assert!(draw_label(area, x, y), "{x}, {y}");
    }
    for (x, y) in [
        (left - 1, -490),
        (right + 1, -490),
        (1010, top - 1),
        (1010, bottom + 1),
    ] {
        assert!(!draw_label(area, x, y), "{x}, {y}");
    }

    let limit = 1 << 29;
    for (x, y) in [(limit, 0), (-limit, 0), (0, limit), (0, -limit)] {
        let area = rect(x - 5, y - 5, 10, 10);
        assert!(draw_label(area, x, y), "{x}, {y}");
        let (x, y) = (x + x.signum(), y + y.signum());
        assert!(!draw_label(area, x, y), "{x}, {y}");
    }
}

// Linear axes.

type TestAxis = LinearAxis<f32, Rgb565>;

const HORIZONTAL: AxisOrientation = AxisOrientation::Horizontal;
const VERTICAL: AxisOrientation = AxisOrientation::Vertical;

#[test]
fn a_configuration_has_one_orientation() {
    for (orientation, horizontal) in [(HORIZONTAL, true), (VERTICAL, false)] {
        let config = AxisConfig::new(0.0, 1.0, orientation, AxisPosition::Left);
        assert_eq!(config.is_horizontal(), horizontal);
        assert_eq!(config.is_vertical(), !horizontal);
    }
}

/// The labels stand `label_offset` outside the edge that `AxisPosition` names.
#[test]
fn labels_stand_on_the_outer_side_of_the_axis() {
    let viewport = rect(200, 300, 101, 51);
    let extent = |orientation, position| {
        let mut canvas = Canvas::unbounded();
        TestAxis::new(0.0, 10.0, orientation, position)
            .with_style(AxisStyle::new().with_label_offset(40))
            .show_line(false)
            .show_ticks(false)
            .draw(viewport, &mut canvas)
            .unwrap();
        let along = |p: &(i32, i32)| if orientation == HORIZONTAL { p.1 } else { p.0 };
        let cells: Vec<_> = canvas.pixels.iter().map(along).collect();
        (*cells.iter().min().unwrap(), *cells.iter().max().unwrap())
    };
    // The text is centred on its position, and its baseline is there: within
    // 10 px of it either way.
    for (orientation, position, expected) in [
        (HORIZONTAL, AxisPosition::Bottom, 350 + 40),
        (HORIZONTAL, AxisPosition::Top, 300 - 40),
        (VERTICAL, AxisPosition::Left, 200 - 40),
        (VERTICAL, AxisPosition::Right, 300 + 40),
        // "Default to bottom for horizontal axis", "left for vertical axis"
        (HORIZONTAL, AxisPosition::Left, 350 + 40),
        (HORIZONTAL, AxisPosition::Right, 350 + 40),
        (VERTICAL, AxisPosition::Bottom, 200 - 40),
        (VERTICAL, AxisPosition::Top, 200 - 40),
    ] {
        let (min, max) = extent(orientation, position);
        assert!(
            min >= expected - 10 && max <= expected + 10,
            "{orientation:?} {position:?}: {min}..{max}, not about {expected}"
        );
    }
}

/// Without a width the whole range is one value, in the middle.
#[test]
fn a_range_without_a_width_is_drawn_in_the_middle() {
    let viewport = rect(200, -300, 101, 51);
    let axis = TestAxis::new(5.0, 5.0, HORIZONTAL, AxisPosition::Bottom);
    assert_eq!(axis.transform_value(5.0, viewport), 250);
    let axis = TestAxis::new(5.0, 5.0, VERTICAL, AxisPosition::Left);
    assert_eq!(axis.transform_value(5.0, viewport), -275);
}

#[test]
fn the_required_space_is_the_sum_of_the_visible_parts() {
    let style = || {
        let mut style = AxisStyle::new().with_label_offset(7);
        style.axis_line.width = 3;
        style.major_ticks.length = 10;
        style.minor_ticks.length = 5;
        style.labels.font_size = 12;
        style
    };
    let axis = |style| TestAxis::new(0.0, 10.0, HORIZONTAL, AxisPosition::Bottom).with_style(style);
    assert_eq!(axis(style()).required_space(), 3 + 10 + 7 + 12);
    assert_eq!(axis(style()).show_labels(false).required_space(), 3 + 10);
    let mut hidden = style();
    hidden.labels.visible = false;
    assert_eq!(axis(hidden).required_space(), 3 + 10);
    assert_eq!(axis(style()).show_ticks(false).required_space(), 3 + 7 + 12);
    assert_eq!(axis(style()).style().label_offset, 7);
}

// Pins of today's results, which the documentation leaves open.

mod pinned {
    use super::*;

    /// A range without a width has a tick there if a step tried has a multiple
    /// at that value: always at 5, and at 5.5 only where steps below 1 are
    /// tried. A range of a few `f32` values has a tick at least at its start.
    #[test]
    fn ticks_of_ranges_without_a_usable_width() {
        let generator = LinearTickGenerator::new(5);
        assert_eq!(ticks(&generator, 5.0f32, 5.0, 32), [(5.0, true)]);
        let half = ticks(&generator, 5.5f32, 5.5, 32);
        assert!(half.is_empty() || half == [(5.5, true)], "{half:?}");

        let (min, max) = (2.0e-6f32, 2.0e-6 + 1.0e-12);
        let tiny = ticks(&generator, min, max, 32);
        assert_eq!(tiny.first(), Some(&(min, true)), "{tiny:?}");
        assert!(tiny.iter().all(|t| t.1 && t.0 <= max), "{tiny:?}");
        assert!(tiny.windows(2).all(|w| w[0].0 < w[1].0), "{tiny:?}");
    }
}
