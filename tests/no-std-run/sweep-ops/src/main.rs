//! Runs the sweep and prints its lines: on stdout of the host, through
//! semihosting on QEMU's mps2-an385, or on the UART of QEMU's riscv32 virt
//! machine. `check.sh` compares the lines. See README.md.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg(not(target_os = "none"))]
fn main() {
    use std::io::Write;

    struct Stdout(std::io::StdoutLock<'static>);
    impl core::fmt::Write for Stdout {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            self.0.write_all(s.as_bytes()).map_err(|_| core::fmt::Error)
        }
    }
    impl sweep_ops::Console for Stdout {
        fn flush(&mut self) -> core::fmt::Result {
            self.0.flush().map_err(|_| core::fmt::Error)
        }
    }
    sweep_ops::run(&mut Stdout(std::io::stdout().lock())).expect("write to stdout");
}

/// QEMU mps2-an385: semihosting.
#[cfg(all(target_os = "none", target_arch = "arm"))]
mod machine {
    use cortex_m_semihosting::{debug, hio};

    pub struct Console(hio::HostStream);

    impl Console {
        pub fn new() -> Self {
            match hio::hstdout() {
                Ok(stream) => Self(stream),
                Err(()) => exit(false),
            }
        }

        pub fn write(&mut self, bytes: &[u8]) {
            if self.0.write_all(bytes).is_err() {
                exit(false);
            }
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
        super::image()
    }

    /// Without this a fault would loop until the time limit.
    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        exit(false)
    }
}

/// QEMU riscv32 virt: 16550 UART and the SiFive test device.
#[cfg(all(target_os = "none", target_arch = "riscv32"))]
mod machine {
    const UART: *mut u8 = 0x1000_0000 as *mut u8;
    const TEST_DEVICE: *mut u32 = 0x0010_0000 as *mut u32;

    pub struct Console;

    impl Console {
        pub fn new() -> Self {
            Self
        }

        pub fn write(&mut self, bytes: &[u8]) {
            for &byte in bytes {
                // SAFETY: the UART registers of QEMU's virt machine. Bit 5 of
                // the line status (offset 5) means that a byte can be sent.
                unsafe {
                    while UART.add(5).read_volatile() & 0x20 == 0 {}
                    UART.write_volatile(byte);
                }
            }
        }
    }

    pub fn exit(success: bool) -> ! {
        // 0x3333 ends QEMU with the status in the upper half.
        let code = if success { 0x5555 } else { (1 << 16) | 0x3333 };
        // SAFETY: the test device of QEMU's virt machine.
        unsafe { TEST_DEVICE.write_volatile(code) };
        loop {
            core::hint::spin_loop();
        }
    }

    #[riscv_rt::entry]
    fn main() -> ! {
        super::image()
    }

    /// Without this a trap would loop until the time limit.
    #[export_name = "ExceptionHandler"]
    fn exception(_: &riscv_rt::TrapFrame) -> ! {
        exit(false)
    }
}

/// Collects output, because every semihosting call stops the processor.
#[cfg(target_os = "none")]
struct Buffered {
    console: machine::Console,
    bytes: heapless::Vec<u8, 512>,
}

#[cfg(target_os = "none")]
impl Buffered {
    fn new() -> Self {
        Self {
            console: machine::Console::new(),
            bytes: heapless::Vec::new(),
        }
    }

    fn flush(&mut self) {
        self.console.write(&self.bytes);
        self.bytes.clear();
    }
}

#[cfg(target_os = "none")]
impl core::fmt::Write for Buffered {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for &byte in s.as_bytes() {
            if self.bytes.push(byte).is_err() {
                self.flush();
                let _ = self.bytes.push(byte);
            }
            // By line, so that a panic or a hang shows the last case.
            if byte == b'\n' {
                self.flush();
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "none")]
impl sweep_ops::Console for Buffered {
    fn flush(&mut self) -> core::fmt::Result {
        Buffered::flush(self);
        Ok(())
    }
}

#[cfg(target_os = "none")]
fn image() -> ! {
    let ok = sweep_ops::run(&mut Buffered::new()).is_ok();
    machine::exit(ok)
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    use core::fmt::Write;

    let mut out = Buffered::new();
    let _ = writeln!(out, "\nPANIC {info}");
    machine::exit(false)
}
