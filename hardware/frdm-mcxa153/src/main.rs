//! Measures embedded-charts on a real Cortex-M33 without an allocator.
//!
//! Each scenario draws one chart into a 128x64 one-bit frame buffer (the size
//! of an SSD1306 panel) and reports, over RTT:
//!
//! - `cycles`: core clock cycles the draw took (SysTick, wraps counted);
//! - `stack`: bytes of stack the draw used (the free stack is painted first
//!   and scanned afterwards);
//! - `fnv`: FNV-1a of the frame buffer, to compare with a host render;
//! - `lit`: pixels set.
//!
//! Flash and static RAM come from the ELF (`cargo size --release`).
#![no_std]
#![no_main]

use core::hint::black_box;
use core::sync::atomic::{AtomicU32, Ordering};
use cortex_m::peripheral::syst::SystClkSource;
use cortex_m_rt::{entry, exception};
use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};
use rtt_target::{rprintln, rtt_init_print};

const W: usize = 128;
const H: usize = 64;
const RELOAD: u32 = 0x00FF_FFFF;
const PAINT: u32 = 0xA5A5_A5A5;

static WRAPS: AtomicU32 = AtomicU32::new(0);

#[exception]
fn SysTick() {
    WRAPS.fetch_add(1, Ordering::Relaxed);
}

#[exception]
unsafe fn HardFault(ef: &cortex_m_rt::ExceptionFrame) -> ! {
    let cfsr = (0xE000_ED28 as *const u32).read_volatile();
    let bfar = (0xE000_ED38 as *const u32).read_volatile();
    rprintln!(
        "HARDFAULT pc={:08x} lr={:08x} cfsr={:08x} bfar={:08x} frame={:08x}",
        ef.pc(),
        ef.lr(),
        cfsr,
        bfar,
        ef as *const _ as u32
    );
    loop {
        cortex_m::asm::nop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    rprintln!("PANIC");
    loop {
        cortex_m::asm::nop();
    }
}

/// One bit per pixel, row-major, as an SSD1306 driver keeps it.
struct FrameBuffer {
    bits: [u8; W * H / 8],
}

impl FrameBuffer {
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

fn now(syst: &cortex_m::peripheral::SYST) -> u64 {
    loop {
        let w0 = WRAPS.load(Ordering::Relaxed);
        let v = cortex_m::peripheral::SYST::get_current();
        let w1 = WRAPS.load(Ordering::Relaxed);
        if w0 == w1 {
            let _ = syst;
            return u64::from(w0) * u64::from(RELOAD + 1) + u64::from(RELOAD - v);
        }
    }
}

fn measure(
    name: &str,
    syst: &cortex_m::peripheral::SYST,
    fb: &mut FrameBuffer,
    draw: impl FnOnce(&mut FrameBuffer) -> bool,
) {
    fb.clear();
    paint_stack();
    let top = cortex_m::register::msp::read();
    let t0 = now(syst);
    let ok = draw(black_box(fb));
    let t1 = now(syst);
    let stack = stack_used(top);
    rprintln!(
        "{} ok={} cycles={} stack={} fnv={:08x} lit={}",
        name,
        ok,
        t1 - t0,
        stack,
        fb.fnv(),
        fb.lit()
    );
}

type Series = StaticDataSeries<Point2D, 256>;

/// Builds the data and the chart and draws it: what an application does for
/// one frame. Kept out of line so that its stack is measured on its own.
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
    rtt_init_print!();
    let mut cp = cortex_m::Peripherals::take().unwrap();
    cp.SYST.set_clock_source(SystClkSource::Core);
    cp.SYST.set_reload(RELOAD);
    cp.SYST.clear_current();
    cp.SYST.enable_interrupt();
    cp.SYST.enable_counter();

    static mut FB: FrameBuffer = FrameBuffer {
        bits: [0; W * H / 8],
    };
    // SAFETY: `main` runs once and is the only user of `FB`.
    let fb = unsafe { &mut *core::ptr::addr_of_mut!(FB) };
    let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));

    rprintln!("embedded-charts on FRDM-MCXA153, {}x{} 1bpp", W, H);
    rprintln!(
        "sizes series256={} line={} bar={} pie={} msp={:08x}",
        core::mem::size_of::<StaticDataSeries<Point2D, 256>>(),
        core::mem::size_of::<LineChart<BinaryColor>>(),
        core::mem::size_of::<BarChart<BinaryColor>>(),
        core::mem::size_of::<PieChart<BinaryColor>>(),
        cortex_m::register::msp::read()
    );

    measure("line32", &cp.SYST, fb, |fb| draw_line(fb, viewport));
    measure("bar6", &cp.SYST, fb, |fb| draw_bars(fb, viewport));
    measure("pie5", &cp.SYST, fb, |fb| draw_pie(fb, viewport));

    rprintln!("DONE");
    loop {
        cortex_m::asm::wfi();
    }
}
