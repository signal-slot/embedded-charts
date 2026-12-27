//! The two devices of QEMU's riscv32 `virt` machine that the image uses. The
//! addresses are those of `virt_memmap` in QEMU's `hw/riscv/virt.c` (8.2.2) and
//! of the machine's device tree (`-machine virt,dumpdtb=<file>`).

use core::fmt;
use core::ptr::{read_volatile, write_volatile};
use no_std_run::Sink;

/// 16550 UART (`serial@10000000`, "ns16550a"): byte registers.
const UART: usize = 0x1000_0000;
/// Transmit holding register.
const THR: *mut u8 = UART as *mut u8;
/// Line status register.
const LSR: *const u8 = (UART + 5) as *const u8;
/// LSR: the transmit holding register is empty.
const LSR_THRE: u8 = 1 << 5;
/// LSR: everything has been sent.
const LSR_TEMT: u8 = 1 << 6;

/// Test device (`test@100000`, "sifive,test0"): a write ends QEMU.
pub const TEST_DEVICE: u32 = 0x0010_0000;
/// QEMU exits with status 0.
const FINISHER_PASS: u32 = 0x5555;
/// QEMU exits with the status in the upper 16 bits.
const FINISHER_FAIL: u32 = 0x3333;

/// What to write to the test device so that QEMU exits with `status`.
pub const fn fail_value(status: u16) -> u32 {
    (status as u32) << 16 | FINISHER_FAIL
}

/// The UART. QEMU's needs no set-up.
pub struct Uart;

fn wait_for(lsr_bit: u8) {
    // SAFETY: LSR is a readable register of the virt machine.
    while unsafe { read_volatile(LSR) } & lsr_bit == 0 {}
}

impl Sink for Uart {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            wait_for(LSR_THRE);
            // SAFETY: THR is a writable register of the virt machine.
            unsafe { write_volatile(THR, b) };
        }
    }
}

impl fmt::Write for Uart {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.write(s.as_bytes());
        Ok(())
    }
}

fn exit(value: u32) -> ! {
    wait_for(LSR_TEMT);
    // SAFETY: the test device's only register.
    unsafe { write_volatile(TEST_DEVICE as *mut u32, value) };
    // QEMU stops a moment later. If it does not, check.sh's timeout ends it.
    loop {
        core::hint::spin_loop();
    }
}

/// Ends QEMU with status 0.
pub fn exit_pass() -> ! {
    exit(FINISHER_PASS)
}

/// Ends QEMU with `status`.
pub fn exit_fail(status: u16) -> ! {
    exit(fail_value(status))
}

/// `mcause`, `mepc` and `mtval`.
pub fn trap_registers() -> (usize, usize, usize) {
    let (cause, pc, value);
    // SAFETY: only reads machine-mode registers, and the image runs in M mode.
    unsafe {
        core::arch::asm!(
            "csrr {}, mcause",
            "csrr {}, mepc",
            "csrr {}, mtval",
            out(reg) cause,
            out(reg) pc,
            out(reg) value,
            options(nomem, nostack)
        );
    }
    (cause, pc, value)
}
