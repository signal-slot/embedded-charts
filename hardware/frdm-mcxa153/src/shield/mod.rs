//! Optional output on the Waveshare 2.8" TFT Touch Shield (Rev2.1, ST7789V,
//! 320x240) on the FRDM-MCXA153's Arduino header; built only with the
//! `shield` cargo feature. See SHIELD.md for pins, jumpers and sources.
//!
//! The interface for drawing is [`St7789`], an embedded-graphics
//! `DrawTarget<Color = Rgb565>` + `OriginDimensions` of 320x240 (landscape).
//! For now the firmware only draws [`draw_test_frame`] once at boot.

mod mcu;
mod st7789;

pub use st7789::St7789;

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Dimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

/// Clocks, pin mux, LPSPI1, the panel's init sequence (which clears it to
/// black), then the backlight on.
pub fn init() -> St7789 {
    let d = St7789::new(mcu::init());
    mcu::backlight_on();
    d
}

/// Orientation and colour check: black panel, a 2-px white border and 12x12
/// squares in the corners: top-left red, top-right green, bottom-right blue,
/// bottom-left yellow. The squares sit in the outermost pixels, over the
/// border (the same geometry as `frdm_shield::draw_boot`, without its text).
pub fn draw_test_frame(d: &mut St7789) {
    const SIDE: u32 = 12;
    const BORDER: u32 = 2;
    let Size { width, height } = d.bounding_box().size;
    let (w, h) = (width as i32, height as i32);
    let (s, b) = (SIDE as i32, BORDER as i32);
    let rect =
        |x: i32, y: i32, rw: u32, rh: u32| Rectangle::new(Point::new(x, y), Size::new(rw, rh));
    let parts = [
        (rect(0, 0, width, height), Rgb565::BLACK),
        (rect(0, 0, width, BORDER), Rgb565::WHITE),
        (rect(0, h - b, width, BORDER), Rgb565::WHITE),
        (rect(0, 0, BORDER, height), Rgb565::WHITE),
        (rect(w - b, 0, BORDER, height), Rgb565::WHITE),
        (rect(0, 0, SIDE, SIDE), Rgb565::RED),
        (rect(w - s, 0, SIDE, SIDE), Rgb565::GREEN),
        (rect(w - s, h - s, SIDE, SIDE), Rgb565::BLUE),
        (rect(0, h - s, SIDE, SIDE), Rgb565::YELLOW),
    ];
    for (r, c) in parts {
        let _ = d.fill_solid(&r, c);
    }
}
