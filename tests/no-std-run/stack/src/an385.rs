//! QEMU mps2-an385: a Cortex-M3 that runs thumbv6m (Cortex-M0) code. Output and
//! end of the run go through semihosting.

use core::ffi::c_void;
use core::fmt::Write;
use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hio};

core::arch::global_asm!(
    ".syntax unified",
    // u32 stack_peak(void (*f)(void *), void *arg, u32 bytes)
    // r4 = stack pointer at the call, r5 = bottom, r6 = pattern: f preserves them.
    ".section .text.stack_peak, \"ax\", %progbits",
    ".global stack_peak",
    ".type stack_peak, %function",
    ".thumb_func",
    ".balign 4",
    "stack_peak:",
    "push {{r3-r7, lr}}",
    "mov r4, sp",
    "subs r5, r4, r2",
    "ldr r6, =0xA5C35A3C",
    "mov r3, r5",
    "1: str r6, [r3]",
    "adds r3, #4",
    "cmp r3, r4",
    "blo 1b",
    "mov r3, r0",
    "mov r0, r1",
    "blx r3",
    "2: ldr r0, [r5]",
    "cmp r0, r6",
    "bne 3f",
    "adds r5, #4",
    "cmp r5, r4",
    "blo 2b",
    "3: subs r0, r4, r5",
    "pop {{r3-r7, pc}}",
    ".pool",
    ".size stack_peak, . - stack_peak",
    // void write_below(u32 bytes): writes one word that far below the caller's
    // stack pointer.
    ".section .text.write_below, \"ax\", %progbits",
    ".global write_below",
    ".type write_below, %function",
    ".thumb_func",
    ".balign 4",
    "write_below:",
    "mov r1, sp",
    "subs r1, r1, r0",
    "str r0, [r1]",
    "bx lr",
    ".size write_below, . - write_below",
);

extern "C" {
    pub fn stack_peak(f: unsafe extern "C" fn(*mut c_void), arg: *mut c_void, bytes: u32) -> u32;
    pub fn write_below(bytes: *mut c_void);
}

fn exit(status: debug::ExitStatus) -> ! {
    debug::exit(status);
    loop {
        cortex_m::asm::nop();
    }
}

fn stdout() -> hio::HostStream {
    match hio::hstdout() {
        Ok(stream) => stream,
        Err(()) => exit(debug::EXIT_FAILURE),
    }
}

#[entry]
fn main() -> ! {
    crate::target_main(&mut stdout());
    exit(debug::EXIT_SUCCESS)
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // The newline ends a line that the panic may have cut off.
    let _ = write!(stdout(), "\nPANIC {info}\n");
    exit(debug::EXIT_FAILURE)
}

#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    let _ = write!(stdout(), "\nPANIC HardFault pc={:#x}\n", frame.pc());
    exit(debug::EXIT_FAILURE)
}
