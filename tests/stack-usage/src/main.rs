//! Host-checkable replica of `hardware/frdm-mcxa153`: measures the stack of
//! the three board scenarios on QEMU `mps2-an505` (Cortex-M33). Built with
//! the `paths` feature it measures the anti-aliased and smoothed draw paths
//! instead (`aa_*`, `smooth_line`; see `paths.rs`): their chart features
//! change the base scenarios' code, so the two sets are separate builds.
//!
//! The scenarios (`draw_line`, `draw_bars`, `draw_pie`), the frame buffer and
//! the stack painting are copied from the board harness so that the numbers
//! compare. Differences from the board:
//!
//! - output goes over semihosting instead of RTT;
//! - no SysTick: QEMU cycle counts mean nothing, and leaving the timer off
//!   keeps the measurement deterministic (on the board a SysTick exception
//!   frame can land in the measured region and add a few dozen bytes);
//! - memory map of the mps2-an505 (see `memory.x`).
//!
//! For each scenario it prints one line:
//!
//! ```text
//! <name> ok=<bool> stack=<bytes> fnv=<hex> lit=<pixels>
//! ```
//!
//! `stack` is the bytes of stack the draw used below the caller's stack
//! pointer, including the 2092-byte `StaticDataSeries<Point2D, 256>` each
//! scenario builds on its own stack. `fnv` and `lit` describe the rendered
//! frame and are the same values the board prints, so a render change shows.
//! `scripts/stack_usage.sh` builds this, runs it and turns the lines into a
//! table.
#![no_std]
#![no_main]

#[cfg(feature = "paths")]
mod paths;

use core::hint::black_box;
use cortex_m_rt::{entry, exception};
use cortex_m_semihosting::{debug, hprintln};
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
const PAINT: u32 = 0xA5A5_A5A5;

#[exception]
unsafe fn HardFault(ef: &cortex_m_rt::ExceptionFrame) -> ! {
    hprintln!("HARDFAULT pc={:08x} lr={:08x}", ef.pc(), ef.lr());
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::nop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    hprintln!("PANIC");
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::nop();
    }
}

/// What `measure` needs of a frame buffer.
trait Frame: DrawTarget {
    fn clear(&mut self);
    fn fnv(&self) -> u32;
    fn lit(&self) -> u32;
}

/// One bit per pixel, row-major, as an SSD1306 driver keeps it.
struct FrameBuffer {
    bits: [u8; W * H / 8],
}

impl Frame for FrameBuffer {
    fn clear(&mut self) {
        self.bits = [0; W * H / 8];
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
    type Error = core::convert::Infallible;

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

extern "C" {
    /// End of .data/.bss: the lowest address the stack may grow down to.
    static mut __sheap: u32;
}

/// Fills the free stack below the current stack pointer with a pattern.
#[inline(never)]
fn paint_stack() {
    // No exception may push a frame into the region while it is painted.
    cortex_m::interrupt::free(|_| {
        let low = core::ptr::addr_of_mut!(__sheap);
        // Leave a margin for this function's own frame.
        let high = (cortex_m::register::msp::read() - 128) as *mut u32;
        let mut p = low;
        while p < high {
            // SAFETY: [__sheap, MSP - 128) is unused stack space on this
            // single-stack, heap-less firmware, and interrupts are off.
            unsafe {
                p.write_volatile(PAINT);
                p = p.add(1);
            }
        }
    });
}

/// Bytes of stack used below `top` since the last `paint_stack`.
#[inline(never)]
fn stack_used(top: u32) -> u32 {
    let mut p = core::ptr::addr_of!(__sheap);
    // SAFETY: reads inside the stack region painted by `paint_stack`.
    unsafe {
        while (p as u32) < top && p.read_volatile() == PAINT {
            p = p.add(1);
        }
    }
    top.saturating_sub(p as u32)
}

fn measure<F: Frame>(name: &str, fb: &mut F, draw: impl FnOnce(&mut F) -> bool) {
    Frame::clear(fb);
    paint_stack();
    let top = cortex_m::register::msp::read();
    let ok = draw(black_box(fb));
    let stack = stack_used(top);
    hprintln!(
        "{} ok={} stack={} fnv={:08x} lit={}",
        name,
        ok,
        stack,
        fb.fnv(),
        fb.lit()
    );
}

type Series = StaticDataSeries<Point2D, 256>;

/// Builds the data and the chart and draws it: what an application does for
/// one frame. Kept out of line so that its stack is measured on its own.
#[cfg(not(feature = "paths"))]
#[inline(never)]
fn draw_line(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for i in 0..32u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        let _ = data.push(Point2D::new(x, y));
    }
    match LineChart::builder().line_color(BinaryColor::On).build() {
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

#[cfg(not(feature = "paths"))]
#[inline(never)]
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
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

#[cfg(not(feature = "paths"))]
#[inline(never)]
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
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

#[entry]
fn main() -> ! {
    static mut FB: FrameBuffer = FrameBuffer {
        bits: [0; W * H / 8],
    };
    // `#[entry]` turns the `static mut` into a `&'static mut` owned by `main`.
    let fb: &mut FrameBuffer = FB;
    let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));

    hprintln!(
        "embedded-charts stack usage on QEMU mps2-an505, {}x{} 1bpp",
        W,
        H
    );
    hprintln!(
        "sizes series256={} line={} bar={} pie={}",
        core::mem::size_of::<StaticDataSeries<Point2D, 256>>(),
        core::mem::size_of::<LineChart<BinaryColor>>(),
        core::mem::size_of::<BarChart<BinaryColor>>(),
        core::mem::size_of::<PieChart<BinaryColor>>(),
    );

    // The base scenarios run in the build without the `paths` feature
    // only: `anti-aliasing` adds fields and branches to the line and pie
    // charts, which changes their stack.
    #[cfg(not(feature = "paths"))]
    {
        measure("line32", fb, |fb| draw_line(fb, viewport));
        measure("bar6", fb, |fb| draw_bars(fb, viewport));
        measure("pie5", fb, |fb| draw_pie(fb, viewport));
    }
    #[cfg(feature = "paths")]
    paths::run(fb, viewport);

    hprintln!("DONE");
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        cortex_m::asm::nop();
    }
}
