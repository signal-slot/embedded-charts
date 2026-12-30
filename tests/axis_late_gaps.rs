//! Tests for behaviour of linear axis ticks, tick labels and label drawing
//! that a mutation check found untested.
//!
//! Ticks and labels use `f32` and integer arithmetic only, so they are the
//! same on every maths backend. The powers behind logarithmic ticks are not:
//! those tests compare each label with the value of its own tick.

use std::collections::BTreeSet;

use embedded_charts::{
    axes::{
        traits::{AxisRenderer, AxisValue, TickGenerator},
        DefaultAxisRenderer, LinearTickGenerator, LogTickGenerator,
    },
    error::ChartError,
};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::{IntoStorage, Rgb565},
    prelude::*,
    primitives::Rectangle,
    text::{Alignment, Text},
};

/// Values and labels of the major ticks
fn ticks<T: AxisValue>(min: T, max: T, count: usize) -> Vec<(T, String)> {
    LinearTickGenerator::new(count)
        .generate_ticks(min, max, 32)
        .iter()
        .map(|tick| (tick.value, tick.label.as_ref().unwrap().to_string()))
        .collect()
}

fn values<T: AxisValue>(min: T, max: T, count: usize) -> Vec<T> {
    ticks(min, max, count).into_iter().map(|t| t.0).collect()
}

fn labels(min: f32, max: f32, count: usize) -> Vec<String> {
    ticks(min, max, count).into_iter().map(|t| t.1).collect()
}

// --- Drawing labels ---------------------------------------------------------

/// A display with any bounding box. Keeps the pixels inside it and counts all
/// that it is given, and those of them that did not come by `fill_solid`.
struct Display {
    area: Rectangle,
    shown: Vec<(Point, Rgb565)>,
    received: usize,
    not_filled: usize,
    broken: bool,
}

impl Display {
    fn new(area: Rectangle) -> Self {
        Self {
            area,
            shown: Vec::new(),
            received: 0,
            not_filled: 0,
            broken: false,
        }
    }

    fn receive(&mut self, point: Point, color: Rgb565) {
        self.received += 1;
        if self.area.contains(point) {
            self.shown.push((point, color));
        }
    }

    /// What the display shows, whatever the order it arrived in.
    fn pixel_set(&self) -> BTreeSet<(i32, i32, u16)> {
        self.shown
            .iter()
            .map(|&(p, c)| (p.x, p.y, c.into_storage()))
            .collect()
    }
}

impl Dimensions for Display {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = ();
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, pixels: I) -> Result<(), ()> {
        if self.broken {
            return Err(());
        }
        for Pixel(point, color) in pixels {
            self.not_filled += 1;
            self.receive(point, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), ()> {
        if self.broken {
            return Err(());
        }
        for point in area.points() {
            self.receive(point, color);
        }
        Ok(())
    }
}

/// Displays whose top left corner is, and is not, the origin
const AREAS: [Rectangle; 3] = [
    Rectangle::new(Point::new(0, 0), Size::new(160, 120)),
    Rectangle::new(Point::new(5000, 7000), Size::new(160, 120)),
    Rectangle::new(Point::new(-5000, -7000), Size::new(160, 120)),
];

const LONGEST: &str = "WWWWWWWWWWWWWWWW";

/// The part of a label that lies on the display is drawn, in black, and looks
/// like the text of embedded-graphics. It arrives only as solid fills that do
/// not leave the display.
#[test]
fn labels_across_the_edge_of_the_display_are_drawn() {
    let renderer = DefaultAxisRenderer::<Rgb565>::new();
    for area in AREAS {
        let (left, top) = (area.top_left.x, area.top_left.y);
        let (right, bottom) = (left + 160, top + 120);
        for position in [
            Point::new(left + 80, top + 60),
            Point::new(left - 45, top + 60),
            Point::new(right + 45, top + 60),
            Point::new(left + 80, top + 2),
            Point::new(left + 80, bottom + 5),
        ] {
            let mut display = Display::new(area);
            renderer
                .draw_label(LONGEST, position, &mut display)
                .unwrap();
            let mut wanted = Display::new(area);
            let style = MonoTextStyle::new(&FONT_6X10, Rgb565::BLACK);
            Text::with_alignment(LONGEST, position, style, Alignment::Center)
                .draw(&mut wanted)
                .unwrap();
            assert!(!wanted.shown.is_empty(), "{area:?} {position:?}");
            assert_eq!(
                display.pixel_set(),
                wanted.pixel_set(),
                "{area:?} {position:?}"
            );
            assert_eq!(display.not_filled, 0, "{area:?} {position:?}");
            assert_eq!(display.received, display.shown.len());
        }
    }
}

/// A label far away on any single side costs no pixel.
#[test]
fn labels_far_from_the_display_are_not_sent_to_it() {
    let renderer = DefaultAxisRenderer::<Rgb565>::new();
    for area in AREAS {
        let middle = area.center();
        for far in [1000, 100_000, 1 << 30] {
            for (dx, dy) in [(-far, 0), (far, 0), (0, -far), (0, far)] {
                let mut display = Display::new(area);
                let position = middle + Point::new(dx, dy);
                renderer
                    .draw_label(LONGEST, position, &mut display)
                    .unwrap();
                assert_eq!(display.received, 0, "{area:?} {position:?}");
            }
        }
    }
}

/// embedded-graphics overflows when it lays out text at the ends of `i32`,
/// also if the display claims to reach there.
#[test]
fn labels_at_the_ends_of_i32_do_not_overflow() {
    let renderer = DefaultAxisRenderer::<Rgb565>::new();
    for area in [
        Rectangle::new(Point::zero(), Size::new(u32::MAX, u32::MAX)),
        Rectangle::new(
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
        ),
    ] {
        for end in [i32::MIN, i32::MAX] {
            for position in [Point::new(end, 50), Point::new(50, end)] {
                let mut display = Display::new(area);
                renderer
                    .draw_label(LONGEST, position, &mut display)
                    .unwrap();
                assert_eq!(display.received, 0, "{position:?}");
            }
        }
    }
}

#[test]
fn a_label_that_cannot_be_drawn_is_a_rendering_error() {
    let mut display = Display::new(AREAS[0]);
    display.broken = true;
    let result = DefaultAxisRenderer::new().draw_label("1", Point::new(80, 60), &mut display);
    assert_eq!(result, Err(ChartError::RenderingError));
}

// --- Tick positions ---------------------------------------------------------

/// The wanted number of ticks counts on an axis wider than `f32::MAX` too.
#[test]
fn an_axis_wider_than_f32_max_has_the_wanted_step() {
    let values = values(f32::MIN, f32::MAX, 20);
    assert_eq!(values.len(), 13, "{values:?}");
    for pair in values.windows(2) {
        let step = pair[1] - pair[0];
        assert!((step - 5.0e37).abs() < 1.0e32, "{values:?}");
    }
}

/// The smallest step is the smallest `f32`.
#[test]
fn the_narrowest_axis_has_a_tick_at_every_f32() {
    let bits: Vec<u32> = values(0.0, f32::from_bits(8), 20)
        .into_iter()
        .map(f32::to_bits)
        .collect();
    assert_eq!(bits, [0, 1, 2, 3, 4, 5, 6, 7, 8]);
}

/// The value of a tick is found in two ways, below and above a tick number of
/// about 2^24. Both keep the ticks at multiples of the step and miss none.
#[test]
fn ticks_with_large_numbers_are_multiples_of_the_step() {
    // Numbers 13702290 and 13702291 of step 5e-7
    assert_eq!(
        values(6.851_145f32, 6.851_145_7, 3),
        [6.851_145, 6.851_145_5]
    );
    // Numbers around 16777215 of step 0.005
    assert_eq!(
        values(83_886.07f32, 83_886.086, 5),
        [83_886.07, 83_886.08, 83_886.086]
    );
    // Numbers around -77635430 of step 1e-7: the sign makes no difference
    assert_eq!(
        values(-7.763_543f32, -7.763_542_7, 5),
        [-7.763_543, -7.763_542_7]
    );
}

/// Where the first step leaves fewer than two ticks, the next smaller nice
/// step is tried, not one further down.
#[test]
fn a_finer_step_is_the_next_nice_one() {
    assert_eq!(values(0.0f32, 12_600.0, 2), [0.0, 10_000.0]);
    assert_eq!(values(-1, 13, 2), [0, 10]);
    // No step gives a second tick here, so the first step stays
    assert_eq!(labels(0.0, 0.0, 2), ["0"]);
}

/// A whole number of tens; other values are cut
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Tens(i32);

impl core::fmt::Display for Tens {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl AxisValue for Tens {
    fn to_f32(self) -> f32 {
        self.0 as f32
    }
    fn from_f32(value: f32) -> Self {
        Tens(value as i32 / 10 * 10)
    }
    fn nice_step(range: Self) -> Self {
        Self::from_f32(f32::nice_step(range.to_f32()))
    }
    fn format(&self) -> heapless::String<16> {
        self.0.format()
    }
}

/// A type outside the crate can cut every step it is offered to zero.
#[test]
fn an_axis_type_without_a_small_step_has_ticks_at_its_limits() {
    let values = values(Tens(10), Tens(30), 20);
    assert_eq!(values.first(), Some(&Tens(10)), "{values:?}");
    assert_eq!(values.last(), Some(&Tens(30)), "{values:?}");
}

/// `i32` that cuts the decimals off instead of rounding
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Cut(i32);

impl core::fmt::Display for Cut {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl AxisValue for Cut {
    fn to_f32(self) -> f32 {
        self.0 as f32
    }
    fn from_f32(value: f32) -> Self {
        Cut(value as i32)
    }
    fn nice_step(range: Self) -> Self {
        Self::from_f32(f32::nice_step(range.to_f32()))
    }
    fn format(&self) -> heapless::String<16> {
        self.0.format()
    }
}

/// The step 1 is not replaced by 0.5, which the type cuts to 0: that would
/// put ticks at both ends of an axis that runs backwards.
#[test]
fn a_step_that_the_axis_type_cuts_to_zero_is_not_used() {
    assert_eq!(values(Cut(10), Cut(0), 5), []);
    assert_eq!(values(Cut(0), Cut(3), 5), [Cut(0), Cut(1), Cut(2), Cut(3)]);
}

#[test]
fn ticks_of_limits_that_are_not_finite() {
    // Without a range the step is 1
    let values = values(0.0f32, f32::NAN, 5);
    assert_eq!(values[..3], [0.0, 1.0, 2.0]);
    assert!(values.iter().all(|value| value.is_finite()));
    for (value, text) in [(f32::INFINITY, "inf"), (f32::NEG_INFINITY, "-inf")] {
        for label in labels(value, value, 2) {
            assert_eq!(label, text);
        }
    }
}

// --- Labels of linear axes --------------------------------------------------

/// Nine decimals are the most of a plain label.
#[test]
fn labels_with_nine_decimals_are_plain() {
    assert_eq!(labels(0.0, 3.0e-9, 3), ["0.000000000", "0.000000002"]);
}

/// A step above the decade of the tick leaves one digit.
#[test]
fn labels_with_an_exponent_have_the_digits_of_the_step() {
    assert_eq!(labels(0.0, 1.65e-31, 2), ["0", "1e-31"]);
    assert_eq!(
        labels(3.0e-7, 3.000_002e-7, 3),
        ["3e-7", "3.000001e-7", "3.000002e-7"]
    );
    // Below zero as above it
    let mirrored: Vec<String> = labels(3.4546e9, 3.454_64e9, 10)
        .iter()
        .rev()
        .map(|label| format!("-{label}"))
        .collect();
    assert_eq!(labels(-3.454_64e9, -3.4546e9, 10), mirrored);
}

/// Labels change to the exponent form at 2^31, and there they still have the
/// digits of the step.
#[test]
fn labels_on_both_sides_of_2_pow_31() {
    let labels = labels(2_147_483_520.0, 2_147_483_648.0, 9);
    assert_eq!(labels.len(), 2, "{labels:?}");
    assert_eq!(labels[0], "2147483520");
    assert!(labels[1].ends_with("e9"), "{labels:?}");
    let shown: f64 = labels[1].parse().unwrap();
    assert!((shown - 2_147_483_648.0).abs() < 100.0, "{labels:?}");
}

/// `f32` has at most nine digits.
#[test]
fn labels_have_at_most_nine_digits() {
    for value in [9.0e9f32, 3.355_46e9, -7.0e18] {
        for label in labels(value, value, 6) {
            let number = label.split('e').next().unwrap();
            let digits = number.chars().filter(char::is_ascii_digit).count();
            assert!(digits <= 9, "{label}");
        }
    }
}

#[test]
fn format_at_the_limits_of_its_forms() {
    for (value, text) in [
        (99_999.2f32, "99999.2"),
        (2_147_483_520.0, "2147483520"),
        (2_147_483_648.0, "2.14748e9"),
        (4.0e-39, "4e-39"),
    ] {
        assert_eq!(value.format().as_str(), text, "{value:e}");
    }
}

/// The powers of ten end at 1e38, so smaller values take another way.
#[test]
fn nice_step_around_1e_38() {
    for (range, step) in [
        (1.0e-38f32, 1.0e-38f32),
        (-1.0e-38, 1.0e-38),
        (9.0e-39, 1.0e-38),
        (4.0e-39, 5.0e-39),
    ] {
        assert_eq!(f32::nice_step(range), step, "{range:e}");
    }
}

// --- Labels of logarithmic axes ---------------------------------------------

/// Values and labels of all powers of `base` between the limits
fn powers(base: f32, min: f32, max: f32) -> Vec<(f32, String)> {
    LogTickGenerator::with_base(base)
        .generate_ticks(min, max, 32)
        .iter()
        .map(|tick| (tick.value, tick.label.as_ref().unwrap().to_string()))
        .collect()
}

/// Below 1 a label has two digits, rounded.
#[test]
fn log_tick_labels_below_one_have_two_digits() {
    let mut count = 0;
    for (base, min) in [(2.0, 9.0e-4), (3.0, 1.0e-9), (7.0, 1.0e-9)] {
        for (value, label) in powers(base, min, 0.9) {
            // Halves are rounded up here, but to even by `format!`
            if [0.5, 0.25, 0.125, 0.0625].contains(&value) {
                continue;
            }
            let shown: f64 = label.parse().unwrap();
            let wanted: f64 = format!("{value:.1e}").parse().unwrap();
            assert_eq!(shown, wanted, "{label:?} for {value:e}");
            count += 1;
        }
    }
    assert!(count >= 5, "only {count} ticks");
}

/// From 1 to 1000 the decimals are cut off, and only from 1000 on a label
/// counts thousands.
#[test]
fn log_tick_labels_from_one_to_a_thousand_are_whole() {
    let mut count = 0;
    for base in [core::f32::consts::E, 18.4, 999.5] {
        for (value, label) in powers(base, 0.99, 999.9) {
            assert_eq!(label, (value as i32).to_string(), "{value}");
            count += 1;
        }
    }
    assert!(count >= 5, "only {count} ticks");
}
