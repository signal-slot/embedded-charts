//! Runs all cases: a host program, and an image for QEMU mps2-an385.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image {
    use core::fmt::{self, Write};

    use cortex_m_semihosting::{debug, hio};

    struct Out;

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let mut out = hio::hstdout().map_err(|_| fmt::Error)?;
            out.write_all(s.as_bytes()).map_err(|_| fmt::Error)
        }
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        exit(scatter_collision::report(&mut Out).is_ok())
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
    fn panic(info: &core::panic::PanicInfo) -> ! {
        // A failure to print still ends with a failed exit.
        let _ = writeln!(Out, "{info}");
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
    let written = scatter_collision::report(&mut text);
    print!("{text}");
    if written.is_err() {
        std::process::exit(1);
    }
}
