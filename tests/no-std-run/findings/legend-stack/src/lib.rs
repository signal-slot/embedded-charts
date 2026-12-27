//! What every image shares: the frame buffer and its checksum, the painted
//! stack, and output over semihosting.
//!
//! Each case is an image of its own (`src/bin`), and its code is in that file:
//! how the compiler inlines the builder's methods depends on how often an image
//! calls them.
#![no_std]

use core::{hint::black_box, mem::size_of};
use cortex_m::register::msp;
use cortex_m_rt::{exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hprint, hprintln};
use embedded_charts::legend::{
    Legend, LegendEntry, LegendRenderer, StandardLegend, StandardLegendBuilder,
    StandardLegendRenderer, SymbolStyle,
};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

const W: usize = 128;
const H: usize = 160;

/// The renderer draws labels in black, so the empty frame must not be black.
const EMPTY: Rgb565 = Rgb565::new(12, 24, 12);

/// 128x160 pixels, and the sizes that the legends report.
pub struct Frame {
    pixels: [Rgb565; W * H],
    size: Size,
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if p.x >= 0 && p.y >= 0 && p.x < W as i32 && p.y < H as i32 {
                self.pixels[p.y as usize * W + p.x as usize] = color;
            }
        }
        Ok(())
    }
}

/// The whole frame.
pub fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W as u32, H as u32))
}

/// Draws a `StandardLegend` with the library's renderer.
pub fn draw_standard(legend: &StandardLegend<Rgb565>, frame: &mut Frame) -> bool {
    StandardLegendRenderer::new()
        .render(legend, viewport(), frame)
        .is_ok()
}

/// Draws the entries of a `CompactLegend` or `CustomLegend`, for which the
/// library has no renderer: its symbol and its label, 14 pixels apart. The
/// legend's own size goes into the checksum.
pub fn draw_entries<L: Legend<Rgb565>>(legend: &L, frame: &mut Frame) -> bool {
    frame.size = legend.calculate_size();
    let mut ok = true;
    let mut corner = Point::new(2, 2);
    for entry in legend.entries() {
        let symbol = Rectangle::new(corner, Size::new(20, 12));
        ok &= entry
            .render_symbol(symbol, &SymbolStyle::default(), frame)
            .is_ok();
        let style = MonoTextStyle::new(&FONT_6X10, Rgb565::BLACK);
        ok &= Text::with_baseline(
            entry.label(),
            corner + Point::new(25, 0),
            style,
            Baseline::Top,
        )
        .draw(frame)
        .is_ok();
        corner.y += 14;
    }
    ok
}

static mut FRAME: Frame = Frame {
    pixels: [EMPTY; W * H],
    size: Size::zero(),
};

const PAINT: u32 = 0xC5C5_C5C5;
/// Bytes painted and scanned. A case that needs all of them is reported as
/// `stack=overflow`.
const PAINTED: u32 = 64 * 1024;
/// Bytes next to the stack pointer that are not painted, because `paint` itself
/// uses them. A smaller peak reads as this many bytes.
const GAP: u32 = 64;

#[inline(never)]
fn paint(top: u32) {
    let mut p = (top - PAINTED) as *mut u32;
    while (p as u32) < top - GAP {
        // SAFETY: aligned RAM below this function's frame, far above the static
        // data (the RAM has at least 2 MiB); no interrupt is enabled.
        unsafe {
            p.write_volatile(PAINT);
            p = p.add(1);
        }
    }
}

#[inline(never)]
fn used(top: u32) -> u32 {
    let mut p = (top - PAINTED) as *const u32;
    // SAFETY: as in `paint`.
    while (p as u32) < top - GAP && unsafe { p.read_volatile() } == PAINT {
        p = p.wrapping_add(1);
    }
    top - p as u32
}

/// Runs `prepare`, measures the stack below this function that `case` uses,
/// runs `finish` and prints
/// `<name> <ok|error> stack=<bytes> fnv=<hex> lit=<pixels> builder=<bytes> legend=<bytes>`.
/// Ends the emulator.
#[inline(never)]
pub fn run(
    name: &str,
    prepare: fn(),
    case: fn(&mut Frame) -> bool,
    finish: fn(&mut Frame) -> bool,
) -> ! {
    let frame = &raw mut FRAME;
    // SAFETY: called once, by the entry point; the only reference to FRAME.
    let frame = unsafe { &mut *frame };
    black_box(prepare)();
    let case = black_box(case);
    let top = msp::read();
    paint(top);
    let mut ok = case(frame);
    let stack = used(top);
    ok &= black_box(finish)(frame);

    let mut fnv = 0x811C_9DC5_u32;
    let mut add = |value: u32| {
        for byte in value.to_le_bytes() {
            fnv = (fnv ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    };
    let mut lit = 0;
    for pixel in &frame.pixels {
        add(u32::from(pixel.into_storage()));
        lit += u32::from(*pixel != EMPTY);
    }
    add(frame.size.width);
    add(frame.size.height);

    hprint!("{} {} ", name, if ok { "ok" } else { "error" });
    if stack >= PAINTED {
        hprint!("stack=overflow");
    } else {
        hprint!("stack={}", stack);
    }
    hprintln!(
        " fnv={:08x} lit={} builder={} legend={}",
        fnv,
        lit,
        size_of::<StandardLegendBuilder<Rgb565>>(),
        size_of::<StandardLegend<Rgb565>>()
    );
    loop {
        debug::exit(debug::EXIT_SUCCESS);
    }
}

/// The entry point of an image: `image!(name, case)`, or with code that runs
/// before and after the measurement `image!(name, prepare, case, finish)`.
#[macro_export]
macro_rules! image {
    ($name:literal, $case:expr) => {
        $crate::image!($name, || {}, $case, |_| true);
    };
    ($name:literal, $prepare:expr, $case:expr, $finish:expr) => {
        #[cortex_m_rt::entry]
        fn main() -> ! {
            $crate::run($name, $prepare, $case, $finish)
        }
    };
}

fn stop() -> ! {
    loop {
        debug::exit(debug::EXIT_FAILURE);
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    hprintln!("PANIC {}", info);
    stop()
}

#[exception]
unsafe fn HardFault(_: &ExceptionFrame) -> ! {
    hprintln!("HARDFAULT");
    stop()
}
