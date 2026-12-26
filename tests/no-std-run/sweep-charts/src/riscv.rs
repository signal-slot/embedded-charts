//! QEMU riscv32 `virt`, started with `-bios none`: UART and test device.

use core::{fmt, ptr::write_volatile};

/// Transmit register of the 16550 UART. QEMU's takes every byte at once.
const UART: *mut u8 = 0x1000_0000 as *mut u8;
/// The test device: a write ends QEMU.
const TEST: *mut u32 = 0x0010_0000 as *mut u32;

/// The UART.
pub struct Out;

impl Out {
    pub fn new() -> Self {
        Self
    }
}

impl fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for &b in s.as_bytes() {
            // SAFETY: a writable register of the virt machine.
            unsafe { write_volatile(UART, b) };
        }
        Ok(())
    }
}

/// Ends QEMU, with exit status 0 or 1.
pub fn exit(ok: bool) -> ! {
    // SAFETY: the test device's only register.
    unsafe { write_volatile(TEST, if ok { 0x5555 } else { 0x1_3333 }) };
    loop {
        core::hint::spin_loop();
    }
}

#[riscv_rt::entry]
fn main() -> ! {
    crate::sweep()
}

/// riscv-rt calls this for every exception; its own default loops for ever.
#[no_mangle]
extern "C" fn ExceptionHandler(_: &riscv_rt::TrapFrame) -> ! {
    let (cause, pc): (usize, usize);
    // SAFETY: only reads machine-mode registers, and the image runs in M mode.
    unsafe {
        core::arch::asm!("csrr {}, mcause", "csrr {}, mepc", out(reg) cause, out(reg) pc);
    }
    panic!("trap mcause={cause:#x} mepc={pc:#x}")
}
