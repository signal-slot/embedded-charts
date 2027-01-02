//! Labels of a linear axis obey `LabelStyle::alignment`.

use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, AxisStyle, AxisValue, LabelStyle, LinearAxis,
    TextAlignment, TickGenerator,
};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    text::{Alignment, Text},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: i32 = 200;
const H: i32 = 160;
const BACK: Rgb565 = Rgb565::new(3, 9, 5);
const VIEWPORT: Rectangle = Rectangle::new(Point::new(50, 40), Size::new(100, 80));

/// In-memory display; pixels outside it are dropped.
#[derive(Clone, PartialEq)]
struct Fb(Vec<Rgb565>);

impl Fb {
    fn new() -> Self {
        Self(vec![BACK; (W * H) as usize])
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

const SIDES: [(AxisOrientation, AxisPosition); 4] = [
    (AxisOrientation::Horizontal, AxisPosition::Bottom),
    (AxisOrientation::Horizontal, AxisPosition::Top),
    (AxisOrientation::Vertical, AxisPosition::Left),
    (AxisOrientation::Vertical, AxisPosition::Right),
];
const OFFSET: i32 = 12;
const PAIRS: [(TextAlignment, Alignment); 3] = [
    (TextAlignment::Start, Alignment::Left),
    (TextAlignment::Center, Alignment::Center),
    (TextAlignment::End, Alignment::Right),
];

/// Where the label of a tick at pixel `at` of an axis on this side goes.
fn position(side: AxisPosition, at: i32) -> Point {
    let (left, top) = (VIEWPORT.top_left.x, VIEWPORT.top_left.y);
    let (right, bottom) = (left + 99, top + 79);
    match side {
        AxisPosition::Bottom => Point::new(at, bottom + OFFSET),
        AxisPosition::Top => Point::new(at, top - OFFSET),
        AxisPosition::Left => Point::new(left - OFFSET, at),
        AxisPosition::Right => Point::new(right + OFFSET, at),
    }
}

/// An axis from 0 to 50 that draws its labels only.
fn axis(
    side: (AxisOrientation, AxisPosition),
    labels: LabelStyle<Rgb565>,
) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, 50.0, side.0, side.1)
        .show_line(false)
        .show_ticks(false)
        .with_style(
            AxisStyle::new()
                .with_label_offset(OFFSET as u32)
                .with_labels(labels),
        )
}

/// Text and position of each label.
fn labels(axis: &LinearAxis<f32, Rgb565>) -> Vec<(String, Point)> {
    let ticks = axis.tick_generator().generate_ticks(0.0, 50.0, 32);
    assert!(ticks.len() > 1);
    ticks
        .iter()
        .map(|tick| {
            let at = axis.transform_value(tick.value, VIEWPORT);
            (
                tick.label.as_ref().unwrap().to_string(),
                position(axis.position(), at),
            )
        })
        .collect()
}

#[test]
fn labels_start_end_or_are_centred_at_their_position() {
    for side in SIDES {
        for (alignment, expected) in PAIRS {
            let style = LabelStyle::new(Rgb565::WHITE).with_alignment(alignment);
            let axis = axis(side, style);
            let mut got = Fb::new();
            axis.draw(VIEWPORT, &mut got).unwrap();

            let mut want = Fb::new();
            let font = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
            for (text, position) in labels(&axis) {
                Text::with_alignment(&text, position, font, expected)
                    .draw(&mut want)
                    .unwrap();
            }
            assert!(want != Fb::new());
            assert!(got == want, "{side:?} {alignment:?}");
        }
    }
}

/// A value whose label has two lines of different length.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct TwoLines(f32);

impl core::fmt::Display for TwoLines {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl AxisValue for TwoLines {
    fn to_f32(self) -> f32 {
        self.0
    }
    fn from_f32(value: f32) -> Self {
        Self(value)
    }
    fn nice_step(range: Self) -> Self {
        Self(range.0 / 5.0)
    }
    fn format(&self) -> heapless::String<16> {
        "ab\ncdefg".try_into().unwrap()
    }
}

#[test]
fn each_line_of_a_label_is_aligned() {
    for side in SIDES {
        for (alignment, expected) in PAIRS {
            let style = LabelStyle::new(Rgb565::WHITE).with_alignment(alignment);
            let axis =
                LinearAxis::<TwoLines, Rgb565>::new(TwoLines(0.0), TwoLines(50.0), side.0, side.1)
                    .show_line(false)
                    .show_ticks(false)
                    .with_style(
                        AxisStyle::new()
                            .with_label_offset(OFFSET as u32)
                            .with_labels(style),
                    );
            let mut got = Fb::new();
            axis.draw(VIEWPORT, &mut got).unwrap();

            let mut want = Fb::new();
            let font = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
            let ticks = axis
                .tick_generator()
                .generate_ticks(TwoLines(0.0), TwoLines(50.0), 32);
            assert!(ticks.len() > 1);
            for tick in &ticks {
                let position = position(side.1, axis.transform_value(tick.value, VIEWPORT));
                Text::with_alignment("ab\ncdefg", position, font, expected)
                    .draw(&mut want)
                    .unwrap();
            }
            assert!(want != Fb::new());
            assert!(got == want, "{side:?} {alignment:?}");
        }
    }
}

/// A value whose label has 16 characters, the most a label can have.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
struct Wide(f32);

const WIDE: &str = "WWWWWWWWWWWWWWWW";

impl core::fmt::Display for Wide {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(WIDE)
    }
}

impl AxisValue for Wide {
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
        heapless::String::try_from(WIDE).unwrap()
    }
}

/// A label that starts or ends at its position reaches 96 pixels to one side:
/// it is drawn although its position is that far off the display.
#[test]
fn a_long_label_is_drawn_if_only_its_far_end_is_on_the_display() {
    for (alignment, expected, x) in [
        (TextAlignment::Start, Alignment::Left, -93),
        (TextAlignment::End, Alignment::Right, W + 93),
    ] {
        let style = LabelStyle::new(Rgb565::WHITE).with_alignment(alignment);
        let axis = LinearAxis::new(
            Wide(5.0),
            Wide(5.0),
            AxisOrientation::Vertical,
            AxisPosition::Left,
        )
        .show_line(false)
        .show_ticks(false)
        .with_style(AxisStyle::new().with_label_offset(0).with_labels(style));
        let mut got = Fb::new();
        let viewport = Rectangle::new(Point::new(x, 40), Size::new(100, 80));
        axis.draw(viewport, &mut got).unwrap();

        let mut want = Fb::new();
        let font = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
        let position = Point::new(x, axis.transform_value(Wide(5.0), viewport));
        Text::with_alignment(WIDE, position, font, expected)
            .draw(&mut want)
            .unwrap();
        assert!(want != Fb::new());
        assert!(got == want, "{alignment:?}");
    }
}
