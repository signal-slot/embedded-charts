//! The emulated image: semihosting output, stack painting and, for
//! `check.sh --self-test` only, the faults that the check must notice.

use core::{fmt::Write, mem::MaybeUninit, ptr::addr_of_mut};

use cortex_m::register::msp;
use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hio};
use soak::{Line, Probe, Storage, CHECK_EVERY};

const PAINT: u32 = 0xA5A5_A5A5;

/// Set at build time by the self-test: checksum, missing, panic, hang or
/// stack. Unset (or empty) in a normal build.
const FAULT: Option<&str> = option_env!("SOAK_FAULT");
/// The step at which an injected fault starts: inside the third interval.
const FAULT_STEP: u32 = 2 * CHECK_EVERY + CHECK_EVERY / 2;

extern "C" {
    static mut __sheap: u32;
}

/// Fill the free stack below this function with [`PAINT`].
#[inline(never)]
fn paint_stack() {
    let mut p = addr_of_mut!(__sheap);
    // A margin for this function's own frame.
    let end = (msp::read() - 128) as *mut u32;
    while p < end {
        // SAFETY: [__sheap, MSP - 128) is unused stack: there is one stack, no
        // heap, and no interrupt is enabled.
        unsafe {
            p.write_volatile(PAINT);
            p = p.add(1);
        }
    }
}

/// Bytes between `top` and the deepest word written since the painting.
#[inline(never)]
fn stack_used(top: u32) -> u32 {
    let mut p = addr_of_mut!(__sheap);
    // SAFETY: reads of the region that `paint_stack` filled.
    unsafe {
        while (p as u32) < top && p.read_volatile() == PAINT {
            p = p.add(1);
        }
    }
    top - p as u32
}

/// Use at least 128 more bytes of stack per level.
#[inline(never)]
fn recurse(depth: u32) -> u32 {
    let frame = core::hint::black_box([depth; 32]);
    if depth == 0 {
        frame[0]
    } else {
        recurse(depth - 1) + frame[31]
    }
}

struct Image {
    out: hio::HostStream,
    top: u32,
}

impl Probe for Image {
    fn line(&mut self, line: Line, text: core::fmt::Arguments) {
        if FAULT == Some("missing") && line == Line::Check(3) {
            return;
        }
        if writeln!(self.out, "{text}").is_err() {
            debug::exit(debug::EXIT_FAILURE);
        }
        if let Line::Check(n) = line {
            let used = stack_used(self.top);
            let _ = writeln!(self.out, "STACK n={n} used={used}");
        }
    }

    fn sample(&mut self, step: u32, raw: i32) -> i32 {
        if step == FAULT_STEP {
            match FAULT {
                Some("checksum") => return raw ^ 1,
                Some("panic") => panic!("injected by the self-test"),
                Some("hang") => loop {
                    cortex_m::asm::nop();
                },
                Some("stack") => {
                    core::hint::black_box(recurse(100));
                }
                _ => {}
            }
        }
        raw
    }
}

/// The run, in a frame of its own below `image.top`. Inlined into `main`, the
/// locals of `soak::run` would lie above the measured region.
#[inline(never)]
fn measured(storage: &mut Storage, mut image: Image) {
    let free = image.top - addr_of_mut!(__sheap) as u32;
    let _ = writeln!(image.out, "STACK free={free}");
    soak::run(storage, &mut image);
}

#[entry]
fn main() -> ! {
    static mut STORAGE: MaybeUninit<Storage> = MaybeUninit::uninit();
    // Built before the painting, so that the temporary is not measured.
    let storage = STORAGE.write(Storage::new());

    if let Ok(out) = hio::hstdout() {
        paint_stack();
        let top = msp::read();
        measured(storage, Image { out, top });
        debug::exit(debug::EXIT_SUCCESS);
    }
    stop()
}

/// End QEMU with a failure.
fn stop() -> ! {
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::nop();
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    if let Ok(mut out) = hio::hstdout() {
        let _ = writeln!(out, "PANIC {info}");
    }
    stop()
}

#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    if let Ok(mut out) = hio::hstdout() {
        let _ = writeln!(out, "HARDFAULT pc={:#010x}", frame.pc());
    }
    stop()
}
