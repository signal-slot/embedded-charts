//! A legend viewport with a negative origin and a dimension above `i32::MAX`
//! fits `i32` with its end, but the offset of its far border strip does not.
//! The strip must still be drawn in the right place, without an overflow.
//!
//! The entry is hidden, so the renderer draws the background and the border
//! and nothing else.

use embedded_charts::{
    error::ChartError,
    legend::{
        traits::{Legend, LegendEntry, LegendRenderer, StandardLegendRenderer},
        types::StandardLegendEntry,
        LegendEntryType, LegendPosition, LegendStyle, StandardLegend,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Records the areas of the solid fills and draws nothing.
struct Fills(Vec<Rectangle>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(64, 48)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, _: I) -> Result<(), ()> {
        panic!("the background and the border are solid fills");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), ()> {
        self.0.push(*area);
        Ok(())
    }
}

fn render(viewport: Rectangle, border_width: u32) -> (Result<(), ChartError>, Vec<Rectangle>) {
    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::TopLeft);
    let mut entry = StandardLegendEntry::new(
        "a",
        LegendEntryType::Bar {
            color: Rgb565::RED,
            border_color: None,
            border_width: 0,
        },
    )
    .unwrap();
    entry.set_visible(false);
    legend.add_entry(entry).unwrap();

    let mut style = LegendStyle::<Rgb565>::new();
    style.background.color = Some(Rgb565::new(28, 56, 28));
    style.background.border_color = Some(Rgb565::new(8, 16, 8));
    style.background.border_width = border_width;
    legend.set_style(style);

    let mut target = Fills(Vec::new());
    let result = StandardLegendRenderer::new().render(&legend, viewport, &mut target);
    (result, target.0)
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// `areas` are the background, then the top, bottom, left and right strips.
fn draws(viewport: Rectangle, border_width: u32, areas: [Rectangle; 5]) {
    let (result, fills) = render(viewport, border_width);
    assert_eq!(result, Ok(()));
    assert_eq!(fills, areas);
}

#[test]
fn right_strip_of_a_wide_viewport_left_of_the_origin() {
    draws(
        rect(-2_000_000_000, 0, 3_000_000_000, 20),
        2,
        [
            rect(-1_999_999_998, 2, 2_999_999_996, 16),
            rect(-2_000_000_000, 0, 3_000_000_000, 2),
            rect(-2_000_000_000, 18, 3_000_000_000, 2),
            rect(-2_000_000_000, 2, 2, 16),
            rect(999_999_998, 2, 2, 16),
        ],
    );
}

#[test]
fn bottom_strip_of_a_tall_viewport_above_the_origin() {
    draws(
        rect(0, -2_000_000_000, 20, 3_000_000_000),
        2,
        [
            rect(2, -1_999_999_998, 16, 2_999_999_996),
            rect(0, -2_000_000_000, 20, 2),
            rect(0, 999_999_998, 20, 2),
            rect(0, -1_999_999_998, 2, 2_999_999_996),
            rect(18, -1_999_999_998, 2, 2_999_999_996),
        ],
    );
}

#[test]
fn right_strip_at_an_offset_above_i32_max() {
    draws(
        rect(-10, 0, 2_147_483_649, 20),
        1,
        [
            rect(-9, 1, 2_147_483_647, 18),
            rect(-10, 0, 2_147_483_649, 1),
            rect(-10, 19, 2_147_483_649, 1),
            rect(-10, 1, 1, 18),
            rect(2_147_483_638, 1, 1, 18),
        ],
    );
}

#[test]
fn bottom_strip_at_an_offset_above_i32_max() {
    draws(
        rect(0, -10, 20, 2_147_483_649),
        1,
        [
            rect(1, -9, 18, 2_147_483_647),
            rect(0, -10, 20, 1),
            rect(0, 2_147_483_638, 20, 1),
            rect(0, -9, 1, 2_147_483_647),
            rect(19, -9, 1, 2_147_483_647),
        ],
    );
}
