//! Frame buffer and start code of the images.
use core::hint::black_box;
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

const W: usize = 64;
const H: usize = 48;

/// One bit per pixel, row by row.
pub struct Frame {
    bits: [u8; W * H / 8],
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Frame {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(p, color) in pixels {
            if p.x >= 0 && p.y >= 0 && p.x < W as i32 && p.y < H as i32 {
                let i = p.y as usize * W + p.x as usize;
                let mask = 1 << (i % 8);
                if color.is_on() {
                    self.bits[i / 8] |= mask;
                } else {
                    self.bits[i / 8] &= !mask;
                }
            }
        }
        Ok(())
    }
}

/// The whole frame, unknown to the compiler.
pub fn viewport() -> Rectangle {
    black_box(Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)))
}

/// Draws into an empty frame and keeps the result alive.
pub fn show(draw: fn(&mut Frame) -> bool) -> ! {
    let mut frame = Frame {
        bits: [0; W * H / 8],
    };
    black_box(draw(&mut frame));
    black_box(&frame.bits);
    stop()
}

extern "C" {
    fn start() -> !;
}

#[no_mangle]
extern "C" fn reset() -> ! {
    // SAFETY: every image defines it with `image!`
    unsafe { start() }
}

/// Initial stack pointer, reset, NMI and hard fault
#[repr(C)]
struct Vectors(u32, [extern "C" fn() -> !; 3]);

#[link_section = ".vectors"]
#[used]
static VECTORS: Vectors = Vectors(0x2000_8000, [reset, stop, stop]);

extern "C" fn stop() -> ! {
    loop {
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    stop()
}
