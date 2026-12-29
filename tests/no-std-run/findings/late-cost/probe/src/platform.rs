//! Output, entry point, exit and panic handler of the host and of QEMU's
//! mps2-an385 (semihosting). Included by both programs, which define `run`.

pub use imp::Console;

#[cfg(not(target_os = "none"))]
mod imp {
    /// Standard output.
    pub struct Console;

    impl Console {
        pub fn new() -> Self {
            Self
        }
    }

    impl core::fmt::Write for Console {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            print!("{s}");
            Ok(())
        }
    }
}

#[cfg(target_os = "none")]
mod imp {
    use cortex_m_semihosting::{debug, hio};

    pub struct Console(hio::HostStream);

    impl Console {
        pub fn new() -> Self {
            match hio::hstdout() {
                Ok(stream) => Self(stream),
                Err(()) => exit(debug::EXIT_FAILURE),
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

    pub fn exit(status: debug::ExitStatus) -> ! {
        debug::exit(status);
        loop {
            core::hint::spin_loop();
        }
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        crate::run();
        exit(debug::EXIT_SUCCESS)
    }

    /// Without this a fault would loop until the timeout.
    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        exit(debug::EXIT_FAILURE)
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        use core::fmt::Write;

        let _ = writeln!(Console::new(), "\nPANIC {info}");
        exit(debug::EXIT_FAILURE)
    }
}
