//! The axis labels of a finished `LineChart`, read back from its pixels.

#![cfg(feature = "line")]

use embedded_charts::axes::{AxisOrientation, AxisPosition, AxisStyle, LabelStyle, LinearAxis};
use embedded_charts::prelude::*;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::Text,
};
use std::collections::BTreeSet;

const W: i32 = 400;
const H: i32 = 300;
/// Used by nothing but the labels.
const LABEL: Rgb565 = Rgb565::new(31, 0, 31);
const MARGINS: Margins = Margins {
    top: 20,
    right: 30,
    bottom: 40,
    left: 60,
};
/// Far enough from the axis that no label reaches into the plot area.
const LABEL_OFFSET: u32 = 24;
/// The x labels are below this row and the y labels above it.
const X_BAND_TOP: i32 = H - MARGINS.bottom as i32 + 8;
/// Every range the tests draw, so that any of its labels can be read.
const KNOWN: [&str; 17] = [
    "0", "1", "50", "100", "0.0", "0.5", "1.0", "0.00", "0.01", "0.02", "0.03", "0.04", "0.05",
    "0.2", "0.4", "0.6", "0.8",
];

/// In-memory display, black at the start; pixels outside it are dropped.
struct Fb(Vec<Rgb565>);

impl Fb {
    fn new() -> Self {
        Self(vec![Rgb565::BLACK; (W * H) as usize])
    }

    fn pixels(&self, color: Rgb565) -> BTreeSet<(i32, i32)> {
        (0..H)
            .flat_map(|y| (0..W).map(move |x| (x, y)))
            .filter(|&(x, y)| self.0[(y * W + x) as usize] == color)
            .collect()
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if (0..W).contains(&p.x) && (0..H).contains(&p.y) {
                self.0[(p.y * W + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

/// A line chart from `(min, min)` to `(max, max)` with `min..max` on both
/// axes, without axis lines and tick marks.
fn chart(min: f32, max: f32, show_labels: bool) -> Fb {
    let axis = |orientation, position| {
        let mut style = AxisStyle::new().with_labels(LabelStyle::new(LABEL));
        style.label_offset = LABEL_OFFSET;
        LinearAxis::<f32, Rgb565>::new(min, max, orientation, position)
            .with_style(style)
            .show_line(false)
            .show_ticks(false)
            .show_labels(show_labels)
    };
    let chart: LineChart<Rgb565> = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .margins(MARGINS)
        .with_x_axis(axis(AxisOrientation::Horizontal, AxisPosition::Bottom))
        .with_y_axis(axis(AxisOrientation::Vertical, AxisPosition::Left))
        .build()
        .unwrap();

    let mut data = StaticDataSeries::<Point2D, 256>::new();
    data.push(Point2D::new(min, min)).unwrap();
    data.push(Point2D::new(max, max)).unwrap();

    let mut fb = Fb::new();
    let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));
    chart
        .draw(&data, chart.config(), viewport, &mut fb)
        .unwrap();
    fb
}

/// `pixels` moved so that they start at row 0 and column 0.
fn shape(pixels: &[(i32, i32)]) -> BTreeSet<(i32, i32)> {
    let left = pixels.iter().map(|p| p.0).min().unwrap();
    let top = pixels.iter().map(|p| p.1).min().unwrap();
    pixels.iter().map(|p| (p.0 - left, p.1 - top)).collect()
}

/// The text `pixels` show: the one of [`KNOWN`] that draws the same shape.
fn read(pixels: &[(i32, i32)]) -> &'static str {
    let found = shape(pixels);
    KNOWN
        .into_iter()
        .find(|text| {
            let mut fb = Fb::new();
            Text::new(
                text,
                Point::new(10, 20),
                MonoTextStyle::new(&FONT_6X10, LABEL),
            )
            .draw(&mut fb)
            .unwrap();
            shape(&fb.pixels(LABEL).into_iter().collect::<Vec<_>>()) == found
        })
        .unwrap_or_else(|| panic!("unknown label with the pixels {found:?}"))
}

/// Cuts `pixels` where at least `gap` columns (or rows) are empty, and reads
/// each piece, from left to right (or top to bottom).
fn labels(
    mut pixels: Vec<(i32, i32)>,
    along: fn(&(i32, i32)) -> i32,
    gap: i32,
) -> Vec<&'static str> {
    pixels.sort_by_key(along);
    pixels
        .chunk_by(|a, b| along(b) - along(a) <= gap)
        .map(read)
        .collect()
}

/// The labels of the x axis from left to right, and those of the y axis from
/// bottom to top: both in the order of rising values.
fn axis_labels(fb: &Fb) -> (Vec<&'static str>, Vec<&'static str>) {
    let (x, y): (Vec<_>, Vec<_>) = fb
        .pixels(LABEL)
        .into_iter()
        .partition(|&(_, y)| y > X_BAND_TOP);
    // Within a label at most 5 columns are empty; a label is 10 rows high.
    let x = labels(x, |p| p.0, 6);
    let mut y = labels(y, |p| p.1, 2);
    y.reverse();
    (x, y)
}

#[test]
fn unit_range_shows_both_ends_and_the_middle() {
    let (x, y) = axis_labels(&chart(0.0, 1.0, true));
    for shown in [x, y] {
        let different: BTreeSet<_> = shown.iter().collect();
        assert!(different.len() >= 3, "{shown:?}");
        assert_eq!(different.len(), shown.len(), "{shown:?}");
        for text in ["0.0", "0.5", "1.0"] {
            assert!(shown.contains(&text), "{text} missing in {shown:?}");
        }
        assert!(shown.is_sorted(), "{shown:?}");
    }
}

#[test]
fn narrow_range_shows_hundredths() {
    let (x, y) = axis_labels(&chart(0.0, 0.05, true));
    let expected = ["0.00", "0.02", "0.04"];
    assert_eq!(x, expected);
    assert_eq!(y, expected);
}

#[test]
fn wide_range_shows_whole_numbers() {
    let (x, y) = axis_labels(&chart(0.0, 100.0, true));
    let expected = ["0", "50", "100"];
    assert_eq!(x, expected);
    assert_eq!(y, expected);
}

#[test]
fn labels_have_the_configured_color_on_black() {
    let fb = chart(0.0, 100.0, true);
    assert!(!fb.pixels(LABEL).is_empty());
    // Besides the labels there is only the background and the data line.
    for color in &fb.0 {
        assert!([Rgb565::BLACK, Rgb565::GREEN, LABEL].contains(color));
    }
}

#[test]
fn hidden_labels_leave_no_pixel() {
    let fb = chart(0.0, 1.0, false);
    assert!(!fb.pixels(Rgb565::GREEN).is_empty());
    assert!(fb.pixels(LABEL).is_empty());
}
