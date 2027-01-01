//! The shield's ST7789V panel (240x320 RAM, shown as 320x240 landscape) as
//! an embedded-graphics `DrawTarget<Color = Rgb565>`.
//!
//! Commands and bits from the Sitronix ST7789VW datasheet (linked from the
//! Waveshare wiki); the panel tuning table and the rotation values are those
//! of Waveshare's own demo (`2inch8_TFT_Touch_Shield_code.zip`,
//! `Arduino/lib/LCD/LCD.cpp`, `lcd_init` and `setRotation`).
//!
//! Nothing here has run on a board yet. If the boot test frame (see
//! SHIELD.md) looks wrong, flip one of the three constants below.

use super::mcu::Bus;
use core::convert::Infallible;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Dimensions, OriginDimensions, Size},
    pixelcolor::{IntoStorage, Rgb565},
    primitives::{PointsIter, Rectangle},
    Pixel,
};

// --- Panel orientation and colour: flip these after looking at the panel --

/// MADCTL bits: MY (0x80, mirror rows), MX (0x40, mirror columns), MV (0x20,
/// swap rows and columns), ML (0x10), RGB/BGR (0x08, see `BGR`).
///
/// `0xA0` (MY | MV) is Waveshare's `Rotation_90_D`: landscape, 320x240.
/// Landscape turned by 180 degrees is `0x60` (MX | MV), Waveshare's
/// `Rotation_270_D`. Mirrored images, with MV set: toggle MY (left-right)
/// or MX (top-bottom). Portrait (`0x00` or `0xC0`) also makes the target 240x320
/// (the size follows MV), but the chart layout expects 320x240.
pub const MADCTL: u8 = 0xA0;

/// `true` sets MADCTL's BGR bit. Waveshare's demo leaves it clear and
/// writes RGB565 red as 0xF800. If the red and blue corner squares of the
/// test frame are swapped (red at the bottom right, blue at the top left,
/// with green and yellow in place), set this to `true`.
pub const BGR: bool = false;

/// `true` sends INVON (0x21), `false` INVOFF (0x20). Waveshare's demo sends
/// neither, so the panel runs with inversion off. If the test frame shows a
/// white background with a black border and cyan/magenta/yellow/blue corners
/// (every colour inverted), set this to `true`.
pub const INVERT: bool = false;

// ---------------------------------------------------------------------------

const MADCTL_MV: u8 = 0x20;
const MADCTL_BGR: u8 = 0x08;

/// Visible size: 320x240 when MADCTL swaps rows and columns.
pub const SIZE: Size = if MADCTL & MADCTL_MV != 0 {
    Size::new(320, 240)
} else {
    Size::new(240, 320)
};

const SWRESET: u8 = 0x01;
const SLPOUT: u8 = 0x11;
const NORON: u8 = 0x13;
const INVOFF: u8 = 0x20;
const INVON: u8 = 0x21;
const DISPON: u8 = 0x29;
const CASET: u8 = 0x2A;
const RASET: u8 = 0x2B;
const RAMWR: u8 = 0x2C;
const MADCTL_CMD: u8 = 0x36;
const COLMOD: u8 = 0x3A;
/// COLMOD: 65K colours, 16 bits per pixel (RGB565, two bytes, MSB first).
const COLMOD_RGB565: u8 = 0x55;

/// Waveshare's panel tuning (LCD.cpp, ST7789 branch): porch, gate, VCOM,
/// power and gamma settings, as (command, parameters).
const TUNING: [(u8, &[u8]); 11] = [
    (0xB2, &[0x0C, 0x0C, 0x00, 0x33, 0x33]), // PORCTRL
    (0xB7, &[0x35]),                         // GCTRL
    (0xBB, &[0x28]),                         // VCOMS
    (0xC0, &[0x3C]),                         // LCMCTRL
    (0xC2, &[0x01]),                         // VDVVRHEN
    (0xC3, &[0x0B]),                         // VRHS
    (0xC4, &[0x20]),                         // VDVS
    (0xC6, &[0x0F]),                         // FRCTRL2: 60 Hz
    (0xD0, &[0xA4, 0xA1]),                   // PWCTRL1
    (
        0xE0, // PVGAMCTRL
        &[
            0xD0, 0x01, 0x08, 0x0F, 0x11, 0x2A, 0x36, 0x55, 0x44, 0x3A, 0x0B, 0x06, 0x11, 0x20,
        ],
    ),
    (
        0xE1, // NVGAMCTRL
        &[
            0xD0, 0x02, 0x07, 0x0A, 0x0B, 0x18, 0x34, 0x43, 0x4A, 0x2B, 0x1B, 0x1C, 0x22, 0x1F,
        ],
    ),
];

/// Busy-waits at least `ms` milliseconds at any core clock up to the
/// MCXA153's 96 MHz maximum (shorter clocks only wait longer).
fn delay_ms(ms: u32) {
    cortex_m::asm::delay(ms * 96_000);
}

/// The panel. Every drawing call sets a CASET/RASET window once and streams
/// RAMWR data; `draw_iter` sets a one-pixel window per pixel.
pub struct St7789 {
    bus: Bus,
}

impl St7789 {
    /// Runs the init sequence on a bus from `mcu::init` and clears the panel
    /// RAM to black before DISPON (no power-on garbage is shown). Does not
    /// switch the backlight on.
    pub fn new(bus: Bus) -> Self {
        let mut d = St7789 { bus };
        // The panel's RESET pin follows the Arduino RESET line, which a
        // debugger reset does not necessarily pulse: reset in software.
        d.command(SWRESET, &[]);
        delay_ms(150);
        d.command(SLPOUT, &[]);
        delay_ms(120);
        d.command(COLMOD, &[COLMOD_RGB565]);
        d.command(MADCTL_CMD, &[MADCTL | if BGR { MADCTL_BGR } else { 0 }]);
        for (cmd, args) in TUNING {
            d.command(cmd, args);
        }
        d.command(if INVERT { INVON } else { INVOFF }, &[]);
        d.command(NORON, &[]);
        let all = d.bounding_box();
        d.fill(&all, Rgb565::new(0, 0, 0));
        d.command(DISPON, &[]);
        delay_ms(20);
        d
    }

    /// One command byte (D/CX low) and its parameters (D/CX high), with CS
    /// low for the whole transaction.
    fn command(&mut self, cmd: u8, args: &[u8]) {
        let b = &mut self.bus;
        b.dc(false);
        b.select();
        b.byte(cmd);
        b.flush();
        b.dc(true);
        for &a in args {
            b.byte(a);
        }
        b.flush();
        b.deselect();
    }

    /// Sets the window to `r` (inside the panel, not empty) and starts
    /// RAMWR: CS stays low and D/CX high until `end`.
    fn start(&mut self, r: &Rectangle) {
        let (x0, y0) = (r.top_left.x as u16, r.top_left.y as u16);
        let x1 = x0 + r.size.width as u16 - 1;
        let y1 = y0 + r.size.height as u16 - 1;
        let [a, b] = x0.to_be_bytes();
        let [c, d] = x1.to_be_bytes();
        self.command(CASET, &[a, b, c, d]);
        let [a, b] = y0.to_be_bytes();
        let [c, d] = y1.to_be_bytes();
        self.command(RASET, &[a, b, c, d]);
        let bus = &mut self.bus;
        bus.dc(false);
        bus.select();
        bus.byte(RAMWR);
        bus.flush();
        bus.dc(true);
    }

    #[inline(always)]
    fn pixel(&mut self, c: Rgb565) {
        let [hi, lo] = c.into_storage().to_be_bytes();
        self.bus.byte(hi);
        self.bus.byte(lo);
    }

    fn end(&mut self) {
        self.bus.flush();
        self.bus.deselect();
    }

    /// Fills `r`, already clipped to the panel and not empty.
    fn fill(&mut self, r: &Rectangle, c: Rgb565) {
        self.start(r);
        for _ in 0..r.size.width * r.size.height {
            self.pixel(c);
        }
        self.end();
    }
}

impl OriginDimensions for St7789 {
    fn size(&self) -> Size {
        SIZE
    }
}

impl DrawTarget for St7789 {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let bb = self.bounding_box();
        for Pixel(p, c) in pixels {
            if bb.contains(p) {
                self.start(&Rectangle::new(p, Size::new(1, 1)));
                self.pixel(c);
                self.end();
            }
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        let clip = area.intersection(&self.bounding_box());
        if clip.is_zero_sized() {
            return Ok(());
        }
        self.start(&clip);
        if clip == *area {
            let n = (area.size.width * area.size.height) as usize;
            for c in colors.into_iter().take(n) {
                self.pixel(c);
            }
        } else {
            // Partly outside: walk the whole area, send the visible pixels.
            for (p, c) in area.points().zip(colors) {
                if clip.contains(p) {
                    self.pixel(c);
                }
            }
        }
        self.end();
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        let clip = area.intersection(&self.bounding_box());
        if !clip.is_zero_sized() {
            self.fill(&clip, color);
        }
        Ok(())
    }
}
