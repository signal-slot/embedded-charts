//! QEMU's riscv32 `virt` machine: output on the 16550 UART, end of the run
//! through the test device. Addresses from `hw/riscv/virt.c` (8.2.2), as in
//! `tests/no-std-run/riscv-virt`.

use core::ffi::c_void;
use core::fmt::{self, Write};
use core::ptr::{read_volatile, write_volatile};

core::arch::global_asm!(
    // u32 stack_peak(void (*f)(void *), void *arg, u32 bytes)
    // s0 = stack pointer at the call, s1 = bottom, s2 = pattern: f preserves them.
    ".section .text.stack_peak, \"ax\", @progbits",
    ".global stack_peak",
    ".type stack_peak, @function",
    ".balign 4",
    "stack_peak:",
    "addi sp, sp, -16",
    "sw ra, 12(sp)",
    "sw s0, 8(sp)",
    "sw s1, 4(sp)",
    "sw s2, 0(sp)",
    "mv s0, sp",
    "sub s1, s0, a2",
    "li s2, 0xA5C35A3C",
    "mv t0, s1",
    "1: sw s2, 0(t0)",
    "addi t0, t0, 4",
    "bltu t0, s0, 1b",
    "mv t0, a0",
    "mv a0, a1",
    "jalr t0",
    "2: lw t0, 0(s1)",
    "bne t0, s2, 3f",
    "addi s1, s1, 4",
    "bltu s1, s0, 2b",
    "3: sub a0, s0, s1",
    "lw ra, 12(sp)",
    "lw s0, 8(sp)",
    "lw s1, 4(sp)",
    "lw s2, 0(sp)",
    "addi sp, sp, 16",
    "ret",
    ".size stack_peak, . - stack_peak",
    // void write_below(u32 bytes): writes one word that far below the caller's
    // stack pointer.
    ".section .text.write_below, \"ax\", @progbits",
    ".global write_below",
    ".type write_below, @function",
    ".balign 4",
    "write_below:",
    "sub t0, sp, a0",
    "sw a0, 0(t0)",
    "ret",
    ".size write_below, . - write_below",
);

extern "C" {
    pub fn stack_peak(f: unsafe extern "C" fn(*mut c_void), arg: *mut c_void, bytes: u32) -> u32;
    pub fn write_below(bytes: *mut c_void);
}

const UART: *mut u8 = 0x1000_0000 as *mut u8;
/// Line status register, and its bits "holding register empty" and "all sent".
const LSR: *const u8 = 0x1000_0005 as *const u8;
const THRE: u8 = 1 << 5;
const TEMT: u8 = 1 << 6;
/// A write ends QEMU: 0x5555 with status 0, 0x3333 with the upper 16 bits.
const TEST_DEVICE: u32 = 0x0010_0000;
const PASS: u32 = 0x5555;
const PANICKED: u32 = 3 << 16 | 0x3333;
const TRAPPED: u32 = 4 << 16 | 0x3333;
const TRAPPED_AT_BOOT: u32 = 5 << 16 | 0x3333;

struct Uart;

fn wait_for(bit: u8) {
    // SAFETY: a readable register of the machine.
    while unsafe { read_volatile(LSR) } & bit == 0 {}
}

impl Write for Uart {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for b in s.bytes() {
            wait_for(THRE);
            // SAFETY: a writable register of the machine.
            unsafe { write_volatile(UART, b) };
        }
        Ok(())
    }
}

fn exit(value: u32) -> ! {
    wait_for(TEMT);
    // SAFETY: the test device's only register.
    unsafe { write_volatile(TEST_DEVICE as *mut u32, value) };
    loop {
        core::hint::spin_loop();
    }
}

#[riscv_rt::entry]
fn main() -> ! {
    crate::target_main(&mut Uart);
    exit(PASS)
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // The newline ends a line that the panic may have cut off.
    let _ = write!(Uart, "\nPANIC {info}\n");
    exit(PANICKED)
}

/// Exceptions and interrupts; riscv-rt's defaults loop silently.
#[no_mangle]
extern "C" fn ExceptionHandler(_: &riscv_rt::TrapFrame) -> ! {
    trap()
}

#[no_mangle]
extern "C" fn DefaultHandler() -> ! {
    trap()
}

fn trap() -> ! {
    let (cause, pc): (usize, usize);
    // SAFETY: only reads machine-mode registers, and the image runs in M mode.
    unsafe {
        core::arch::asm!("csrr {}, mcause", "csrr {}, mepc", out(reg) cause, out(reg) pc,
            options(nomem, nostack));
    }
    let _ = write!(Uart, "\nPANIC trap mcause={cause:#x} mepc={pc:#x}\n");
    exit(TRAPPED)
}

// Until riscv-rt has set up the stack and the trap handler, a trap comes here.
core::arch::global_asm!(
    ".section .trap.pre_init, \"ax\"",
    ".global _pre_init_trap",
    ".balign 4",
    "_pre_init_trap:",
    "li t0, {address}",
    "li t1, {value}",
    "sw t1, 0(t0)",
    "1: j 1b",
    address = const TEST_DEVICE,
    value = const TRAPPED_AT_BOOT,
);
