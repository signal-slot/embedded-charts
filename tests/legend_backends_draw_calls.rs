//! Draw-call counts of legend renders, pinned for every math backend.
//!
//! Legends draw no chart data, so their draw-call counts must be identical
//! under every math backend; each backend feature asserts its own exact pins
//! anyway (the pins are chosen with the same precedence as the crate,
//! `floating-point` > `libm-math` > `fixed-point` > `cordic-math` >
//! `integer-math`, so under `--all-features` the floating-point pins apply).
//! No axes and no grid are involved: only legends are drawn. Run with
//! `--nocapture` for the numbers.

#![allow(dead_code, unused_imports)]

use embedded_charts::{
    legend::{
        traits::{DefaultLegendRenderer, LegendRenderer},
        types::LegendEntryType,
        DefaultLegend, LegendBuilder, LegendOrientation, LegendPosition, LegendStyle,
        StandardLegend, StandardLegendBuilder, StandardLegendRenderer,
    },
    style::LinePattern,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Counts calls; draws nothing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    /// `draw_iter` calls that carried exactly one pixel.
    draw_iter_single_calls: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

/// (draw_iter calls, draw_iter pixels, single-pixel draw_iter calls,
///  fill_contiguous calls, fill_contiguous pixels, fill_solid calls,
///  fill_solid pixels)
type Pins = (usize, usize, usize, usize, usize, usize, usize);

struct CountingTarget<C> {
    size: Size,
    counts: Counts,
    _c: core::marker::PhantomData<C>,
}

impl<C> CountingTarget<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            size: Size::new(w, h),
            counts: Counts::default(),
            _c: core::marker::PhantomData,
        }
    }
}

impl<C> OriginDimensions for CountingTarget<C> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<C: PixelColor> DrawTarget for CountingTarget<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        let n = pixels.into_iter().count();
        self.counts.draw_iter_calls += 1;
        self.counts.draw_iter_pixels += n;
        if n == 1 {
            self.counts.draw_iter_single_calls += 1;
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_contiguous_calls += 1;
        self.counts.fill_contiguous_pixels += colors
            .into_iter()
            .count()
            .min((area.size.width * area.size.height) as usize);
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

fn full(w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(w, h))
}

const LABELS: [&str; 3] = ["Alpha", "Beta", "Gamma"];

fn entry<C: PixelColor + From<Rgb565>>(i: usize) -> LegendEntryType<C> {
    match i {
        0 => LegendEntryType::Line {
            color: C::from(Rgb565::RED),
            width: 2,
            pattern: LinePattern::Solid,
            marker: None,
        },
        1 => LegendEntryType::Bar {
            color: C::from(Rgb565::GREEN),
            border_color: None,
            border_width: 0,
        },
        _ => LegendEntryType::Pie {
            color: C::from(Rgb565::BLUE),
            border_color: None,
            border_width: 0,
        },
    }
}

fn pins_of(c: &Counts) -> Pins {
    (
        c.draw_iter_calls,
        c.draw_iter_pixels,
        c.draw_iter_single_calls,
        c.fill_contiguous_calls,
        c.fill_contiguous_pixels,
        c.fill_solid_calls,
        c.fill_solid_pixels,
    )
}

fn report(name: &str, c: &Counts) {
    eprintln!(
        "{name}: draw_iter(calls={}, pixels={}, single={}) fill_contiguous(calls={}, pixels={}) fill_solid(calls={}, pixels={})",
        c.draw_iter_calls, c.draw_iter_pixels, c.draw_iter_single_calls,
        c.fill_contiguous_calls, c.fill_contiguous_pixels, c.fill_solid_calls,
        c.fill_solid_pixels
    );
}

fn check(name: &str, c: &Counts, pins: Pins) {
    report(name, c);
    assert_eq!(
        pins_of(c),
        pins,
        "{name}: draw-call counts differ from pins"
    );
}

// ---------------------------------------------------------------- scenarios

const W: u32 = 120;
const H: u32 = 80;

/// Standard legend, three entries (line, bar, pie), vertical, default style.
fn standard_vertical() -> StandardLegend<Rgb565> {
    let mut b = StandardLegendBuilder::<Rgb565>::new()
        .orientation(LegendOrientation::Vertical)
        .position(LegendPosition::TopRight);
    for (i, label) in LABELS.iter().enumerate() {
        b = b.add_entry(label, entry(i)).unwrap();
    }
    b.build().unwrap()
}

/// Standard legend, three entries, horizontal, default style.
/// The third entry does not fit the 120 px width and is left out.
fn standard_horizontal() -> StandardLegend<Rgb565> {
    let mut b = StandardLegendBuilder::<Rgb565>::new()
        .orientation(LegendOrientation::Horizontal)
        .position(LegendPosition::Bottom);
    for (i, label) in LABELS.iter().enumerate() {
        b = b.add_entry(label, entry(i)).unwrap();
    }
    b.build().unwrap()
}

/// Standard legend, vertical, with a filled background (no border).
fn standard_filled_bg() -> StandardLegend<Rgb565> {
    let mut style = LegendStyle::<Rgb565>::new();
    style.background.color = Some(Rgb565::new(28, 56, 28));
    let mut b = StandardLegendBuilder::<Rgb565>::new()
        .orientation(LegendOrientation::Vertical)
        .position(LegendPosition::Left)
        .style(style);
    for (i, label) in LABELS.iter().enumerate() {
        b = b.add_entry(label, entry(i)).unwrap();
    }
    b.build().unwrap()
}

/// Default legend, three entries, vertical.
fn default_legend() -> DefaultLegend<Rgb565> {
    let mut l = DefaultLegend::<Rgb565>::new(LegendPosition::Top);
    for (i, label) in LABELS.iter().enumerate() {
        l.add_entry(label, entry(i)).unwrap();
    }
    l
}

fn render_standard(legend: &StandardLegend<Rgb565>) -> Counts {
    let mut t = CountingTarget::<Rgb565>::new(W, H);
    StandardLegendRenderer::<Rgb565>::new()
        .render(legend, full(W, H), &mut t)
        .unwrap();
    t.counts
}

fn render_default(legend: &DefaultLegend<Rgb565>) -> Counts {
    let mut t = CountingTarget::<Rgb565>::new(W, H);
    DefaultLegendRenderer::<Rgb565>::new()
        .render(legend, full(W, H), &mut t)
        .unwrap();
    t.counts
}

// ---------------------------------------------------------------- pins

#[cfg(feature = "floating-point")]
mod pins {
    use super::Pins;
    pub const STD_VERTICAL: Pins = (14, 200, 0, 0, 0, 3, 401);
    pub const STD_HORIZONTAL: Pins = (9, 129, 0, 0, 0, 2, 209);
    pub const STD_FILLED_BG: Pins = (14, 200, 0, 0, 0, 4, 10001);
    pub const DEFAULT: Pins = (14, 200, 0, 0, 0, 3, 401);
}

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
mod pins {
    use super::Pins;
    pub const STD_VERTICAL: Pins = (14, 200, 0, 0, 0, 3, 401);
    pub const STD_HORIZONTAL: Pins = (9, 129, 0, 0, 0, 2, 209);
    pub const STD_FILLED_BG: Pins = (14, 200, 0, 0, 0, 4, 10001);
    pub const DEFAULT: Pins = (14, 200, 0, 0, 0, 3, 401);
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
mod pins {
    use super::Pins;
    pub const STD_VERTICAL: Pins = (14, 200, 0, 0, 0, 3, 401);
    pub const STD_HORIZONTAL: Pins = (9, 129, 0, 0, 0, 2, 209);
    pub const STD_FILLED_BG: Pins = (14, 200, 0, 0, 0, 4, 10001);
    pub const DEFAULT: Pins = (14, 200, 0, 0, 0, 3, 401);
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
mod pins {
    use super::Pins;
    pub const STD_VERTICAL: Pins = (14, 200, 0, 0, 0, 3, 401);
    pub const STD_HORIZONTAL: Pins = (9, 129, 0, 0, 0, 2, 209);
    pub const STD_FILLED_BG: Pins = (14, 200, 0, 0, 0, 4, 10001);
    pub const DEFAULT: Pins = (14, 200, 0, 0, 0, 3, 401);
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
mod pins {
    use super::Pins;
    pub const STD_VERTICAL: Pins = (14, 200, 0, 0, 0, 3, 401);
    pub const STD_HORIZONTAL: Pins = (9, 129, 0, 0, 0, 2, 209);
    pub const STD_FILLED_BG: Pins = (14, 200, 0, 0, 0, 4, 10001);
    pub const DEFAULT: Pins = (14, 200, 0, 0, 0, 3, 401);
}

// No math backend: Number falls back to f32; counts match the other backends.
#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
mod pins {
    use super::Pins;
    pub const STD_VERTICAL: Pins = (14, 200, 0, 0, 0, 3, 401);
    pub const STD_HORIZONTAL: Pins = (9, 129, 0, 0, 0, 2, 209);
    pub const STD_FILLED_BG: Pins = (14, 200, 0, 0, 0, 4, 10001);
    pub const DEFAULT: Pins = (14, 200, 0, 0, 0, 3, 401);
}

#[test]
fn legend_standard_vertical_draw_calls() {
    check(
        "legend standard vertical 120x80 Rgb565",
        &render_standard(&standard_vertical()),
        pins::STD_VERTICAL,
    );
}

#[test]
fn legend_standard_horizontal_draw_calls() {
    check(
        "legend standard horizontal 120x80 Rgb565",
        &render_standard(&standard_horizontal()),
        pins::STD_HORIZONTAL,
    );
}

#[test]
fn legend_standard_filled_background_draw_calls() {
    check(
        "legend standard vertical filled background 120x80 Rgb565",
        &render_standard(&standard_filled_bg()),
        pins::STD_FILLED_BG,
    );
}

#[test]
fn legend_default_draw_calls() {
    check(
        "legend default vertical 120x80 Rgb565",
        &render_default(&default_legend()),
        pins::DEFAULT,
    );
}
