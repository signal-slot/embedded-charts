//! Pins the frames of the three FRDM-MCXA153 board scenarios.
//!
//! Replays `hardware/frdm-mcxa153/src/main.rs` (same data, builder calls and
//! viewport) into a host 128x64 one-bit frame buffer laid out as the board
//! harness lays it out, and hashes it with the board's FNV-1a (32-bit, over the
//! packed bytes, bit `i % 8` of byte `i / 8` for pixel `y * 128 + x`). The
//! numbers can therefore be compared with the `fnv=` values printed on the board.
//!
//! The board uses micromath for trigonometry; a host build uses whatever math
//! backend is active, so a pixel may differ from the board. If a hash changes,
//! explain why in the change that updates it.
#![cfg(all(feature = "line", feature = "bar", feature = "pie"))]

use core::convert::Infallible;
use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

const W: usize = 128;
const H: usize = 64;

struct FrameBuffer {
    bits: [u8; W * H / 8],
}

impl FrameBuffer {
    fn new() -> Self {
        Self {
            bits: [0; W * H / 8],
        }
    }

    fn fnv(&self) -> u32 {
        let mut h: u32 = 0x811C_9DC5;
        for b in self.bits {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
        h
    }

    fn lit(&self) -> u32 {
        self.bits.iter().map(|b| b.count_ones()).sum()
    }
}

impl OriginDimensions for FrameBuffer {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for FrameBuffer {
    type Color = BinaryColor;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                let i = p.y as usize * W + p.x as usize;
                let mask = 1u8 << (i % 8);
                if c.is_on() {
                    self.bits[i / 8] |= mask;
                } else {
                    self.bits[i / 8] &= !mask;
                }
            }
        }
        Ok(())
    }
}

type Series = StaticDataSeries<Point2D, 256>;

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W as u32, H as u32))
}

fn draw_line(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for i in 0..32u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        let _ = data.push(Point2D::new(x, y));
    }
    match LineChart::builder().line_color(BinaryColor::On).build() {
        Ok(chart) => chart.draw(&data, chart.config(), viewport, fb).is_ok(),
        Err(_) => false,
    }
}

fn draw_bars(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for (i, v) in [30.0f32, 50.0, 20.0, 60.0, 40.0, 55.0].iter().enumerate() {
        let _ = data.push(Point2D::new(i as f32, *v));
    }
    match BarChart::builder()
        .bar_width(BarWidth::Fixed(12))
        .colors(&[BinaryColor::On])
        .build()
    {
        Ok(chart) => chart.draw(&data, chart.config(), viewport, fb).is_ok(),
        Err(_) => false,
    }
}

fn draw_pie(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for (i, v) in [30.0f32, 25.0, 20.0, 15.0, 10.0].iter().enumerate() {
        let _ = data.push(Point2D::new(i as f32 + 1.0, *v));
    }
    match PieChart::builder()
        .radius(28)
        .colors(&[BinaryColor::On, BinaryColor::Off])
        .build()
    {
        Ok(chart) => chart.draw(&data, chart.config(), viewport, fb).is_ok(),
        Err(_) => false,
    }
}

fn run(draw: fn(&mut FrameBuffer, Rectangle) -> bool) -> (u32, u32) {
    let mut fb = FrameBuffer::new();
    assert!(draw(&mut fb, viewport()));
    (fb.fnv(), fb.lit())
}

#[test]
fn line32_frame() {
    let frame = run(draw_line);
    #[cfg(feature = "floating-point")]
    assert_eq!(frame, (0x0072_c9ca, 371));
    #[cfg(not(feature = "floating-point"))]
    let _ = frame;
}

#[test]
fn bar6_frame() {
    // Was (0x20ba_a026, 1788). Re-pinned because bars now start at zero: the
    // values 30, 50, 20, 60, 40, 55 are 22, 37, 15, 44, 29 and 40 pixels high
    // instead of 11, 33, 1, 44, 22 and 38.
    assert_eq!(run(draw_bars), (0xe7dd_3be0, 2244));
}

#[test]
fn pie5_frame() {
    // Was (0x56d9_8751, 1498). Re-pinned for the horizontal-span pie fill: the
    // disc gained the 40 rim pixels (within radius + 0.5) that micromath's
    // approximate per-pixel sqrt used to leave out (23 more pixels lit). No
    // pixel was removed and no pixel changed slice.
    // Was (0x1d15_8da2, 1521) until the centre pixel got a slice colour (one
    // more pixel lit, no other pixel changed).
    let frame = run(draw_pie);
    #[cfg(feature = "floating-point")]
    assert_eq!(frame, (0x0a97_4213, 1522));
    #[cfg(not(feature = "floating-point"))]
    let _ = frame;
}
