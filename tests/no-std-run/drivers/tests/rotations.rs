//! The decoders against the drivers in all four rotations, although the
//! examples use one: a decoder that ignored the orientation would pass there.

use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
};
use mipidsi::{
    interface::SpiInterface,
    models::ST7789,
    options::{ColorInversion, Orientation, Rotation},
    Builder,
};
use no_std_run_drivers::{
    bus::{Bus, DataPin, I2cBus, NoDelay, ResetPin, SpiBus},
    oled::Oled,
    tft::Tft,
};
use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};

/// Where a picture's pixel is after turning the picture clockwise.
fn turned(quarters: usize, (x, y): (i32, i32), (width, height): (i32, i32)) -> (usize, usize) {
    let (x, y) = match quarters {
        0 => (x, y),
        1 => (width - 1 - y, x),
        2 => (width - 1 - x, height - 1 - y),
        _ => (y, height - 1 - x),
    };
    (x as usize, y as usize)
}

#[test]
fn ssd1306_rotations() {
    let rotations = [
        DisplayRotation::Rotate0,
        DisplayRotation::Rotate90,
        DisplayRotation::Rotate180,
        DisplayRotation::Rotate270,
    ];
    for (quarters, rotation) in rotations.into_iter().enumerate() {
        let bus = Bus::new(Oled::new());
        let mut display = Ssd1306::new(
            I2CDisplayInterface::new(I2cBus(&bus)),
            DisplaySize128x64,
            rotation,
        )
        .into_buffered_graphics_mode();
        display.init().unwrap();
        Pixel(Point::new(10, 3), BinaryColor::On)
            .draw(&mut display)
            .unwrap();
        display.flush().unwrap();
        let mut panel = bus.panel.borrow_mut();
        panel.check_visible();
        assert_eq!(panel.report.to_string(), "none");
        let expected = turned(quarters, (10, 3), (128, 64));
        for (x, y) in (0..64).flat_map(|y| (0..128).map(move |x| (x, y))) {
            assert_eq!(panel.lit(x, y), (x, y) == expected, "{quarters}: {x},{y}");
        }
    }
}

#[test]
fn st7789_rotations() {
    let rotations = [
        Rotation::Deg0,
        Rotation::Deg90,
        Rotation::Deg180,
        Rotation::Deg270,
    ];
    for (quarters, rotation) in rotations.into_iter().enumerate() {
        let bus = Bus::new(Tft::new());
        let mut buffer = [0; 64];
        let interface = SpiInterface::new(SpiBus(&bus), DataPin(&bus), &mut buffer);
        let mut display = Builder::new(ST7789, interface)
            .reset_pin(ResetPin(&bus))
            .display_size(240, 240)
            .invert_colors(ColorInversion::Inverted)
            .orientation(Orientation::new().rotate(rotation))
            .init(&mut NoDelay)
            .unwrap();
        display.clear(Rgb565::BLACK).unwrap();
        Pixel(Point::new(10, 3), Rgb565::RED)
            .draw(&mut display)
            .unwrap();
        let mut panel = bus.panel.borrow_mut();
        panel.check_visible();
        assert_eq!(panel.report.to_string(), "none");
        assert_eq!(panel.off_glass, 0);
        let expected = turned(quarters, (10, 3), (240, 240));
        for (x, y) in (0..240).flat_map(|y| (0..240).map(move |x| (x, y))) {
            let colour = if (x, y) == expected { 0xf800 } else { 0 };
            assert_eq!(panel.colour(x, y), colour, "{quarters}: {x},{y}");
        }
    }
}
