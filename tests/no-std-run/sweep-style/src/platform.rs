//! Output, entry point, exit and panic handler of each platform.

pub use imp::Console;

#[cfg(not(target_os = "none"))]
mod imp {
    use std::io::Write;

    /// Standard output.
    pub struct Console;

    impl Console {
        pub fn new() -> Self {
            Self
        }
    }

    impl core::fmt::Write for Console {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let mut out = std::io::stdout().lock();
            // Flushed at once, so that a panic shows where it happened.
            out.write_all(s.as_bytes())
                .and_then(|()| out.flush())
                .map_err(|_| core::fmt::Error)
        }
    }
}

/// QEMU mps2-an385: semihosting.
#[cfg(all(target_os = "none", target_arch = "arm"))]
mod imp {
    use cortex_m_semihosting::{debug, hio};

    pub struct Console(hio::HostStream);

    impl Console {
        pub fn new() -> Self {
            match hio::hstdout() {
                Ok(stream) => Self(stream),
                Err(()) => exit(false),
            }
        }
    }

    impl core::fmt::Write for Console {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            self.0
                .write_all(s.as_bytes())
                .map_err(|()| core::fmt::Error)
        }
    }

    pub fn exit(success: bool) -> ! {
        debug::exit(if success {
            debug::EXIT_SUCCESS
        } else {
            debug::EXIT_FAILURE
        });
        loop {
            core::hint::spin_loop();
        }
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        crate::run();
        exit(true)
    }

    /// Without this a fault would loop until the timeout.
    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        exit(false)
    }
}

/// QEMU riscv32 virt: 16550 UART and the SiFive test device.
#[cfg(all(target_os = "none", target_arch = "riscv32"))]
mod imp {
    const UART: *mut u8 = 0x1000_0000 as *mut u8;
    const TEST_DEVICE: *mut u32 = 0x0010_0000 as *mut u32;

    pub struct Console;

    impl Console {
        pub fn new() -> Self {
            Self
        }
    }

    impl core::fmt::Write for Console {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            for byte in s.bytes() {
                // SAFETY: the 16550 registers of QEMU's virt machine. Bit 5 of
                // the line status (offset 5) means the transmitter is empty.
                unsafe {
                    while UART.add(5).read_volatile() & 0x20 == 0 {}
                    UART.write_volatile(byte);
                }
            }
            Ok(())
        }
    }

    pub fn exit(success: bool) -> ! {
        let code = if success { 0x5555 } else { (1 << 16) | 0x3333 };
        // SAFETY: the test device of QEMU's virt machine; this ends QEMU.
        unsafe { TEST_DEVICE.write_volatile(code) };
        loop {
            core::hint::spin_loop();
        }
    }

    #[riscv_rt::entry]
    fn main() -> ! {
        crate::run();
        exit(true)
    }

    /// Without this a fault would loop until the timeout.
    #[export_name = "ExceptionHandler"]
    fn exception(_: &riscv_rt::TrapFrame) -> ! {
        exit(false)
    }
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    use core::fmt::Write;

    let _ = writeln!(Console::new(), "\nPANIC {info}");
    imp::exit(false)
}
