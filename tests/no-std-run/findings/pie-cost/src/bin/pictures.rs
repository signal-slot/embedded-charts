//! Prints the checksums of the test pictures. The host program takes the
//! number of random pies; the emulated image draws a fixed, smaller number and
//! then measures stack and instructions.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg(not(target_os = "none"))]
fn main() {
    struct Out;

    impl std::fmt::Write for Out {
        fn write_str(&mut self, text: &str) -> std::fmt::Result {
            print!("{text}");
            Ok(())
        }
    }

    let count = std::env::args().nth(1).and_then(|n| n.parse().ok());
    let count = count.expect("usage: pictures <number of random pies>");
    pie_cost::pictures(&mut Out, &mut pie_cost::Frame::new(), count).unwrap();

    #[cfg(feature = "count")]
    for slices in [2, 4, 8, 16] {
        use embedded_charts::chart::pie::{EDGES, LOOKS};
        use std::sync::atomic::Ordering::Relaxed;
        let pie = pie_cost::Pie::measured(slices);
        LOOKS.store(0, Relaxed);
        EDGES.store(0, Relaxed);
        assert!(pie.draw(pie_cost::whole(), &mut pie_cost::Nothing));
        println!(
            "count {slices} slices={} edges={}",
            LOOKS.load(Relaxed),
            EDGES.load(Relaxed)
        );
    }
}

#[cfg(target_os = "none")]
mod image {
    use core::fmt::{self, Write};

    use cortex_m::peripheral::{syst::SystClkSource, SYST};
    use cortex_m_semihosting::{debug, hio};
    use pie_cost::{pictures, whole, Frame, Nothing, Pie};

    /// Random pies drawn here.
    const RANDOM: u32 = 150;

    struct Out;

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let mut out = hio::hstdout().map_err(|_| fmt::Error)?;
            out.write_all(s.as_bytes()).map_err(|_| fmt::Error)
        }
    }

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

    /// Bytes painted below the stack pointer.
    const PAINTED: usize = 16 * 1024;
    /// Left alone right below the stack pointer, for `stack` itself.
    const GAP: usize = 128;
    const PAINT: u32 = 0xa5c3_5a3c;

    /// Bytes of stack that `f` uses below this frame.
    #[inline(never)]
    fn stack(f: impl FnOnce()) -> usize {
        let top = (cortex_m::register::msp::read() as usize - GAP) & !3;
        let bottom = top - PAINTED;
        for at in (bottom..top).step_by(4) {
            // SAFETY: free stack; the image has megabytes of it.
            unsafe { (at as *mut u32).write_volatile(PAINT) };
        }
        f();
        let mut at = bottom;
        // SAFETY: as above.
        while at < top && unsafe { (at as *const u32).read_volatile() } == PAINT {
            at += 4;
        }
        assert!(at > bottom && at < top);
        top + GAP - at
    }

    #[inline(never)]
    fn draw(pie: &Pie) {
        assert!(pie.draw(whole(), &mut Nothing));
    }

    fn run(out: &mut Out) -> fmt::Result {
        static mut FRAME: Frame = Frame::new();
        // SAFETY: the only use, in a function that is called once.
        pictures(out, unsafe { &mut *core::ptr::addr_of_mut!(FRAME) }, RANDOM)?;

        let mut syst = cortex_m::Peripherals::take().ok_or(fmt::Error)?.SYST;
        syst.set_clock_source(SystClkSource::Core);
        syst.set_reload(0x00ff_ffff);
        syst.enable_counter();
        // A loop of two instructions per round, to turn ticks into instructions.
        const ROUNDS: u32 = 1_000_000;
        let unit = ticks(&mut syst, || {
            // SAFETY: only counts a register down to zero.
            unsafe {
                core::arch::asm!("2:", "subs {n}, #1", "bne 2b", n = inout(reg) ROUNDS => _);
            }
        });
        for slices in [2, 4, 8, 16] {
            let pie = Pie::measured(slices);
            let time = ticks(&mut syst, || draw(&pie));
            let instructions = u64::from(time) * u64::from(2 * ROUNDS) / u64::from(unit);
            let stack = stack(|| draw(&pie));
            writeln!(
                out,
                "cost {slices} instructions={instructions} stack={stack}"
            )?;
        }
        writeln!(out, "done")
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let status = match run(&mut Out) {
            Ok(()) => debug::EXIT_SUCCESS,
            Err(_) => debug::EXIT_FAILURE,
        };
        stop(status)
    }

    fn stop(status: debug::ExitStatus) -> ! {
        debug::exit(status);
        loop {
            cortex_m::asm::nop();
        }
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        let _ = writeln!(Out, "\nPANIC {info}");
        stop(debug::EXIT_FAILURE)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        let _ = writeln!(Out, "\nPANIC HardFault");
        stop(debug::EXIT_FAILURE)
    }
}
