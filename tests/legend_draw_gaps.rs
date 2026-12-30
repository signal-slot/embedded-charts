//! Legend behaviour that no other test notices: emptiness and visible counts,
//! borders that must not reach the display, layout rectangles and
//! `render_entry`.

use embedded_charts::legend::{
    types::StandardLegendEntry, DefaultLegend, DefaultLegendEntry, DefaultLegendRenderer, Legend,
    LegendEntry, LegendEntryType, LegendOrientation, LegendPosition, LegendRenderer,
    StandardLegend, StandardLegendRenderer,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Records pixel writes and solid fills.
#[derive(Default)]
struct Rec {
    pixels: Vec<(Point, Rgb565)>,
    fills: Vec<(Rectangle, Rgb565)>,
}

impl OriginDimensions for Rec {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for Rec {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.pixels
            .extend(pixels.into_iter().map(|Pixel(p, c)| (p, c)));
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fills.push((*area, color));
        Ok(())
    }
}

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    }
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

fn standard(labels: &[&str]) -> StandardLegend<Rgb565> {
    let mut legend = StandardLegend::new(LegendPosition::TopRight);
    for label in labels {
        legend
            .add_entry(StandardLegendEntry::new(label, bar()).unwrap())
            .unwrap();
    }
    legend
}

#[test]
fn is_empty_follows_the_entries() {
    let mut legend = standard(&[]);
    assert!(Legend::is_empty(&legend));
    legend
        .add_entry(StandardLegendEntry::new("a", bar()).unwrap())
        .unwrap();
    assert!(!Legend::is_empty(&legend));
}

#[test]
fn visible_entry_count_skips_hidden() {
    let mut legend = standard(&["a", "b", "c"]);
    legend.entries_mut()[1].set_visible(false);
    assert_eq!(Legend::visible_entry_count(&legend), 2);
}

/// Solid fills in the border colour when a legend with that border is drawn.
fn border_fills(width: u32, viewport: Rectangle) -> usize {
    let mut legend = standard(&["a"]);
    let mut style = legend.style().clone();
    style.background.border_color = Some(Rgb565::BLUE);
    style.background.border_width = width;
    legend.set_style(style);
    let mut target = Rec::default();
    StandardLegendRenderer::new()
        .render(&legend, viewport, &mut target)
        .unwrap();
    // The border is blue, the entry symbol red.
    target
        .fills
        .iter()
        .filter(|(_, color)| *color == Rgb565::BLUE)
        .count()
}

#[test]
fn zero_width_border_makes_no_draw_call() {
    assert_eq!(border_fills(1, rect(10, 10, 100, 40)), 4);
    assert_eq!(border_fills(0, rect(10, 10, 100, 40)), 0);
}

#[test]
fn zero_size_viewport_border_makes_no_draw_call() {
    assert_eq!(border_fills(1, rect(10, 10, 0, 40)), 0);
}

#[test]
fn standard_calculate_layout_rects() {
    let mut legend = standard(&["ab", "c"]);
    let renderer = StandardLegendRenderer::new();
    let viewport = rect(10, 20, 200, 100);
    assert_eq!(
        renderer.calculate_layout(&legend, viewport).unwrap()[..],
        [rect(10, 20, 200, 16), rect(10, 40, 200, 16)]
    );
    legend.set_orientation(LegendOrientation::Horizontal);
    assert_eq!(
        renderer.calculate_layout(&legend, viewport).unwrap()[..],
        [rect(10, 20, 40, 16), rect(54, 20, 34, 16)]
    );
}

#[test]
fn default_calculate_layout_rects() {
    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopRight);
    legend.add_entry("ab", bar()).unwrap();
    legend.add_entry("c", bar()).unwrap();
    let renderer = DefaultLegendRenderer::new();
    assert_eq!(
        renderer
            .calculate_layout(&legend, rect(10, 20, 200, 100))
            .unwrap()[..],
        [rect(10, 20, 200, 16), rect(10, 40, 200, 16)]
    );
}

#[test]
fn default_render_entry_draws_symbol_and_black_label() {
    let entry = DefaultLegendEntry::new("ab", bar()).unwrap();
    let mut target = Rec::default();
    DefaultLegendRenderer::new()
        .render_entry(&entry, rect(10, 20, 100, 16), &mut target)
        .unwrap();
    assert!(target.fills.iter().any(|&(_, c)| c == Rgb565::RED));
    assert!(target
        .fills
        .iter()
        .any(|&(r, c)| r.top_left.x >= 35 && c == Rgb565::BLACK));
    // The label too arrives only as solid fills.
    assert_eq!(target.pixels, []);
}
