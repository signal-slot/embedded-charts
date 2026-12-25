//! The legend renderers use the configured text colour and background border.

use embedded_charts::legend::{
    traits::{DefaultLegendRenderer, Legend, LegendRenderer, StandardLegendRenderer},
    types::StandardLegendEntry,
    DefaultLegend, LegendEntryType, LegendPosition, LegendStyle, StandardLegend,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: i32 = 96;
const H: i32 = 48;
/// Colour no legend here draws; marks untouched pixels.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
const SYMBOL: Rgb565 = Rgb565::RED;
const TEXT: Rgb565 = Rgb565::YELLOW;
const BORDER: Rgb565 = Rgb565::GREEN;
const FILL: Rgb565 = Rgb565::BLUE;

/// Framebuffer that also counts single-pixel writes.
struct Fb {
    px: Vec<Rgb565>,
    pixel_writes: usize,
}

impl Fb {
    fn new() -> Self {
        Self {
            px: vec![UNTOUCHED; (W * H) as usize],
            pixel_writes: 0,
        }
    }

    fn get(&self, x: i32, y: i32) -> Rgb565 {
        self.px[(y * W + x) as usize]
    }

    fn set(&mut self, p: Point, c: Rgb565) {
        if (0..W).contains(&p.x) && (0..H).contains(&p.y) {
            self.px[(p.y * W + p.x) as usize] = c;
        }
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
            self.pixel_writes += 1;
            self.set(p, c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        // Clip first: a huge area must not be walked point by point.
        for p in area.intersection(&self.bounding_box()).points() {
            self.set(p, color);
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

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: SYMBOL,
        border_color: None,
        border_width: 0,
    }
}

/// Renders a one-entry legend with `style` into `viewport`.
fn render(renderer: Renderer, style: LegendStyle<Rgb565>, viewport: Rectangle) -> Fb {
    let mut fb = Fb::new();
    match renderer {
        Renderer::Default => {
            let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Top);
            legend.add_entry("Wg8", bar()).unwrap();
            legend.set_style(style);
            DefaultLegendRenderer::new()
                .render(&legend, viewport, &mut fb)
                .unwrap();
        }
        Renderer::Standard => {
            let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::Top);
            legend
                .add_entry(StandardLegendEntry::new("Wg8", bar()).unwrap())
                .unwrap();
            legend.set_style(style);
            StandardLegendRenderer::new()
                .render(&legend, viewport, &mut fb)
                .unwrap();
        }
    }
    fb
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::new(5, 3), Size::new(80, 30))
}

fn bordered(width: u32, fill: Option<Rgb565>) -> LegendStyle<Rgb565> {
    let mut style = LegendStyle::<Rgb565>::new();
    style.background.color = fill;
    style.background.border_color = Some(BORDER);
    style.background.border_width = width;
    style
}

/// Positions of the pixels that hold `color`.
fn pixels_of(fb: &Fb, color: Rgb565) -> Vec<(i32, i32)> {
    (0..H)
        .flat_map(|y| (0..W).map(move |x| (x, y)))
        .filter(|&(x, y)| fb.get(x, y) == color)
        .collect()
}

#[test]
fn labels_use_the_configured_text_colour() {
    for renderer in RENDERERS {
        // The default style draws black labels: these are the label pixels.
        let black = render(renderer, LegendStyle::new(), viewport());
        let label = pixels_of(&black, Rgb565::BLACK);
        assert!(!label.is_empty(), "{renderer:?}: no label");

        let mut style = LegendStyle::<Rgb565>::new();
        style.text.color = TEXT;
        let fb = render(renderer, style, viewport());
        assert_eq!(pixels_of(&fb, TEXT), label, "{renderer:?}");
        assert!(pixels_of(&fb, Rgb565::BLACK).is_empty(), "{renderer:?}");
        assert_eq!(pixels_of(&fb, SYMBOL), pixels_of(&black, SYMBOL));
    }
}

/// `render_entry` has no style parameter and keeps drawing black labels.
#[test]
fn render_entry_still_draws_black() {
    let entry = StandardLegendEntry::new("Wg8", bar()).unwrap();
    let mut fb = Fb::new();
    StandardLegendRenderer::<Rgb565>::new()
        .render_entry(&entry, viewport(), &mut fb)
        .unwrap();
    assert!(!pixels_of(&fb, Rgb565::BLACK).is_empty());
}

#[test]
fn border_has_the_configured_colour_and_width() {
    let vp = viewport();
    for renderer in RENDERERS {
        for fill in [None, Some(FILL)] {
            for width in [1u32, 3] {
                let fb = render(renderer, bordered(width, fill), vp);
                // The same legend without a border, to know what else is drawn.
                let plain = render(renderer, bordered(0, fill), vp);
                let w = width as i32;
                let inner = Rectangle::new(
                    vp.top_left + Point::new(w, w),
                    vp.size - Size::new(2 * width, 2 * width),
                );
                for y in 0..H {
                    for x in 0..W {
                        let p = Point::new(x, y);
                        let entry = plain.get(x, y);
                        let is_entry = entry == SYMBOL || entry == Rgb565::BLACK;
                        let ring = vp.contains(p) && !inner.contains(p);
                        // Entries are drawn after the border, so they win.
                        let want = if ring && !is_entry { BORDER } else { entry };
                        assert_eq!(
                            fb.get(x, y),
                            want,
                            "{renderer:?} fill {fill:?} width {width} at ({x}, {y})"
                        );
                    }
                }
                // Filled as rectangles: no extra single-pixel writes.
                assert_eq!(fb.pixel_writes, plain.pixel_writes, "{renderer:?}");
            }
        }
    }
}

#[test]
fn no_border_without_both_colour_and_width() {
    for renderer in RENDERERS {
        let plain = render(renderer, LegendStyle::new(), viewport());

        let mut no_colour = LegendStyle::<Rgb565>::new();
        no_colour.background.border_width = 3;
        assert_eq!(render(renderer, no_colour, viewport()).px, plain.px);

        assert_eq!(render(renderer, bordered(0, None), viewport()).px, plain.px);
    }
}

#[test]
fn oversized_border_fills_only_the_viewport() {
    for renderer in RENDERERS {
        for size in [
            Size::new(1, 1),
            Size::new(1, 9),
            Size::new(9, 1),
            Size::new(8, 5),
            Size::zero(),
        ] {
            let vp = Rectangle::new(Point::new(40, 20), size);
            let plain = render(renderer, LegendStyle::new(), vp);
            for width in [(size.height / 2).max(1) + 1, u32::MAX] {
                let fb = render(renderer, bordered(width, None), vp);
                for y in 0..H {
                    for x in 0..W {
                        let inside = vp.contains(Point::new(x, y));
                        let entry = plain.get(x, y);
                        let want = if inside && entry == UNTOUCHED {
                            BORDER
                        } else {
                            entry
                        };
                        assert_eq!(fb.get(x, y), want, "{renderer:?} {size:?} at ({x}, {y})");
                    }
                }
            }
        }
    }
}

#[test]
fn viewport_past_i32_draws_no_border() {
    for renderer in RENDERERS {
        let vp = Rectangle::new(Point::new(10, 10), Size::new(u32::MAX, u32::MAX));
        let fb = render(renderer, bordered(u32::MAX, None), vp);
        assert!(pixels_of(&fb, BORDER).is_empty(), "{renderer:?}");
    }
}
