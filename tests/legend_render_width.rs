//! The legend renderers give a label one character cell per `char`, not per byte.

use embedded_charts::legend::{
    traits::{DefaultLegendRenderer, Legend, LegendRenderer, StandardLegendRenderer},
    types::StandardLegendEntry,
    DefaultLegend, LegendEntryType, LegendOrientation, LegendPosition, LegendStyle, StandardLegend,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: i32 = 200;
const H: i32 = 32;
const ORIGIN: Point = Point::new(2, 3);
/// Colour of the second entry's symbol; nothing else uses it.
const SECOND: Rgb565 = Rgb565::GREEN;

#[derive(PartialEq)]
struct Fb(Vec<Rgb565>);

impl Fb {
    /// Leftmost column holding `color`.
    fn left_edge(&self, color: Rgb565) -> Option<i32> {
        (0..W).find(|x| (0..H).any(|y| self.0[(y * W + x) as usize] == color))
    }

    /// The columns from `x` to the right edge.
    fn columns_from(&self, x: i32) -> Vec<Rgb565> {
        self.0
            .chunks(W as usize)
            .flat_map(|row| row[x as usize..].iter().copied())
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

fn bar(color: Rgb565) -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color,
        border_color: None,
        border_width: 0,
    }
}

struct Outcome {
    layout: Vec<Rectangle>,
    picture: Fb,
    size: Size,
}

/// Lays out and draws a horizontal legend with the labels `first` and `second`.
fn horizontal(renderer: Renderer, first: &str, second: &str) -> Outcome {
    let viewport = Rectangle::new(ORIGIN, Size::new(190, 20));
    let entries = [(first, bar(Rgb565::RED)), (second, bar(SECOND))];
    let mut picture = Fb(vec![Rgb565::WHITE; (W * H) as usize]);
    let (layout, size) = match renderer {
        Renderer::Default => {
            let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopLeft);
            legend.set_orientation(LegendOrientation::Horizontal);
            for (label, kind) in entries {
                legend.add_entry(label, kind).unwrap();
            }
            let r = DefaultLegendRenderer::new();
            r.render(&legend, viewport, &mut picture).unwrap();
            let layout = r.calculate_layout(&legend, viewport).unwrap();
            (layout, legend.calculate_size())
        }
        Renderer::Standard => {
            let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::TopLeft);
            legend.set_orientation(LegendOrientation::Horizontal);
            for (label, kind) in entries {
                legend
                    .add_entry(StandardLegendEntry::new(label, kind).unwrap())
                    .unwrap();
            }
            let r = StandardLegendRenderer::new();
            r.render(&legend, viewport, &mut picture).unwrap();
            let layout = r.calculate_layout(&legend, viewport).unwrap();
            (layout, Legend::calculate_size(&legend))
        }
    };
    Outcome {
        layout: layout.to_vec(),
        picture,
        size,
    }
}

/// `wide` has as many characters as `ascii`, so both must give the same places.
fn assert_same_places(wide: &str, ascii: &str) {
    assert_eq!(wide.chars().count(), ascii.chars().count());
    for renderer in RENDERERS {
        let got = horizontal(renderer, wide, "b");
        let want = horizontal(renderer, ascii, "b");
        assert_eq!(
            got.layout, want.layout,
            "{renderer:?} {wide:?}: calculate_layout"
        );

        let x = want.layout[1].top_left.x;
        assert_eq!(
            got.picture.left_edge(SECOND),
            want.picture.left_edge(SECOND),
            "{renderer:?} {wide:?}: second symbol"
        );
        assert!(
            got.picture.columns_from(x) == want.picture.columns_from(x),
            "{renderer:?} {wide:?}: picture from x = {x}"
        );
    }
}

#[test]
fn two_byte_label_takes_one_cell_per_char() {
    assert_same_places("ééé", "eee");
}

#[test]
fn three_byte_label_takes_one_cell_per_char() {
    assert_same_places("€€€", "eee");
}

#[test]
fn ascii_layout_is_unchanged() {
    let style = LegendStyle::<Rgb565>::default();
    let chars = |n: u32| {
        style.spacing.symbol_width + style.spacing.symbol_text_gap + n * style.text.char_width
    };
    let second_x = ORIGIN.x + (chars(3) + style.spacing.entry_spacing) as i32;
    let expected = [
        Rectangle::new(ORIGIN, Size::new(chars(3), style.text.line_height)),
        Rectangle::new(
            Point::new(second_x, ORIGIN.y),
            Size::new(chars(1), style.text.line_height),
        ),
    ];
    for renderer in RENDERERS {
        let got = horizontal(renderer, "eee", "b");
        assert_eq!(got.layout, expected, "{renderer:?}");
        // The symbol is centred in the first 20 columns of its entry.
        let symbol_x = got.picture.left_edge(SECOND).unwrap();
        assert!(
            (second_x..second_x + 20).contains(&symbol_x),
            "{renderer:?}: {symbol_x}"
        );
        let end = got.layout[1].top_left.x + got.layout[1].size.width as i32;
        assert_eq!((end - ORIGIN.x) as u32, got.size.width, "{renderer:?}");
    }
}
