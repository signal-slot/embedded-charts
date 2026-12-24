//! Runs one call or probe, chosen by its number: a host program, and an image
//! for QEMU mps2-an385 that reads the number from the semihosting command line.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image {
    use core::fmt::{self, Write};
    use core::sync::atomic::{AtomicU32, Ordering};

    use cortex_m_semihosting::{debug, hio, syscall1};

    static CALL: AtomicU32 = AtomicU32::new(u32::MAX);

    struct Out;

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let mut out = hio::hstdout().map_err(|_| fmt::Error)?;
            out.write_all(s.as_bytes()).map_err(|_| fmt::Error)
        }
    }

    /// The last word of the command line, as a number.
    fn argument() -> Option<u32> {
        let mut line = [0u8; 64];
        let mut block = [line.as_mut_ptr() as usize, line.len()];
        // SAFETY: the block names a buffer of the stated length; QEMU writes the
        // command line into it and its length into the second word.
        let status = unsafe { syscall1!(GET_CMDLINE, block.as_mut_ptr()) };
        if status != 0 {
            return None;
        }
        let text = core::str::from_utf8(line.get(..block[1])?).ok()?;
        text.split(' ').next_back()?.parse().ok()
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let ran = argument().is_some_and(|n| {
            CALL.store(n, Ordering::Relaxed);
            axis_overflow::report(n, &mut Out).is_ok()
        });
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
    fn panic(info: &core::panic::PanicInfo) -> ! {
        let (file, line) = info.location().map_or(("?", 0), |l| (l.file(), l.line()));
        let n = CALL.load(Ordering::Relaxed);
        let done = axis_overflow::report_panic(n, file, line, &info.message(), &mut Out);
        exit(done.is_ok())
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        exit(false)
    }
}

/// Prints at once, so that nothing is lost when the call panics.
#[cfg(not(target_os = "none"))]
struct Printer;

#[cfg(not(target_os = "none"))]
impl std::fmt::Write for Printer {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        print!("{s}");
        Ok(())
    }
}

#[cfg(not(target_os = "none"))]
fn main() {
    let n: u32 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .filter(|&n| n <= axis_overflow::PROBE_DEPENDENCY)
        .expect("usage: axis-overflow <0..=12>");
    std::panic::set_hook(Box::new(move |info| {
        let (file, line) = info.location().map_or(("?", 0), |l| (l.file(), l.line()));
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("?");
        // A failure to print shows as a missing line.
        let _ = axis_overflow::report_panic(n, file, line, &message, &mut Printer);
    }));
    // The panic hook has written the line; only the unwinding is left to stop.
    let ran = std::panic::catch_unwind(|| axis_overflow::report(n, &mut Printer));
    if matches!(ran, Ok(Err(_))) {
        std::process::exit(1);
    }
}
