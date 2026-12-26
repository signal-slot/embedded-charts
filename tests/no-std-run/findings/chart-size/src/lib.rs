//! What every image shares: a one-bit frame buffer, its checksum, and output
//! over semihosting. It does not use `core::fmt`, which would hide whether the
//! library links it.
#![no_std]

use cortex_m_rt::{exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hio};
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

/// The whole frame.
pub fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W as u32, H as u32))
}

fn print(text: &str) {
    if let Ok(mut out) = hio::hstdout() {
        let _ = out.write_all(text.as_bytes());
    }
}

fn print_hex(value: u32) {
    let mut text = [0; 8];
    for (i, digit) in text.iter_mut().enumerate() {
        let nibble = (value >> (28 - 4 * i)) as u8 & 15;
        *digit = nibble + if nibble < 10 { b'0' } else { b'a' - 10 };
    }
    print(core::str::from_utf8(&text).unwrap_or("?"));
}

/// Draws into an empty frame and prints `<name> <ok|error> fnv=<hex> lit=<hex>`.
pub fn show(name: &str, draw: impl FnOnce(&mut Frame) -> bool) {
    let mut frame = Frame {
        bits: [0; W * H / 8],
    };
    let ok = draw(&mut frame);
    let (mut fnv, mut lit) = (0x811C_9DC5_u32, 0);
    for byte in frame.bits {
        fnv = (fnv ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        lit += byte.count_ones();
    }
    print(name);
    print(if ok { " ok fnv=" } else { " error fnv=" });
    print_hex(fnv);
    print(" lit=");
    print_hex(lit);
    print("\n");
}

/// Ends the emulator with status 0.
pub fn done() -> ! {
    print("DONE\n");
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        cortex_m::asm::wfi();
    }
}

fn stop(reason: &str) -> ! {
    print(reason);
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::wfi();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    stop("PANIC\n")
}

#[exception]
unsafe fn HardFault(_: &ExceptionFrame) -> ! {
    stop("HARDFAULT\n")
}
