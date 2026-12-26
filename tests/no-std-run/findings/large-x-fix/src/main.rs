//! The measuring program: on the host with a command, and as an image for QEMU
//! mps2-an385, which draws the probes and counts instructions.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image {
    use core::fmt::{self, Write};

    use cortex_m::peripheral::{syst::SystClkSource, SYST};
    use cortex_m_semihosting::{debug, hio};
    use large_x_fix::{backend, probes, Along, Painter, SAMPLES};

    struct Out;

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let mut out = hio::hstdout().map_err(|_| fmt::Error)?;
            out.write_all(s.as_bytes()).map_err(|_| fmt::Error)
        }
    }

    /// Frames in one count.
    const FRAMES: u32 = 100;
    /// Rounds of the calibration loop, of `LOOP` instructions each.
    const ROUNDS: u32 = 1_000_000;
    const LOOP: u32 = 2;

    /// SysTick ticks that `f` takes. Under `-icount` the clock of the emulated
    /// machine advances by a fixed time with every instruction.
    fn ticks(syst: &mut SYST, f: impl FnOnce()) -> u32 {
        syst.clear_current();
        // The counter reads 0 until its first tick, which reloads it.
        while SYST::get_current() == 0 {}
        syst.has_wrapped();
        let start = SYST::get_current();
        f();
        let end = SYST::get_current();
        // The timer counts down. A wrap would make the count useless.
        assert!(!syst.has_wrapped() && end < start);
        start - end
    }

    fn run(out: &mut Out) -> fmt::Result {
        let mut painter = Painter::new();
        backend(out)?;
        probes(&mut painter, out)?;

        let mut syst = cortex_m::Peripherals::take().ok_or(fmt::Error)?.SYST;
        syst.set_clock_source(SystClkSource::Core);
        syst.set_reload(0x00ff_ffff);
        syst.enable_counter();
        let unit = ticks(&mut syst, || {
            // SAFETY: only counts a register down to zero.
            unsafe {
                core::arch::asm!("2:", "subs {n}, #1", "bne 2b", n = inout(reg) ROUNDS => _);
            }
        });
        painter.load(Along::X, 100);
        let frames = ticks(&mut syst, || {
            for _ in 0..FRAMES {
                painter.draw();
            }
        });
        let per_frame =
            u64::from(frames) * u64::from(ROUNDS * LOOP) / u64::from(unit) / u64::from(FRAMES);
        writeln!(
            out,
            "count instructions_per_frame={per_frame} points={SAMPLES} calibration_ticks={unit}"
        )
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        exit(run(&mut Out).is_ok())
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
        let _ = writeln!(Out, "{info}");
        exit(false)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        exit(false)
    }
}

#[cfg(not(target_os = "none"))]
fn main() -> std::fmt::Result {
    use large_x_fix::{backend, first_wrong, pictures, probes, Along, Painter, References};

    let mut out = String::new();
    let mut painter = Painter::new();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["probes"] => {
            backend(&mut out)?;
            probes(&mut painter, &mut out)?;
        }
        ["pictures"] => pictures::write(&mut out)?,
        ["scan", axis @ ("x" | "y"), stride] => {
            let along = if axis == "x" { Along::X } else { Along::Y };
            let stride = stride.parse().expect("a number of windows");
            let reference = References::new(along, &mut painter).checksum();
            let (wrong, drawn) = first_wrong(along, stride, &mut painter);
            let wrong = wrong.map_or("none".into(), |w| w.to_string());
            println!("scan {along} first_wrong={wrong} drawn={drawn} reference={reference:08x}");
        }
        _ => {
            eprintln!("usage: large-x-fix probes | pictures | scan <x|y> <stride>");
            std::process::exit(2);
        }
    }
    print!("{out}");
    Ok(())
}
