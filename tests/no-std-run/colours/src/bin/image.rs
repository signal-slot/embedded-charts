//! The emulator image: prints the same lines through semihosting. On a host
//! target it is an empty program, so that `cargo clippy --all-targets` works.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg(not(target_os = "none"))]
fn main() {}

#[cfg(target_os = "none")]
mod image {
    use cortex_m_rt::entry;
    use cortex_m_semihosting::{debug, hio};
    use no_std_run_colours::{run, Fault};

    const FAULT: Fault = if cfg!(feature = "inject-change") {
        Fault::Change
    } else if cfg!(feature = "inject-missing") {
        Fault::Missing
    } else if cfg!(feature = "inject-panic") {
        Fault::Panic
    } else if cfg!(feature = "inject-hang") {
        Fault::Hang
    } else {
        Fault::None
    };

    fn exit(status: debug::ExitStatus) -> ! {
        debug::exit(status);
        loop {
            core::hint::spin_loop();
        }
    }

    #[entry]
    fn main() -> ! {
        let Ok(mut out) = hio::hstdout() else {
            exit(debug::EXIT_FAILURE);
        };
        if run(&mut out, FAULT).is_err() {
            exit(debug::EXIT_FAILURE);
        }
        exit(debug::EXIT_SUCCESS);
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        if let Ok(mut err) = hio::hstderr() {
            let _ = err.write_all(b"PANIC\n");
        }
        exit(debug::EXIT_FAILURE);
    }
}
