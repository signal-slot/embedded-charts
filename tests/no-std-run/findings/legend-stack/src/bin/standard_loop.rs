//! Three `StandardLegend`s of 4 entries, each built in a loop and drawn: the
//! shape of the emulator scenario `legend_render`.
#![no_std]
#![no_main]

use core::hint::black_box;
use embedded_charts::legend::{
    LegendBuilder, LegendEntryType, LegendOrientation, LegendPosition, LegendRenderer,
    StandardLegendBuilder, StandardLegendRenderer,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use legend_stack::Frame;

fn case(frame: &mut Frame) -> bool {
    let bar = |color| LegendEntryType::Bar {
        color,
        border_color: Some(Rgb565::WHITE),
        border_width: 2,
    };
    let columns = [
        [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE, Rgb565::CYAN],
        [Rgb565::GREEN, Rgb565::BLUE, Rgb565::CYAN, Rgb565::RED],
        [Rgb565::BLUE, Rgb565::CYAN, Rgb565::RED, Rgb565::GREEN],
    ];
    let mut x = 0;
    for column in columns {
        let mut builder = StandardLegendBuilder::<Rgb565>::new()
            .position(LegendPosition::Right)
            .orientation(LegendOrientation::Vertical)
            .professional_style();
        for color in column {
            builder = match builder.add_entry("ab", black_box(bar(color))) {
                Ok(builder) => builder,
                Err(_) => return false,
            };
        }
        let Ok(legend) = builder.build() else {
            return false;
        };
        let area = black_box(Rectangle::new(Point::new(x, 0), Size::new(42, 64)));
        if StandardLegendRenderer::new()
            .render(&legend, area, frame)
            .is_err()
        {
            return false;
        }
        x += 43;
    }
    true
}

legend_stack::image!("standard_loop", case);
