//! Runs every scenario of `no-std-run` on QEMU's riscv32 `virt` machine and
//! prints the lines on its UART. See README.md; `check.sh` compares them with
//! the host program's.
//!
//! QEMU's exit status: 0 after a complete run, [`EXIT_PANIC`], [`EXIT_TRAP`] or
//! [`EXIT_BOOT_TRAP`] (README.md lists them too).
#![no_std]
#![no_main]

#[cfg(feature = "fault")]
mod fault;
mod virt;

use core::fmt::Write;
use core::panic::PanicInfo;
use no_std_run::FrameBuffer;
use virt::Uart;

const EXIT_PANIC: u16 = 3;
const EXIT_TRAP: u16 = 4;
/// A trap before riscv-rt installed its trap handler.
const EXIT_BOOT_TRAP: u16 = 5;

#[riscv_rt::entry]
fn main() -> ! {
    let mut fb = FrameBuffer::new();
    #[cfg(not(feature = "fault"))]
    no_std_run::run_all(&mut fb, &mut Uart);
    #[cfg(feature = "fault")]
    fault::run(&mut fb, &mut Uart);
    virt::exit_pass()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    // Starts with a newline: the output may have stopped inside a line.
    let _ = write!(Uart, "\nPANIC {info}\n");
    virt::exit_fail(EXIT_PANIC)
}

/// riscv-rt calls this for every exception without a handler of its own; the
/// default is a silent endless loop.
#[no_mangle]
extern "C" fn ExceptionHandler(_frame: &riscv_rt::TrapFrame) -> ! {
    trap()
}

/// The same for interrupts. None is enabled, so none is expected.
#[no_mangle]
extern "C" fn DefaultHandler() -> ! {
    trap()
}

fn trap() -> ! {
    let (cause, pc, value) = virt::trap_registers();
    let _ = write!(
        Uart,
        "\nPANIC trap mcause={cause:#x} mepc={pc:#x} mtval={value:#x}\n"
    );
    virt::exit_fail(EXIT_TRAP)
}

// Until riscv-rt has set up the stack and the trap handler, a trap comes here
// (default: a silent endless loop). There may be no stack, so only stop QEMU.
core::arch::global_asm!(
    ".section .trap.pre_init, \"ax\"",
    ".global _pre_init_trap",
    ".balign 4",
    "_pre_init_trap:",
    "li t0, {address}",
    "li t1, {value}",
    "sw t1, 0(t0)",
    "1: j 1b",
    address = const virt::TEST_DEVICE,
    value = const virt::fail_value(EXIT_BOOT_TRAP),
);
