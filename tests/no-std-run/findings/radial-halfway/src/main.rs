//! Prints the report: a host program, and an image for QEMU mps2-an385.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image {
    use core::fmt::{self, Write};

    use cortex_m_semihosting::{debug, hio};

    struct Out(hio::HostStream);

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            self.0.write_all(s.as_bytes()).map_err(|_| fmt::Error)
        }
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let ran =
            hio::hstdout().is_ok_and(|stream| radial_halfway::report(&mut Out(stream)).is_ok());
        exit(ran)
    }

    fn exit(success: bool) -> ! {
        debug::exit(if success {
            debug::EXIT_SUCCESS
        } else {
            debug::EXIT_FAILURE
        });
        loop {
            cortex_m::asm::nop();
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        exit(false)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        exit(false)
    }
}

#[cfg(not(target_os = "none"))]
fn main() {
    let mut text = String::new();
    let ran = radial_halfway::report(&mut text);
    print!("{text}");
    if ran.is_err() {
        std::process::exit(1);
    }
}
