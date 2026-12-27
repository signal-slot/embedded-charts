//! The emulator image: prints the same lines through semihosting. On a host
//! target it is an empty program, so that `cargo clippy --all-targets` works.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg(not(target_os = "none"))]
fn main() {}

#[cfg(target_os = "none")]
mod image {
    use core::fmt::Write;

    use cortex_m_rt::entry;
    use cortex_m_semihosting::{debug, hio};
    use no_std_run_drivers::{run, Fault};

    fn exit(status: debug::ExitStatus) -> ! {
        debug::exit(status);
        loop {
            core::hint::spin_loop();
        }
    }

    #[cfg(not(feature = "inject"))]
    fn fault() -> Fault {
        Fault::None
    }

    /// The fault that the last word of QEMU's semihosting command line names.
    #[cfg(feature = "inject")]
    fn fault() -> Fault {
        let mut line = [0u8; 64];
        let mut block = [line.as_mut_ptr() as usize, line.len()];
        // SAFETY: SYS_GET_CMDLINE takes the address and length of a buffer that
        // is writable and outlives the call, and writes at most that length.
        let status = unsafe {
            cortex_m_semihosting::syscall1(
                cortex_m_semihosting::nr::GET_CMDLINE,
                block.as_mut_ptr() as usize,
            )
        };
        assert_eq!(status, 0, "no command line");
        // SAFETY: the call above wrote to `line` behind the compiler's back.
        let line = unsafe { core::ptr::read_volatile(&line) };
        let end = line.iter().position(|&b| b == 0).unwrap_or(line.len());
        match line[..end].rsplit(|&b| b == b' ').next() {
            Some(b"none") => Fault::None,
            Some(b"change") => Fault::Change,
            Some(b"missing") => Fault::Missing,
            Some(b"unknown") => Fault::Unknown,
            Some(b"panic") => Fault::Panic,
            Some(b"hang") => Fault::Hang,
            _ => panic!("no such fault"),
        }
    }

    #[entry]
    fn main() -> ! {
        let Ok(mut out) = hio::hstdout() else {
            exit(debug::EXIT_FAILURE);
        };
        if run(&mut out, fault()).is_err() {
            exit(debug::EXIT_FAILURE);
        }
        exit(debug::EXIT_SUCCESS);
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        if let Ok(mut err) = hio::hstderr() {
            let _ = writeln!(err, "PANIC {info}");
        }
        exit(debug::EXIT_FAILURE);
    }
}
