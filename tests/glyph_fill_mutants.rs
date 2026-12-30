//! Axis and legend labels are drawn as solid rectangles. They must have the
//! pixels of `embedded_graphics::text::Text`, cover them with few fills, send
//! the target only areas that lie on it, and report its errors.
//!
//! Labels are drawn through `DefaultAxisRenderer::draw_label` (centred on an
//! alphabetic baseline) and `StandardLegendRenderer::render_entry` (left
//! aligned on a middle baseline, black, 25 px right of the entry's left).

use embedded_charts::axes::{traits::AxisRenderer, DefaultAxisRenderer};
use embedded_charts::error::ChartError;
use embedded_charts::legend::{
    traits::{LegendRenderer, StandardLegendRenderer},
    types::StandardLegendEntry,
    LegendEntryType,
};
use embedded_charts::style::LinePattern;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Alignment, Baseline, Text, TextStyle, TextStyleBuilder},
};
use std::collections::BTreeSet;

const INK: Rgb565 = Rgb565::BLACK;

/// Labels of up to 64 bytes, the most a legend entry holds.
const LABELS: [&str; 13] = [
    "",
    " ",
    "0",
    "-12.5",
    "1234567890",
    "1.0e-7",
    "gjpqy",
    "W@#_|[]{}",
    "Temp (C)",
    "é€\u{7f}",
    "a\nbc",
    "ab\r\ncd\r",
    "\n\n7",
];

/// A target that keeps the pixels of the label colour and what it was sent.
struct Frame {
    area: Rectangle,
    ink: BTreeSet<(i32, i32)>,
    /// Areas filled with the label colour.
    fills: Vec<Rectangle>,
    /// `draw_iter` pixels of the label colour.
    iter_pixels: usize,
    calls: usize,
    fail_at: Option<usize>,
}

impl Frame {
    fn new(area: Rectangle) -> Self {
        Self {
            area,
            ink: BTreeSet::new(),
            fills: Vec::new(),
            iter_pixels: 0,
            calls: 0,
            fail_at: None,
        }
    }

    fn call(&mut self) -> Result<(), ()> {
        self.calls += 1;
        match self.fail_at {
            Some(n) if self.calls > n => Err(()),
            _ => Ok(()),
        }
    }

    fn put(&mut self, p: Point, color: Rgb565) {
        if color == INK && self.area.contains(p) {
            self.ink.insert((p.x, p.y));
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
    type Error = ();

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, pixels: I) -> Result<(), ()> {
        self.call()?;
        for Pixel(p, color) in pixels {
            self.iter_pixels += usize::from(color == INK);
            self.put(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), ()> {
        self.call()?;
        if color == INK {
            self.fills.push(*area);
        }
        for p in area.points() {
            self.put(p, color);
        }
        Ok(())
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn axis_style() -> TextStyle {
    TextStyleBuilder::new()
        .baseline(Baseline::Alphabetic)
        .alignment(Alignment::Center)
        .build()
}

fn legend_style() -> TextStyle {
    TextStyleBuilder::new()
        .baseline(Baseline::Middle)
        .alignment(Alignment::Left)
        .build()
}

/// What `Text` leaves of `text` on a target covering `area`.
fn reference(text: &str, position: Point, style: TextStyle, area: Rectangle) -> Frame {
    let mut frame = Frame::new(area);
    let font = MonoTextStyle::new(&FONT_6X10, INK);
    Text::with_text_style(text, position, font, style)
        .draw(&mut frame)
        .unwrap();
    frame
}

fn draw_axis_label(text: &str, position: Point, frame: &mut Frame) -> Result<(), ChartError> {
    DefaultAxisRenderer::<Rgb565>::new().draw_label(text, position, frame)
}

/// Draws an entry whose label has its baseline point at `position`. The entry
/// is 11 px high, so the middle row is 5 below its top.
fn draw_legend_label(text: &str, position: Point, frame: &mut Frame) -> Result<(), ChartError> {
    let line = LegendEntryType::Line {
        color: Rgb565::RED,
        width: 1,
        pattern: LinePattern::Solid,
        marker: None,
    };
    let entry = StandardLegendEntry::new(text, line).unwrap();
    let bounds = Rectangle::new(position - Point::new(25, 5), Size::new(100, 11));
    StandardLegendRenderer::<Rgb565>::new().render_entry(&entry, bounds, frame)
}

type Draw = fn(&str, Point, &mut Frame) -> Result<(), ChartError>;

fn paths() -> [(&'static str, Draw, TextStyle); 2] {
    [
        ("axis", draw_axis_label, axis_style()),
        ("legend", draw_legend_label, legend_style()),
    ]
}

/// Draws `text` into `area` and compares it with `Text`.
fn check(path: (&str, Draw, TextStyle), text: &str, position: Point, area: Rectangle) {
    let (name, draw, style) = path;
    let context = format!("{name} {text:?} at {position:?} on {area:?}");
    let mut frame = Frame::new(area);
    draw(text, position, &mut frame).unwrap();
    let expected = reference(text, position, style, area);
    assert_eq!(frame.ink, expected.ink, "{context}");
    assert_eq!(frame.iter_pixels, 0, "{context}");
    for fill in &frame.fills {
        assert!(!fill.is_zero_sized(), "{context}: empty fill");
        assert_eq!(fill.intersection(&area), *fill, "{context}: off the target");
    }
}

/// Every label inside the target, across each of its edges and outside it,
/// with positive and with negative coordinates.
#[test]
fn labels_have_the_pixels_of_text_wherever_they_stand() {
    for area in [rect(10, 20, 50, 30), rect(-40, -25, 50, 30)] {
        let origin = area.top_left;
        for path in paths() {
            for text in LABELS {
                for dx in [-70, -31, -13, -5, -1, 0, 3, 20, 44, 47, 49, 50, 58, 90] {
                    for dy in [-25, -8, -3, 0, 4, 7, 15, 28, 30, 33, 36, 50] {
                        check(path, text, origin + Point::new(dx, dy), area);
                    }
                }
            }
        }
    }
}

/// A glyph of which a single pixel column or row is on the target still shows
/// what it has there.
#[test]
fn one_visible_pixel_of_a_glyph_is_drawn() {
    let area = rect(0, 0, 1, 1);
    let mut buffer = [0u8; 4];
    for c in (' '..='~').chain(['é', 'ß']) {
        let text: &str = c.encode_utf8(&mut buffer);
        for x in -7..=10 {
            for y in -12..=10 {
                check(
                    ("axis", draw_axis_label, axis_style()),
                    text,
                    Point::new(x, y),
                    area,
                );
            }
        }
    }
}

/// The set pixels of a glyph are covered by runs that extend over the rows
/// below, not by one fill for each row or pixel.
#[test]
fn glyphs_are_covered_by_merged_rectangles() {
    const FILLS: [(&str, usize); 14] = [
        ("", 0),
        (" ", 0),
        (".", 2),
        ("-", 1),
        ("|", 1),
        ("0", 8),
        ("1", 4),
        ("8", 7),
        ("i", 4),
        (":", 4),
        ("g", 6),
        ("-12.5", 21),
        ("gjpqy", 29),
        ("1234567890", 64),
    ];
    let area = rect(0, 0, 200, 40);
    for (name, draw, _) in paths() {
        let counts: Vec<_> = FILLS
            .iter()
            .map(|&(text, _)| {
                let mut frame = Frame::new(area);
                draw(text, Point::new(60, 20), &mut frame).unwrap();
                (text, frame.fills.len())
            })
            .collect();
        assert_eq!(counts, FILLS, "{name}");
    }
}

/// `draw_label` takes a label of any length or number of lines, so one whose
/// position is 128 px off the target can still reach it.
#[test]
fn a_long_axis_label_reaches_the_target_from_128_px_away() {
    let area = rect(10, 20, 50, 30);
    let path = ("axis", draw_axis_label as Draw, axis_style());
    let wide = "0123456789".repeat(6);
    let tall = "8\n".repeat(20);
    for (text, position) in [
        (&wide, Point::new(10 - 128, 35)),
        (&wide, Point::new(60 + 128, 35)),
        (&tall, Point::new(30, 20 - 128)),
    ] {
        assert!(
            !reference(text, position, axis_style(), area).ink.is_empty(),
            "{position:?} shows nothing"
        );
        check(path, text, position, area);
    }
}

/// Further than 128 px from the target an axis label is not drawn at all,
/// although one this long would reach it. This pins the early return, which no
/// label of the 16 characters it allows for can tell from drawing the text.
/// Update it if the margin is changed on purpose.
#[test]
fn an_axis_label_more_than_128_px_away_is_left_out() {
    let area = rect(10, 20, 50, 30);
    let wide = "0123456789".repeat(6);
    let tall = "8\n".repeat(20);
    for (text, position) in [
        (&wide, Point::new(10 - 129, 35)),
        (&wide, Point::new(60 + 129, 35)),
        (&tall, Point::new(30, 20 - 129)),
    ] {
        assert!(
            !reference(text, position, axis_style(), area).ink.is_empty(),
            "{position:?} would show nothing anyway"
        );
        let mut frame = Frame::new(area);
        draw_axis_label(text, position, &mut frame).unwrap();
        assert_eq!(frame.calls, 0, "{position:?}");
    }
}

/// The largest coordinate at which axis labels are drawn is 2^29.
#[test]
fn an_axis_label_at_the_coordinate_limit_is_drawn() {
    const LIMIT: i32 = 1 << 29;
    let path = ("axis", draw_axis_label as Draw, axis_style());
    check(
        path,
        "-12.5",
        Point::new(LIMIT, 10),
        rect(LIMIT - 30, 0, 60, 20),
    );
    check(
        path,
        "-12.5",
        Point::new(-LIMIT, 10),
        rect(-LIMIT - 30, 0, 60, 20),
    );
}

/// Whichever call fails, the error is returned and nothing more is sent.
#[test]
fn an_error_of_the_target_stops_the_label_and_is_returned() {
    let area = rect(0, 0, 100, 60);
    let position = Point::new(30, 20);
    for (name, draw, _) in paths() {
        let mut frame = Frame::new(area);
        draw("g1\n-.8", position, &mut frame).unwrap();
        let calls = frame.calls;
        assert!(frame.fills.len() > 10, "{name}");
        for n in 0..calls {
            let mut frame = Frame::new(area);
            frame.fail_at = Some(n);
            let result = draw("g1\n-.8", position, &mut frame);
            assert!(
                matches!(result, Err(ChartError::RenderingError)),
                "{name}: call {n} of {calls} failed, got {result:?}"
            );
            assert_eq!(frame.calls, n + 1, "{name}: drawing went on after {n}");
        }
    }
}
