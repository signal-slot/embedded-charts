//! A draw target that keeps the picture and, if asked, the calls that made it.

use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// A pixel nothing was drawn on. No chart here draws this colour.
pub const EMPTY: u16 = 0x0001;

/// Most calls that are recorded.
pub const CALLS: usize = 16384;

/// A `fill_solid` rectangle, or the box around the pixels of one `draw_iter`.
#[derive(Clone, Copy)]
pub struct Call {
    pub color: u16,
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

pub const NO_CALL: Call = Call {
    color: EMPTY,
    x0: 0,
    y0: 0,
    x1: 0,
    y1: 0,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Record {
    Nothing,
    /// `fill_solid` calls of these colours.
    Fills([u16; 8]),
    /// Every `draw_iter` call.
    Pixels,
}

/// Bytes of margin around the display, so that pixels that a chart draws
/// outside it are kept and curves can be followed there.
pub const fn pad(w: u32, h: u32) -> u32 {
    (if w < h { w } else { h }) / 4 + 16
}

/// Pixels that a canvas for a `w` x `h` display needs.
pub const fn buffer_len(w: u32, h: u32) -> usize {
    ((w + 2 * pad(w, h)) * (h + 2 * pad(w, h))) as usize
}

pub fn raw(color: Rgb565) -> u16 {
    RawU16::from(color).into_inner()
}

pub struct Canvas<'a> {
    px: &'a mut [u16],
    calls: &'a mut [Call; CALLS],
    pub w: i32,
    pub h: i32,
    pub pad: i32,
    record: Record,
    used: usize,
    /// A call was lost because `CALLS` were already recorded.
    pub overflow: bool,
}

impl<'a> Canvas<'a> {
    pub fn new(px: &'a mut [u16], calls: &'a mut [Call; CALLS], w: u32, h: u32) -> Self {
        assert!(px.len() >= buffer_len(w, h));
        let mut canvas = Canvas {
            px,
            calls,
            w: w as i32,
            h: h as i32,
            pad: pad(w, h) as i32,
            record: Record::Nothing,
            used: 0,
            overflow: false,
        };
        canvas.reset(Record::Nothing);
        canvas
    }

    /// Empty the picture and the record.
    pub fn reset(&mut self, record: Record) {
        let len = buffer_len(self.w as u32, self.h as u32);
        self.px[..len].fill(EMPTY);
        self.record = record;
        self.used = 0;
        self.overflow = false;
    }

    fn stride(&self) -> i32 {
        self.w + 2 * self.pad
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (cx, cy) = (x + self.pad, y + self.pad);
        let inside = cx >= 0 && cy >= 0 && cx < self.stride() && cy < self.h + 2 * self.pad;
        inside.then(|| (cy * self.stride() + cx) as usize)
    }

    /// The colour at `(x, y)`; `EMPTY` outside the canvas.
    pub fn get(&self, x: i32, y: i32) -> u16 {
        self.index(x, y).map_or(EMPTY, |i| self.px[i])
    }

    pub fn calls(&self) -> &[Call] {
        &self.calls[..self.used]
    }

    /// The recorded calls of one colour, in the order they were made.
    pub fn calls_of(&self, color: u16) -> impl Iterator<Item = &Call> {
        self.calls().iter().filter(move |c| c.color == color)
    }

    fn push(&mut self, call: Call) {
        if self.used < CALLS {
            self.calls[self.used] = call;
            self.used += 1;
        } else {
            self.overflow = true;
        }
    }
}

impl OriginDimensions for Canvas<'_> {
    fn size(&self) -> Size {
        Size::new(self.w as u32, self.h as u32)
    }
}

impl DrawTarget for Canvas<'_> {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let mut call = Call {
            color: EMPTY,
            x0: i32::MAX,
            y0: i32::MAX,
            x1: i32::MIN,
            y1: i32::MIN,
        };
        for Pixel(p, color) in pixels {
            let color = raw(color);
            call.color = color;
            call.x0 = call.x0.min(p.x);
            call.y0 = call.y0.min(p.y);
            call.x1 = call.x1.max(p.x);
            call.y1 = call.y1.max(p.y);
            if let Some(i) = self.index(p.x, p.y) {
                self.px[i] = color;
            }
        }
        if self.record == Record::Pixels && call.x0 <= call.x1 {
            self.push(call);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let color = raw(color);
        if area.size.width == 0 || area.size.height == 0 {
            return Ok(());
        }
        let x0 = area.top_left.x;
        let y0 = area.top_left.y;
        let x1 = x0.saturating_add(area.size.width as i32 - 1);
        let y1 = y0.saturating_add(area.size.height as i32 - 1);
        if let Record::Fills(colors) = self.record {
            if colors.contains(&color) {
                self.push(Call {
                    color,
                    x0,
                    y0,
                    x1,
                    y1,
                });
            }
        }
        let pad = self.pad;
        for y in y0.max(-pad)..=y1.min(self.h + pad - 1) {
            let (a, b) = (x0.max(-pad), x1.min(self.w + pad - 1));
            if a <= b {
                let start = ((y + pad) * self.stride() + a + pad) as usize;
                self.px[start..start + (b - a + 1) as usize].fill(color);
            }
        }
        Ok(())
    }
}

impl Canvas<'_> {
    /// Whether all pixels of the colours `a` and `b` are one 8-connected
    /// piece. Changes the picture. `None` if `stack` is too small.
    pub fn one_piece(&mut self, a: u16, b: u16, stack: &mut [u32]) -> Option<bool> {
        const SEEN: u16 = 0x0002;
        let len = buffer_len(self.w as u32, self.h as u32);
        let stride = self.stride() as usize;
        let of_curve = |c: u16| c == a || c == b;
        let first = self.px[..len].iter().position(|&c| of_curve(c))?;
        self.px[first] = SEEN;
        stack[0] = first as u32;
        let mut used = 1;
        while used > 0 {
            used -= 1;
            let i = stack[used] as usize;
            let (x, y) = (i % stride, i / stride);
            for ny in y.saturating_sub(1)..=(y + 1).min(len / stride - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(stride - 1) {
                    let n = ny * stride + nx;
                    if of_curve(self.px[n]) {
                        if used == stack.len() {
                            return None;
                        }
                        self.px[n] = SEEN;
                        stack[used] = n as u32;
                        used += 1;
                    }
                }
            }
        }
        Some(!self.px[..len].iter().any(|&c| of_curve(c)))
    }
}
