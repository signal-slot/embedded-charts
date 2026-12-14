//! Frame layout of the Waveshare 2.8" ST7789 shield (320x240, landscape) on
//! the FRDM-MCXA153. The board has no RAM for a 320x240 RGB565 frame, so the
//! panel shows chart-bench's 128x64 one-bit [`FrameBuffer`] scaled 2x and
//! centred under a label strip. Pure layout over any `DrawTarget<Color =
//! Rgb565>`: no hardware access, no alloc, no `core::fmt`.
#![no_std]

use chart_bench::{FrameBuffer, FB_HEIGHT, FB_WIDTH};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::{Rgb565, RgbColor, WebColors},
    primitives::Rectangle,
    text::Text,
    Drawable,
};

/// Panel width in pixels.
pub const WIDTH: u32 = 320;
/// Panel height in pixels.
pub const HEIGHT: u32 = 240;
/// Rows `0..STRIP_H` are the label strip.
pub const STRIP_H: u32 = 16;
/// Each buffer pixel is `SCALE`x`SCALE` panel pixels.
pub const SCALE: u32 = 2;
/// The scaled frame: 256x128 at (32, 64).
pub const BLIT: Rectangle = Rectangle::new(
    Point::new(32, 64),
    Size::new(FB_WIDTH as u32 * SCALE, FB_HEIGHT as u32 * SCALE),
);
/// Colour of a set buffer pixel.
pub const ON: Rgb565 = Rgb565::CSS_DEEP_SKY_BLUE;
/// Colour of a clear buffer pixel, the margins and the strip background.
pub const OFF: Rgb565 = Rgb565::BLACK;
/// Strip text colour.
pub const TEXT: Rgb565 = Rgb565::WHITE;
/// Characters that fit the strip (6 px each).
pub const MAX_CHARS: usize = 53;

const SIDE: u32 = 12;
const BORDER: u32 = 2;

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

/// Fixed-size text line built without `core::fmt`.
struct Line {
    buf: [u8; MAX_CHARS],
    n: usize,
}

impl Line {
    const fn new() -> Self {
        Self {
            buf: [0; MAX_CHARS],
            n: 0,
        }
    }

    /// Appends printable ASCII (anything else becomes `?`), dropping what
    /// does not fit.
    fn put(&mut self, s: &[u8]) {
        for &b in s.iter().take(MAX_CHARS - self.n) {
            self.buf[self.n] = if (0x20..0x7f).contains(&b) { b } else { b'?' };
            self.n += 1;
        }
    }

    fn hex(&mut self, v: u32) {
        let mut h = [0u8; 8];
        for (i, c) in h.iter_mut().enumerate() {
            *c = b"0123456789abcdef"[(v >> (28 - 4 * i) & 0xf) as usize];
        }
        self.put(&h);
    }

    fn dec(&mut self, mut v: u32) {
        let mut d = [0u8; 10];
        let mut i = d.len();
        loop {
            i -= 1;
            d[i] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        self.put(&d[i..]);
    }

    fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D, x: i32) -> Result<(), D::Error> {
        // Only printable ASCII is stored, so this is always valid UTF-8.
        let s = core::str::from_utf8(&self.buf[..self.n]).unwrap_or("");
        Text::new(s, Point::new(x, 11), MonoTextStyle::new(&FONT_6X10, TEXT)).draw(d)?;
        Ok(())
    }
}

/// Draws one frame: the label strip `<name> fnv=<8 hex> lit=<n>` and the
/// buffer scaled 2x at (32, 64), streamed with a single `fill_contiguous` over
/// [`BLIT`]; the strip and the margins around the blit are cleared with
/// `fill_solid`. A long `name` is truncated so the whole text fits
/// [`MAX_CHARS`].
pub fn draw_frame<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    fb: &FrameBuffer,
    name: &[u8],
) -> Result<(), D::Error> {
    // The tail is built first so the name only gets what is left.
    let mut tail = Line::new();
    tail.put(b" fnv=");
    tail.hex(fb.fnv());
    tail.put(b" lit=");
    tail.dec(fb.lit());
    let mut line = Line::new();
    line.put(&name[..name.len().min(MAX_CHARS - tail.n)]);
    line.put(&tail.buf[..tail.n]);

    d.fill_solid(&rect(0, 0, WIDTH, STRIP_H), OFF)?;
    line.draw(d, 4)?;

    let (bx, by) = (BLIT.top_left.x, BLIT.top_left.y);
    let (bw, bh) = (BLIT.size.width, BLIT.size.height);
    let (sy, sh) = (STRIP_H as i32, HEIGHT - STRIP_H);
    d.fill_solid(&rect(0, sy, bx as u32, sh), OFF)?;
    d.fill_solid(&rect(bx + bw as i32, sy, WIDTH - bx as u32 - bw, sh), OFF)?;
    d.fill_solid(&rect(bx, sy, bw, (by - sy) as u32), OFF)?;
    d.fill_solid(&rect(bx, by + bh as i32, bw, HEIGHT - by as u32 - bh), OFF)?;

    let bytes = fb.bytes();
    let pixels = (0..bw * bh).map(|i| {
        let (x, y) = ((i % bw) / SCALE, (i / bw) / SCALE);
        let j = (y * FB_WIDTH as u32 + x) as usize;
        if bytes[j / 8] >> (j % 8) & 1 != 0 {
            ON
        } else {
            OFF
        }
    });
    d.fill_contiguous(&BLIT, pixels)
}

/// Draws the calibration pattern: black panel, 2-px white border, 12x12
/// squares in the corners (top-left red, top-right green, bottom-right blue,
/// bottom-left yellow) and the strip text `frdm-mcxa153 shield ready`, which
/// starts at x = 16 so the top-left square does not cover it.
pub fn draw_boot<D: DrawTarget<Color = Rgb565>>(d: &mut D) -> Result<(), D::Error> {
    let (w, h, s) = (WIDTH as i32, HEIGHT as i32, SIDE as i32);
    let b = BORDER as i32;
    d.fill_solid(&rect(0, 0, WIDTH, HEIGHT), OFF)?;
    d.fill_solid(&rect(0, 0, WIDTH, BORDER), Rgb565::WHITE)?;
    d.fill_solid(&rect(0, h - b, WIDTH, BORDER), Rgb565::WHITE)?;
    d.fill_solid(&rect(0, 0, BORDER, HEIGHT), Rgb565::WHITE)?;
    d.fill_solid(&rect(w - b, 0, BORDER, HEIGHT), Rgb565::WHITE)?;
    d.fill_solid(&rect(0, 0, SIDE, SIDE), Rgb565::RED)?;
    d.fill_solid(&rect(w - s, 0, SIDE, SIDE), Rgb565::GREEN)?;
    d.fill_solid(&rect(w - s, h - s, SIDE, SIDE), Rgb565::BLUE)?;
    d.fill_solid(&rect(0, h - s, SIDE, SIDE), Rgb565::YELLOW)?;
    let mut line = Line::new();
    line.put(b"frdm-mcxa153 shield ready");
    line.draw(d, 16)
}
