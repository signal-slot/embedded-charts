//! Text that `src/` draws in a colour the user cannot set: see README.md next
//! to this file.
//!
//! This is not built where it lies. Copy it to the root `tests/` directory:
//!
//! ```sh
//! cp tests/no-std-run/findings/label-colour/label_colour.rs tests/
//! cargo test --test label_colour -- --nocapture
//! rm tests/label_colour.rs
//! ```
//!
//! It prints the number of visible text pixels of every case. It passes whether
//! or not the library is fixed: it asserts only that each case draws text on a
//! light background and that the workarounds work.

#![cfg(all(feature = "line", feature = "pie"))]

use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, AxisRenderer, AxisStyle, DefaultAxisRenderer, LabelStyle,
    LinearAxis,
};
use embedded_charts::legend::types::StandardLegendEntry;
use embedded_charts::legend::{DefaultLegend, DefaultLegendEntry, Legend, LegendPosition};
use embedded_charts::legend::{
    DefaultLegendRenderer, LegendEntryType, LegendRenderer, LegendStyle, StandardLegend,
    StandardLegendRenderer, TextStyle,
};
use embedded_charts::prelude::*;
use embedded_charts::render::text::TextRenderer;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::Rectangle,
    text::{Alignment, Text},
};

const W: u32 = 160;
const H: u32 = 128;

struct Frame<C>(Vec<C>);

impl<C: PixelColor> Frame<C> {
    fn new(clear: C) -> Self {
        Self(vec![clear; (W * H) as usize])
    }
}

impl<C: PixelColor> OriginDimensions for Frame<C> {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl<C: PixelColor> DrawTarget for Frame<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<C>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < W && (p.y as u32) < H {
                self.0[(p.y as u32 * W + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
}

/// Workaround: draws every black pixel in `ink` instead. Everything else that
/// is black (a black axis line, a black legend background) changes with it, so
/// clear the screen on the real target, not through this.
struct BlackAs<'a, D: DrawTarget> {
    target: &'a mut D,
    ink: D::Color,
}

impl<D: DrawTarget> Dimensions for BlackAs<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.target.bounding_box()
    }
}

impl<D> DrawTarget for BlackAs<'_, D>
where
    D: DrawTarget,
    D::Color: From<Rgb565>,
{
    type Color = D::Color;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<D::Color>>,
    {
        let black = D::Color::from(Rgb565::BLACK);
        let ink = self.ink;
        self.target.draw_iter(
            pixels
                .into_iter()
                .map(|Pixel(p, c)| Pixel(p, if c == black { ink } else { c })),
        )
    }
}

trait Colour: PixelColor + From<Rgb565> + 'static {
    const NAME: &'static str;
    const DARK: Self;
    const LIGHT: Self;
}

impl Colour for Rgb565 {
    const NAME: &'static str = "Rgb565";
    const DARK: Self = Rgb565::BLACK;
    const LIGHT: Self = Rgb565::WHITE;
}

impl Colour for BinaryColor {
    const NAME: &'static str = "BinaryColor";
    const DARK: Self = BinaryColor::Off;
    const LIGHT: Self = BinaryColor::On;
}

/// The colour a user would ask for on `background`.
fn ink_on<C: Colour>(background: C) -> C {
    if background == C::DARK {
        C::LIGHT
    } else {
        C::DARK
    }
}

/// Pixels that the text changed and that differ from the background.
/// `draw(frame, with_text)` draws the same picture with and without its text.
fn visible<C: Colour>(background: C, draw: impl Fn(&mut Frame<C>, bool)) -> usize {
    let mut with = Frame::new(background);
    let mut without = Frame::new(background);
    draw(&mut with, true);
    draw(&mut without, false);
    with.0
        .iter()
        .zip(&without.0)
        .filter(|(a, b)| a != b && **a != background)
        .count()
}

/// Both axes with their label colour set to `ink`: the setting that should
/// reach the labels.
fn axes<C: Colour>(ink: C, labels: bool) -> (LinearAxis<f32, C>, LinearAxis<f32, C>) {
    let style = || AxisStyle::new().with_labels(LabelStyle::new(ink));
    (
        LinearAxis::new(0.0, 4.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
            .with_style(style())
            .show_labels(labels),
        LinearAxis::new(0.0, 4.0, AxisOrientation::Vertical, AxisPosition::Left)
            .with_style(style())
            .show_labels(labels),
    )
}

fn data() -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();
    for (x, y) in [(0.0, 1.0), (1.0, 3.0), (2.0, 2.0), (3.0, 4.0), (4.0, 2.0)] {
        series.push(Point2D::new(x, y)).unwrap();
    }
    series
}

const PLOT: Rectangle = Rectangle::new(Point::new(30, 10), Size::new(110, 90));

fn screen() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W, H))
}

/// `background` is what the chart config is given, if anything.
fn line_chart<C: Colour, D: DrawTarget<Color = C>>(
    target: &mut D,
    background: Option<C>,
    ink: C,
    labels: bool,
) {
    let (x, y) = axes(ink, labels);
    let mut builder = LineChart::builder()
        .line_color(Rgb565::RED.into())
        .margins(Margins::new(10, 20, 28, 30))
        .with_x_axis(x)
        .with_y_axis(y);
    if let Some(color) = background {
        builder = builder.background_color(color);
    }
    let chart = builder.build().unwrap();
    chart
        .draw(&data(), chart.config(), screen(), target)
        .unwrap();
}

fn curve_chart<C: Colour>(target: &mut Frame<C>, background: C, labels: bool) {
    let (x, y) = axes(ink_on(background), labels);
    let chart = CurveChart::builder()
        .line_color(Rgb565::RED.into())
        .margins(Margins::new(10, 20, 28, 30))
        .background_color(background)
        .with_x_axis(x)
        .with_y_axis(y)
        .build()
        .unwrap();
    chart
        .draw(&data(), chart.config(), screen(), target)
        .unwrap();
}

fn legend_style<C: Colour>(ink: C) -> LegendStyle<C> {
    LegendStyle::new().with_text(TextStyle::new().with_color(ink))
}

fn bar_entry<C: Colour>() -> LegendEntryType<C> {
    LegendEntryType::Bar {
        color: Rgb565::RED.into(),
        border_color: None,
        border_width: 0,
    }
}

fn label(on: bool) -> &'static str {
    if on {
        "Temp"
    } else {
        ""
    }
}

const LEGEND: Rectangle = Rectangle::new(Point::new(10, 10), Size::new(80, 16));

fn default_legend<C: Colour, D: DrawTarget<Color = C>>(target: &mut D, ink: C, text: bool) {
    let mut legend = DefaultLegend::new(LegendPosition::TopRight);
    legend.set_style(legend_style(ink));
    legend.add_entry(label(text), bar_entry()).unwrap();
    DefaultLegendRenderer::new()
        .render(&legend, LEGEND, target)
        .unwrap();
}

fn standard_legend<C: Colour, D: DrawTarget<Color = C>>(target: &mut D, ink: C, text: bool) {
    let mut legend = StandardLegend::new(LegendPosition::TopRight);
    legend.set_style(legend_style(ink));
    legend
        .add_entry(StandardLegendEntry::new(label(text), bar_entry()).unwrap())
        .unwrap();
    StandardLegendRenderer::new()
        .render(&legend, LEGEND, target)
        .unwrap();
}

/// A pie (or donut) below the 18 rows a title uses. `title` picks the frame
/// with text; the pie does not reach those rows in either frame.
fn pie<C: Colour>(donut: bool, pass: Option<C>, text: bool) -> impl Fn(&mut Frame<C>) {
    move |target| {
        let mut builder = PieChart::builder()
            .center(Point::new(80, 63))
            .radius(30)
            .colors(&[Rgb565::RED.into(), Rgb565::GREEN.into()]);
        if donut {
            builder = builder.donut(10);
        }
        if let Some(color) = pass {
            builder = builder.background_color(color);
        }
        if text {
            builder = builder.with_title("Share");
        }
        let chart = builder.build().unwrap();
        chart
            .draw(&data(), chart.config(), screen(), target)
            .unwrap();
    }
}

/// Lit pixels of the title rows. The title also moves the pie, so the frames
/// with and without it cannot be compared as a whole.
fn title_pixels<C: Colour>(background: C, donut: bool, pass: Option<C>) -> usize {
    let mut with = Frame::new(background);
    let mut without = Frame::new(background);
    pie(donut, pass, true)(&mut with);
    pie(donut, pass, false)(&mut without);
    let rows = (18 * W) as usize;
    with.0[..rows]
        .iter()
        .zip(&without.0[..rows])
        .filter(|(a, b)| a != b && **a != background)
        .count()
}

fn row<C: Colour>(case: &str, black: usize, light: usize) {
    println!("| {case} | {} | {black} | {light} |", C::NAME);
    // The control: the case does draw text.
    assert!(light > 0, "{case} {}: no text at all", C::NAME);
}

/// A case on a black and on a light background. `draw` gets the colour to ask
/// the library for, which is the other one of the two.
fn both<C: Colour>(case: &str, draw: impl Fn(&mut Frame<C>, C, bool)) {
    let on = |background: C| visible(background, |f, t| draw(f, ink_on(background), t));
    row::<C>(case, on(C::DARK), on(C::LIGHT));
}

fn cases<C: Colour>() {
    both::<C>("LineChart::draw, axis labels", |f, ink, t| {
        line_chart(f, Some(ink_on(ink)), ink, t)
    });
    row::<C>(
        "CurveChart::draw, axis labels",
        visible(C::DARK, |f, t| curve_chart(f, C::DARK, t)),
        visible(C::LIGHT, |f, t| curve_chart(f, C::LIGHT, t)),
    );
    both::<C>("Axis::draw", |f, ink, t| {
        let (x, y) = axes(ink, t);
        x.draw(PLOT, f).unwrap();
        y.draw(PLOT, f).unwrap();
    });
    both::<C>("LinearAxis::draw_axis_only", |f, ink, t| {
        let (x, y) = axes(ink, t);
        x.draw_axis_only(PLOT, f).unwrap();
        y.draw_axis_only(PLOT, f).unwrap();
    });
    let renderer = |f: &mut Frame<C>, t| {
        DefaultAxisRenderer::new()
            .draw_label(label(t), Point::new(40, 40), f)
            .unwrap();
    };
    row::<C>(
        "DefaultAxisRenderer::draw_label",
        visible(C::DARK, renderer),
        visible(C::LIGHT, renderer),
    );
    both::<C>("DefaultLegendRenderer::render", default_legend);
    both::<C>("StandardLegendRenderer::render", standard_legend);
    let default_entry = |f: &mut Frame<C>, t| {
        let entry = DefaultLegendEntry::new(label(t), bar_entry()).unwrap();
        DefaultLegendRenderer::new()
            .render_entry(&entry, LEGEND, f)
            .unwrap();
    };
    row::<C>(
        "DefaultLegendRenderer::render_entry",
        visible(C::DARK, default_entry),
        visible(C::LIGHT, default_entry),
    );
    let standard_entry = |f: &mut Frame<C>, t| {
        let entry = StandardLegendEntry::new(label(t), bar_entry()).unwrap();
        StandardLegendRenderer::new()
            .render_entry(&entry, LEGEND, f)
            .unwrap();
    };
    row::<C>(
        "StandardLegendRenderer::render_entry",
        visible(C::DARK, standard_entry),
        visible(C::LIGHT, standard_entry),
    );
    for (name, donut) in [("pie", false), ("donut", true)] {
        row::<C>(
            &format!("PieChart::draw, {name} title, background passed"),
            title_pixels(C::DARK, donut, Some(C::DARK)),
            title_pixels(C::LIGHT, donut, Some(C::LIGHT)),
        );
        row::<C>(
            &format!("PieChart::draw, {name} title, none passed"),
            title_pixels(C::DARK, donut, None),
            title_pixels(C::LIGHT, donut, None),
        );
    }
    // For comparison: here the caller gives the style.
    let renderer = |f: &mut Frame<C>, t| {
        let style = MonoTextStyle::new(&FONT_6X10, C::LIGHT);
        TextRenderer::draw_text(label(t), Point::new(40, 40), &style, f).unwrap();
    };
    let lit = visible(C::DARK, renderer);
    println!(
        "| TextRenderer::draw_text (caller's colour) | {} | {lit} | - |",
        C::NAME
    );
    assert!(lit > 0);
}

/// The text pixels the workarounds light on a black background.
fn workarounds<C: Colour>() {
    let show = |what: &str, lit: usize| {
        println!("| {what} | {} | {lit} |", C::NAME);
        assert!(lit > 0, "{what} {}", C::NAME);
    };
    let through = |f: &mut Frame<C>, draw: &dyn Fn(&mut BlackAs<'_, Frame<C>>)| {
        draw(&mut BlackAs {
            target: f,
            ink: C::LIGHT,
        });
    };

    // No background colour in the config: the screen is cleared directly.
    show(
        "BlackAs, axis labels",
        visible(C::DARK, |f, t| {
            through(f, &|d| line_chart(d, None, C::DARK, t))
        }),
    );
    show(
        "BlackAs, DefaultLegend",
        visible(C::DARK, |f, t| {
            through(f, &|d| default_legend(d, C::DARK, t))
        }),
    );
    show(
        "BlackAs, StandardLegend",
        visible(C::DARK, |f, t| {
            through(f, &|d| standard_legend(d, C::DARK, t))
        }),
    );

    // Pie: leave the title out of the chart, draw it yourself and give the
    // chart the rows below it.
    show(
        "own pie title",
        visible(C::DARK, |f, t| {
            let chart = PieChart::builder()
                .center(Point::new(80, 63))
                .radius(30)
                .colors(&[Rgb565::RED.into(), Rgb565::GREEN.into()])
                .background_color(C::DARK)
                .build()
                .unwrap();
            let below = Rectangle::new(Point::new(0, 30), Size::new(W, H - 30));
            chart.draw(&data(), chart.config(), below, f).unwrap();
            if t {
                let style = MonoTextStyle::new(&FONT_6X10, C::LIGHT);
                Text::with_alignment("Share", Point::new(80, 15), style, Alignment::Center)
                    .draw(f)
                    .unwrap();
            }
        }),
    );

    // A light panel behind the black text, with settings only.
    let panel = |f: &mut Frame<C>, t: bool| {
        let mut legend = DefaultLegend::new(LegendPosition::TopRight);
        let mut style = LegendStyle::new();
        style.background.color = Some(C::LIGHT);
        legend.set_style(style);
        legend.add_entry(label(t), bar_entry()).unwrap();
        DefaultLegendRenderer::new()
            .render(&legend, LEGEND, f)
            .unwrap();
    };
    // Here the visible text is black on the panel, on a black screen.
    let mut with = Frame::new(C::DARK);
    let mut without = Frame::new(C::DARK);
    panel(&mut with, true);
    panel(&mut without, false);
    show(
        "light legend background",
        with.0
            .iter()
            .zip(&without.0)
            .filter(|(a, b)| a != b)
            .count(),
    );
}

#[test]
fn visible_text_pixels() {
    println!("\n| case | colour type | on black | on light |\n|---|---|---|---|");
    cases::<BinaryColor>();
    cases::<Rgb565>();
    println!("\n| workaround | colour type | on black |\n|---|---|---|");
    workarounds::<BinaryColor>();
    workarounds::<Rgb565>();
}
