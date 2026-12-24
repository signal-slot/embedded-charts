//! Shared pieces of the no-alloc link guard (issue #50).
//!
//! Every binary includes this file: `mod common;` from `main.rs`, and
//! `#[path = "../common.rs"] mod common;` from `src/bin/*.rs`.
//!
//! Entry convention (portable across the Cortex-M and RISC-V targets):
//!
//! ```ignore
//! #![no_std]
//! #![no_main]
//! #[path = "../common.rs"]
//! mod common;
//!
//! #[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
//! #[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
//! fn main() -> ! {
//!     // draw with black_box inputs into common::NullTarget / FrameBuffer,
//!     // then keep the result alive with black_box(target.checksum()).
//!     loop {
//!         core::hint::spin_loop();
//!     }
//! }
//! ```
//!
//! The runtime crates and linker scripts are chosen per target by
//! `Cargo.toml`, `.cargo/config.toml` and `build.rs`. Xtensa has no runtime
//! crate: `xtensa_entry` below is its entry point, so a binary needs no third
//! attribute on `main`.
#![allow(dead_code)]

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{BinaryColor, Rgb565},
    Pixel,
};

pub const W: u32 = 64;
pub const H: u32 = 48;

/// Entry point of the Xtensa images, exported as `main`, the symbol the other
/// runtimes emit. For linking only: nothing sets up a stack or `.bss`.
#[cfg(target_arch = "xtensa")]
#[export_name = "main"]
extern "C" fn xtensa_entry() -> ! {
    crate::main()
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

/// 1-bit framebuffer.
pub struct FrameBuffer {
    pub pixels: [BinaryColor; (W * H) as usize],
}

impl FrameBuffer {
    pub const fn new() -> Self {
        Self {
            pixels: [BinaryColor::Off; (W * H) as usize],
        }
    }
}

impl OriginDimensions for FrameBuffer {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for FrameBuffer {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < W && (p.y as u32) < H {
                self.pixels[(p.y as u32 * W + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
}

/// Rgb565 target that stores nothing but folds every pixel into a checksum,
/// so the drawing work cannot be optimised away.
pub struct NullTarget {
    sum: u32,
}

impl NullTarget {
    pub const fn new() -> Self {
        Self { sum: 0 }
    }

    pub fn checksum(&self) -> u32 {
        self.sum
    }
}

impl OriginDimensions for NullTarget {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for NullTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        use embedded_graphics::prelude::RgbColor;
        let mut sum = self.sum;
        for Pixel(p, c) in pixels {
            let raw = (u32::from(c.r()) << 11) | (u32::from(c.g()) << 5) | u32::from(c.b());
            sum = sum
                .rotate_left(5)
                .wrapping_add(raw ^ (p.x as u32).wrapping_mul(31) ^ (p.y as u32).wrapping_mul(131));
        }
        self.sum = sum;
        Ok(())
    }
}
