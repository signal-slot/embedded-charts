//! Start-up, output and exit for the two emulated machine families.

use core::fmt;

/// Writes to the emulator's console.
pub struct Out;

/// Writes one line to the console.
macro_rules! line {
    ($($arg:tt)*) => {{
        use core::fmt::Write as _;
        let _ = writeln!($crate::rt::Out, $($arg)*);
    }};
}

#[cfg(target_arch = "arm")]
mod arch {
    use cortex_m_semihosting::{debug, hio};

    pub fn write(s: &str) {
        if let Ok(mut out) = hio::hstdout() {
            let _ = out.write_all(s.as_bytes());
        }
    }

    pub fn exit(ok: bool) -> ! {
        debug::exit(if ok {
            debug::EXIT_SUCCESS
        } else {
            debug::EXIT_FAILURE
        });
        loop {
            core::hint::spin_loop();
        }
    }

    #[cortex_m_rt::entry]
    fn entry() -> ! {
        crate::run();
        exit(true)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(frame: &cortex_m_rt::ExceptionFrame) -> ! {
        line!("PANIC: HardFault at pc={:#010x}", frame.pc());
        exit(false)
    }
}

#[cfg(target_arch = "riscv32")]
mod arch {
    /// Transmit register of the virt machine's NS16550 UART.
    const UART: *mut u8 = 0x1000_0000 as *mut u8;
    /// The virt machine's test device: a write ends the emulator.
    const FINISHER: *mut u32 = 0x0010_0000 as *mut u32;

    pub fn write(s: &str) {
        for b in s.bytes() {
            // SAFETY: a device register of the virt machine; QEMU's UART takes
            // a byte at any time.
            unsafe { UART.write_volatile(b) };
        }
    }

    pub fn exit(ok: bool) -> ! {
        let value = if ok { 0x5555 } else { 0x0001_3333 };
        // SAFETY: the test device of the virt machine.
        unsafe { FINISHER.write_volatile(value) };
        loop {
            core::hint::spin_loop();
        }
    }

    // Set the global pointer, the stack and the trap vector, clear .bss.
    core::arch::global_asm!(
        ".section .text.start, \"ax\"",
        ".global _start",
        "_start:",
        ".option push",
        ".option norelax",
        "la gp, __global_pointer$",
        ".option pop",
        "la sp, __stack_top",
        "la t0, trap_entry",
        "csrw mtvec, t0",
        "la t0, __bss_start",
        "la t1, __bss_end",
        "1: bgeu t0, t1, 2f",
        "sw zero, 0(t0)",
        "addi t0, t0, 4",
        "j 1b",
        "2: call rust_start",
        ".balign 4",
        "trap_entry:",
        "la sp, __stack_top",
        "call rust_trap",
    );

    #[no_mangle]
    extern "C" fn rust_start() -> ! {
        crate::run();
        exit(true)
    }

    #[no_mangle]
    extern "C" fn rust_trap() -> ! {
        let (cause, pc): (u32, u32);
        // SAFETY: reads two machine-mode registers.
        unsafe {
            core::arch::asm!("csrr {0}, mcause", "csrr {1}, mepc", out(reg) cause, out(reg) pc)
        };
        line!("PANIC: trap mcause={cause} mepc={pc:#010x}");
        exit(false)
    }
}

impl fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        arch::write(s);
        Ok(())
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    line!("PANIC: {info}");
    arch::exit(false)
}
