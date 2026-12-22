//! In every style preset the label starts where the configured spacing says and
//! ends before the next entry starts, and drawing, layout and `calculate_size`
//! agree.

use embedded_charts::legend::{
    traits::{DefaultLegendRenderer, Legend, LegendRenderer, StandardLegendRenderer},
    types::{CompactLegendEntry, StandardLegendEntry, SymbolShape},
    DefaultLegend, LegendEntry, LegendEntryType, LegendOrientation, LegendPosition, LegendStyle,
    StandardLegend,
};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

const W: i32 = 400;
const H: i32 = 48;
const FIRST: Rgb565 = Rgb565::RED;
const SECOND: Rgb565 = Rgb565::GREEN;
/// Colour of the labels; nothing else uses it.
const TEXT: Rgb565 = Rgb565::MAGENTA;

struct Fb(Vec<Rgb565>);

impl Fb {
    fn new() -> Self {
        Self(vec![Rgb565::BLACK; (W * H) as usize])
    }

    /// Positions of the pixels that hold `color`.
    fn pixels(&self, color: Rgb565) -> Vec<Point> {
        (0..H)
            .flat_map(|y| (0..W).map(move |x| Point::new(x, y)))
            .filter(|p| self.0[(p.y * W + p.x) as usize] == color)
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

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if (0..W).contains(&p.x) && (0..H).contains(&p.y) {
                self.0[(p.y * W + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
enum Renderer {
    Default,
    Standard,
}

const RENDERERS: [Renderer; 2] = [Renderer::Default, Renderer::Standard];

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(300, 40))
}

#[derive(Clone, Copy, Debug)]
enum Symbol {
    Bar,
    Line,
    Circle,
}

fn entry(symbol: Symbol, color: Rgb565) -> LegendEntryType<Rgb565> {
    match symbol {
        Symbol::Bar => LegendEntryType::Bar {
            color,
            border_color: None,
            border_width: 0,
        },
        Symbol::Line => LegendEntryType::Line {
            color,
            width: 1,
            pattern: embedded_charts::style::LinePattern::Solid,
            marker: None,
        },
        Symbol::Circle => LegendEntryType::Custom {
            color,
            shape: SymbolShape::Circle,
            size: 64,
        },
    }
}

struct Outcome {
    layout: Vec<Rectangle>,
    fb: Fb,
    size: Size,
}

/// Lays out and draws a horizontal legend with the labels `first` and `second`.
fn horizontal(
    renderer: Renderer,
    mut style: LegendStyle<Rgb565>,
    symbol: Symbol,
    first: &str,
    second: &str,
) -> Outcome {
    style.text.color = TEXT;
    let mut fb = Fb::new();
    let (layout, size) = match renderer {
        Renderer::Default => {
            let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopLeft);
            legend.set_style(style);
            legend.set_orientation(LegendOrientation::Horizontal);
            legend.add_entry(first, entry(symbol, FIRST)).unwrap();
            legend.add_entry(second, entry(symbol, SECOND)).unwrap();
            let r = DefaultLegendRenderer::new();
            r.render(&legend, viewport(), &mut fb).unwrap();
            let layout = r.calculate_layout(&legend, viewport()).unwrap();
            (layout, legend.calculate_size())
        }
        Renderer::Standard => {
            let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::TopLeft);
            legend.set_style(style);
            legend.set_orientation(LegendOrientation::Horizontal);
            for (label, color) in [(first, FIRST), (second, SECOND)] {
                let e = StandardLegendEntry::new(label, entry(symbol, color)).unwrap();
                legend.add_entry(e).unwrap();
            }
            let r = StandardLegendRenderer::new();
            r.render(&legend, viewport(), &mut fb).unwrap();
            let layout = r.calculate_layout(&legend, viewport()).unwrap();
            (layout, legend.calculate_size())
        }
    };
    Outcome {
        layout: layout.iter().copied().collect(),
        fb,
        size,
    }
}

/// The pixels of `label` in the legend's font, starting at column `x`.
fn label_pixels(label: &str, x: i32, line_height: u32) -> Vec<Point> {
    let mut fb = Fb::new();
    Text::with_baseline(
        label,
        Point::new(x, (line_height / 2) as i32),
        MonoTextStyle::new(&FONT_6X10, TEXT),
        Baseline::Middle,
    )
    .draw(&mut fb)
    .unwrap();
    fb.pixels(TEXT)
}

/// The four presets and the column where each starts its label.
fn presets() -> [(&'static str, LegendStyle<Rgb565>, i32); 4] {
    [
        // The default spacing (20, 8) keeps its established label column.
        ("default", LegendStyle::new(), 25),
        ("minimal", LegendStyle::minimal(), 12 + 4),
        ("professional", LegendStyle::professional(), 24 + 12),
        ("compact", LegendStyle::compact(), 16 + 6),
    ]
}

/// Both labels are drawn whole at `text_x` in their entries, each entry's
/// symbol ends before its label, the first entry ends before the second starts,
/// and `calculate_size` is as wide as the layout.
fn check(o: &Outcome, labels: [&str; 2], line_height: u32, text_x: i32, what: &str) {
    let second = o.layout[1].top_left.x;
    let mut expected = label_pixels(labels[0], text_x, line_height);
    expected.extend(label_pixels(labels[1], second + text_x, line_height));
    expected.sort_by_key(|p| (p.y, p.x));
    let text = o.fb.pixels(TEXT);
    assert!(
        text == expected,
        "{what}: labels are not at column {text_x}"
    );

    for p in text.iter().filter(|p| p.x < second) {
        assert!(
            p.x < o.layout[0].size.width as i32,
            "{what}: label at {p:?}"
        );
    }
    for (color, start) in [(FIRST, 0), (SECOND, second)] {
        for p in o.fb.pixels(color) {
            assert!(
                p.x >= start && p.x < start + text_x,
                "{what}: symbol at {p:?}, entry at {start}"
            );
        }
    }
    let end = second + o.layout[1].size.width as i32;
    assert_eq!(o.size.width as i32, end, "{what}: calculate_size");
}

#[test]
fn labels_start_after_the_configured_symbol_and_end_before_the_next_entry() {
    let labels = ["WWWWWWWWWW", "x"];
    for renderer in RENDERERS {
        for (name, style, text_x) in presets() {
            for symbol in [Symbol::Bar, Symbol::Line, Symbol::Circle] {
                let line_height = style.text.line_height;
                let o = horizontal(renderer, style.clone(), symbol, labels[0], labels[1]);
                let what = format!("{renderer:?} {name} {symbol:?}");
                assert!(!o.fb.pixels(FIRST).is_empty(), "{what}: no symbol");
                check(&o, labels, line_height, text_x, &what);
            }
        }
    }
}

/// A symbol width under 4 px is widened to 4, a gap of 0 to 1 and a character
/// width under the font's 6 px to 6.
#[test]
fn too_small_spacing_does_not_make_anything_overlap() {
    let labels = ["WWWWWWWWWW", "x"];
    for renderer in RENDERERS {
        for symbol_width in [0, 1, 3, 4, 8] {
            for gap in [0, 1] {
                for char_width in [0, 4, 6] {
                    for symbol in [Symbol::Bar, Symbol::Line, Symbol::Circle] {
                        let mut style = LegendStyle::<Rgb565>::new();
                        style.spacing.symbol_width = symbol_width;
                        style.spacing.symbol_text_gap = gap;
                        style.spacing.entry_spacing = 0;
                        style.text.char_width = char_width;
                        let line_height = style.text.line_height;
                        let text_x = (symbol_width.max(4) + gap.max(1)) as i32;
                        let o = horizontal(renderer, style, symbol, labels[0], labels[1]);
                        let what = format!(
                            "{renderer:?} {symbol:?} width {symbol_width} gap {gap} \
                             char {char_width}"
                        );
                        check(&o, labels, line_height, text_x, &what);
                        assert_eq!(o.layout[0].size.width as i32, text_x + 60, "{what}");
                    }
                }
            }
        }
    }
}

/// A wider character width than the font's is kept as extra room.
#[test]
fn a_wide_char_width_is_kept() {
    for renderer in RENDERERS {
        let style = LegendStyle::<Rgb565>::professional();
        let o = horizontal(renderer, style, Symbol::Bar, "abc", "x");
        assert_eq!(o.layout[0].size.width, 24 + 12 + 3 * 7, "{renderer:?}");
    }
}

/// `calculate_size` of a whole legend and of one entry count the same cells as
/// the layout, also for non-ASCII labels.
#[test]
fn calculate_size_uses_the_same_numbers() {
    let labels = ["°°°°°", "x"];
    for renderer in RENDERERS {
        for (name, style, text_x) in presets() {
            let line_height = style.text.line_height;
            let o = horizontal(renderer, style.clone(), Symbol::Bar, labels[0], labels[1]);
            let what = format!("{renderer:?} {name}");
            check(&o, labels, line_height, text_x, &what);

            let width = o.layout[0].size.width;
            let bar = entry(Symbol::Bar, FIRST);
            let standard = StandardLegendEntry::new(labels[0], bar.clone()).unwrap();
            let compact = CompactLegendEntry::new(labels[0], bar).unwrap();
            assert_eq!(standard.calculate_size(&style).width, width, "{what}");
            assert_eq!(compact.calculate_size(&style).width, width, "{what}");
        }
    }
}

/// A vertical legend reserves the same room in front of the label.
#[test]
fn vertical_size_uses_the_effective_spacing() {
    let mut style = LegendStyle::<Rgb565>::new();
    style.spacing.symbol_width = 0;
    style.spacing.symbol_text_gap = 0;
    let max_text_width = style.text.max_text_width;

    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopLeft);
    legend.set_style(style.clone());
    legend.add_entry("ab", entry(Symbol::Bar, FIRST)).unwrap();
    assert_eq!(legend.calculate_size().width, 4 + 1 + max_text_width);

    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::TopLeft);
    legend.set_style(style);
    let e = StandardLegendEntry::new("ab", entry(Symbol::Bar, FIRST)).unwrap();
    legend.add_entry(e).unwrap();
    assert_eq!(legend.calculate_size().width, 4 + 1 + 2 * 6);
}
