//! The legend background is not painted under the legend's own border.
//!
//! Both renderers are compared with a reference picture: the full background,
//! then the border, then the same legend drawn without background and border.

use embedded_charts::legend::{
    traits::{DefaultLegendRenderer, Legend, LegendEntry, LegendRenderer, StandardLegendRenderer},
    types::StandardLegendEntry,
    DefaultLegend, LegendEntryType, LegendPosition, LegendStyle, StandardLegend,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: i32 = 64;
const H: i32 = 48;
const BACKGROUND: Rgb565 = Rgb565::new(28, 56, 28);
const BORDER: Rgb565 = Rgb565::new(8, 16, 8);

/// A frame buffer that counts how often each pixel is written.
#[derive(PartialEq)]
struct Fb {
    color: Vec<Option<Rgb565>>,
    writes: Vec<u32>,
}

impl Fb {
    fn new() -> Self {
        let len = (W * H) as usize;
        Self {
            color: vec![None; len],
            writes: vec![0; len],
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

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && p.x < W && p.y < H {
                let i = (p.y * W + p.x) as usize;
                self.color[i] = Some(c);
                self.writes[i] += 1;
            }
        }
        Ok(())
    }

    // Clipped before iterating, so that huge areas stay cheap.
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let visible = area.intersection(&self.bounding_box());
        self.draw_iter(visible.points().map(|p| Pixel(p, color)))
    }
}

#[derive(Clone, Copy, Debug)]
struct Background {
    color: Option<Rgb565>,
    border: Option<Rgb565>,
    width: u32,
}

fn style(background: Background) -> LegendStyle<Rgb565> {
    let mut style = LegendStyle::<Rgb565>::new();
    style.background.color = background.color;
    style.background.border_color = background.border;
    style.background.border_width = background.width;
    style
}

const BARE: Background = Background {
    color: None,
    border: None,
    width: 0,
};

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    }
}

fn draw_default(background: Background, visible: bool, viewport: Rectangle, fb: &mut Fb) {
    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopLeft);
    legend.add_entry("Ab", bar()).unwrap();
    legend.entries_mut()[0].set_visible(visible);
    legend.set_style(style(background));
    DefaultLegendRenderer::new()
        .render(&legend, viewport, fb)
        .unwrap();
}

fn draw_standard(background: Background, visible: bool, viewport: Rectangle, fb: &mut Fb) {
    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::TopLeft);
    let mut entry = StandardLegendEntry::new("Ab", bar()).unwrap();
    entry.set_visible(visible);
    legend.add_entry(entry).unwrap();
    legend.set_style(style(background));
    StandardLegendRenderer::new()
        .render(&legend, viewport, fb)
        .unwrap();
}

type Draw = fn(Background, bool, Rectangle, &mut Fb);
const RENDERERS: [(&str, Draw); 2] = [("default", draw_default), ("standard", draw_standard)];

/// Full background, then the border, one pixel at a time.
fn reference_background(background: Background, viewport: Rectangle, fb: &mut Fb) {
    let Size { width, height } = viewport.size;
    for y in 0..H {
        for x in 0..W {
            let p = Point::new(x, y);
            if !viewport.contains(p) {
                continue;
            }
            if let Some(c) = background.color {
                Pixel(p, c).draw(fb).unwrap();
            }
            let dx = (x as i64 - viewport.top_left.x as i64) as u32;
            let dy = (y as i64 - viewport.top_left.y as i64) as u32;
            let b = background.width;
            let on_border = dx < b || dy < b || width - 1 - dx < b || height - 1 - dy < b;
            if let Some(c) = background.border.filter(|_| on_border) {
                Pixel(p, c).draw(fb).unwrap();
            }
        }
    }
}

fn backgrounds() -> Vec<Background> {
    let mut out = Vec::new();
    for color in [None, Some(BACKGROUND)] {
        for border in [None, Some(BORDER)] {
            for width in [0, 1, 2, 3, 5, 8, 13, 20, 40, u32::MAX / 2 + 1, u32::MAX] {
                out.push(Background {
                    color,
                    border,
                    width,
                });
            }
        }
    }
    out
}

fn viewports() -> Vec<Rectangle> {
    let mut out = Vec::new();
    // Inside the target, and partly or wholly outside it on every side.
    for (x, y) in [(3, 2), (-7, -5), (50, 30), (-100, 4), (4, 100)] {
        for w in [0, 1, 2, 3, 4, 7, 10, 16, 27, 41, 90] {
            for h in [0, 1, 2, 3, 5, 9, 16, 26, 60] {
                out.push(Rectangle::new(Point::new(x, y), Size::new(w, h)));
            }
        }
    }
    out
}

#[test]
fn picture_is_background_then_border_then_entries() {
    for (name, draw) in RENDERERS {
        for background in backgrounds() {
            for viewport in viewports() {
                let mut got = Fb::new();
                draw(background, true, viewport, &mut got);
                let mut want = Fb::new();
                reference_background(background, viewport, &mut want);
                draw(BARE, true, viewport, &mut want);
                assert!(
                    got.color == want.color,
                    "{name} renderer, {background:?}, {viewport:?}"
                );
            }
        }
    }
}

#[test]
fn background_and_border_write_every_pixel_once() {
    // The renderers draw nothing for a legend without entries, so the entry
    // here is hidden: only the background and the border are drawn.
    for (name, draw) in RENDERERS {
        for background in backgrounds() {
            for viewport in viewports() {
                let mut fb = Fb::new();
                draw(background, false, viewport, &mut fb);
                assert!(
                    fb.writes.iter().all(|&n| n <= 1),
                    "{name} renderer, {background:?}, {viewport:?}"
                );
            }
        }
    }
}

#[derive(Default)]
struct Count {
    pixels: u64,
}

impl OriginDimensions for Count {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for Count {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.pixels += pixels.into_iter().count() as u64;
        Ok(())
    }
}

#[test]
fn a_120x80_legend_writes_its_area_once() {
    let background = Background {
        color: Some(BACKGROUND),
        border: Some(BORDER),
        width: 1,
    };
    let viewport = Rectangle::new(Point::new(10, 10), Size::new(120, 80));

    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::TopLeft);
    let mut entry = StandardLegendEntry::new("Ab", bar()).unwrap();
    entry.set_visible(false);
    legend.add_entry(entry).unwrap();
    legend.set_style(style(background));
    let mut count = Count::default();
    StandardLegendRenderer::new()
        .render(&legend, viewport, &mut count)
        .unwrap();
    assert_eq!(count.pixels, 120 * 80);
}
