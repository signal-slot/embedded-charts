//! Runs the FRDM-MCXA153 profile's commands on QEMU's microbit machine (a
//! Cortex-M0 model, thumbv6m-none-eabi) and prints the lines through
//! semihosting, so `check.sh` can compare them with the host reference built
//! from the same commit and maths backend.
//!
//! The commands are the lines of commands.txt, which check.sh reads too; the
//! target is chart-bench's 128x64 [`FrameBuffer`] and the probe is
//! [`NoProbe`], so `cycles=- us=- stack=-` as on the host. After the last
//! command a `SIZE` line gives flash, static RAM and the deepest stack.
//!
//! A panic or a fault prints a line on stderr and ends QEMU with exit code 1.
//! After a stack overflow there is no stack left for the fault handler: the
//! processor locks up and QEMU aborts.
#![no_std]
#![no_main]

use chart_bench::{run_command, write_banner, write_dec, FrameBuffer, NoProbe, Sink, FRDM_MCXA153};
use core::ptr::addr_of;
use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{debug, heprintln, hio};

const COMMANDS: &str = include_str!("../commands.txt");

/// Semihosting stdout.
struct Out(hio::HostStream);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        if self.0.write_all(bytes).is_err() {
            fail();
        }
    }
}

/// Ends QEMU with exit code 1.
fn fail() -> ! {
    loop {
        debug::exit(debug::EXIT_FAILURE);
    }
}

#[entry]
fn main() -> ! {
    static mut FB: FrameBuffer = FrameBuffer::new();

    paint_stack();
    let Ok(stdout) = hio::hstdout() else { fail() };
    let mut out = Out(stdout);
    write_banner(FRDM_MCXA153.board, &mut out);
    for cmd in COMMANDS.lines() {
        out.write(b"CMD ");
        out.write(cmd.as_bytes());
        out.write(b"\n");
        run_command(cmd.as_bytes(), &FRDM_MCXA153, FB, &mut NoProbe, &mut out);
        inject();
    }
    write_size(&mut out);
    loop {
        debug::exit(debug::EXIT_SUCCESS);
    }
}

// From memory.x and cortex-m-rt's link.x; only the addresses mean something.
extern "C" {
    static _stack_end: u32;
    static _stack_start: u32;
    static __sdata: u32;
    static __edata: u32;
    static __sidata: u32;
    static __euninit: u32;
}

const PAINT: u32 = 0xC5C5_C5C5;

/// Fills the unused stack with [`PAINT`].
#[inline(never)]
fn paint_stack() {
    // Kept clear of this function's own frame.
    let end = cortex_m::register::msp::read() - 64;
    let mut p = addr_of!(_stack_end).cast_mut();
    while (p as u32) < end {
        // SAFETY: aligned RAM of the STACK region (memory.x) below the stack
        // pointer, which nothing uses; no interrupt is enabled.
        unsafe {
            p.write_volatile(PAINT);
            p = p.add(1);
        }
    }
}

/// Bytes between the deepest stack word written since [`paint_stack`] and the
/// top of the stack.
fn stack_used() -> u32 {
    let top = addr_of!(_stack_start);
    let mut p = addr_of!(_stack_end);
    // SAFETY: aligned reads inside the STACK region (memory.x).
    while p < top && unsafe { p.read_volatile() } == PAINT {
        p = p.wrapping_add(1);
    }
    top as u32 - p as u32
}

/// `SIZE flash=<bytes> static=<bytes> stack=<bytes> stack_free=<bytes>`
fn write_size(out: &mut Out) {
    let used = stack_used();
    let data = addr_of!(__edata) as u32 - addr_of!(__sdata) as u32;
    let fields: [(&[u8], u32); 4] = [
        // Flash starts at 0 and ends with the initial values of .data.
        (b"SIZE flash=", addr_of!(__sidata) as u32 + data),
        (
            b" static=",
            addr_of!(__euninit) as u32 - addr_of!(__sdata) as u32,
        ),
        (b" stack=", used),
        (
            b" stack_free=",
            addr_of!(_stack_start) as u32 - addr_of!(_stack_end) as u32 - used,
        ),
    ];
    for (name, value) in fields {
        out.write(name);
        write_dec(out, u64::from(value));
    }
    out.write(b"\n");
}

/// The fault `check.sh --self-test` asks for; nothing in a normal build.
fn inject() {
    #[cfg(feature = "inject-panic")]
    if core::hint::black_box(true) {
        panic!("injected");
    }
    #[cfg(feature = "inject-fault")]
    // An unaligned load: legal on the Cortex-M3 of mps2-an385, a HardFault on
    // a Cortex-M0. In assembly, because the compiler would split it.
    // SAFETY: reads four bytes of RAM, or faults, which is the purpose.
    unsafe {
        core::arch::asm!(
            "ldr {0}, [{0}]",
            inout(reg) addr_of!(_stack_end) as u32 + 1 => _,
            options(readonly, nostack)
        );
    }
    #[cfg(feature = "inject-overflow")]
    core::hint::black_box(overflow(core::hint::black_box(1_000_000)));
    #[cfg(feature = "inject-hang")]
    while core::hint::black_box(true) {}
}

#[cfg(feature = "inject-overflow")]
#[inline(never)]
fn overflow(depth: u32) -> u32 {
    let frame = core::hint::black_box([depth; 16]);
    if depth == 0 {
        return frame[0];
    }
    overflow(depth - 1).wrapping_add(frame[1])
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    heprintln!("PANIC {}", info);
    fail()
}

#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    heprintln!("HARDFAULT pc={:#010x} lr={:#010x}", frame.pc(), frame.lr());
    fail()
}

#[exception]
unsafe fn DefaultHandler(irqn: i16) {
    heprintln!("EXCEPTION {}", irqn);
    fail()
}
