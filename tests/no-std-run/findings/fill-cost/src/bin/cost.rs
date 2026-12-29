//! Counts the instructions and the stack of single charts on QEMU mps2-an385.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod target {
    use core::{
        fmt::{self, Write},
        ptr::addr_of_mut,
    };

    use cortex_m::peripheral::{syst::SystClkSource, SYST};
    use embedded_charts::chart::traits::Chart;
    use fill_cost::{
        cases::{chart, load, Look, Series, EVEN, UNEVEN},
        image, Frame,
    };

    static mut FRAME: Frame = Frame::new();

    type Points = &'static [(f32, f32)];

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

    /// Words below the stack pointer that are watched: 32 KiB.
    const WATCHED: usize = 8192;
    const MARK: u32 = 0x5afe_c0de;

    /// Bytes of stack that `f` uses.
    #[inline(never)]
    fn stack(f: impl FnOnce()) -> usize {
        let top = cortex_m::register::msp::read() as usize - 256;
        let bottom = top - 4 * WATCHED;
        for at in (bottom..top).step_by(4) {
            // SAFETY: free RAM: the machine has 4 MiB, and the stack grows
            // down from its end. Nothing is on it below the stack pointer.
            unsafe { (at as *mut u32).write_volatile(MARK) };
        }
        f();
        let used = (bottom..top)
            .step_by(4)
            // SAFETY: as above.
            .find(|at| unsafe { (*at as *const u32).read_volatile() } != MARK);
        let deepest = used.unwrap_or(top);
        assert!(deepest > bottom);
        top + 256 - deepest
    }

    fn run(out: &mut image::Out) -> fmt::Result {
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
        // SAFETY: `main` runs once, and nothing else uses the frame.
        let frame = unsafe { &mut *addr_of_mut!(FRAME) };
        let mut series = Series::new();
        let filled = Look::filled(128, 64, 8);
        let no_fill = Look {
            fill: false,
            ..filled
        };
        const THREE: Points = &[(0.0, 0.0), (1.0, 5.0), (12.0, 1.0)];
        let charts: [(&str, Points, Look); 7] = [
            ("uneven-9-smooth", &UNEVEN, filled),
            ("uneven-9-smooth-no-fill", &UNEVEN, no_fill),
            ("uneven-9-smooth-320x64", &UNEVEN, Look::filled(320, 64, 8)),
            ("three-smooth", THREE, filled),
            ("even-12-smooth", &EVEN, filled),
            ("even-12-straight", &EVEN, Look::filled(128, 64, 0)),
            (
                "two-falling-straight",
                &[(1.0, 1.0), (0.0, 5.0)],
                Look::filled(128, 64, 0),
            ),
        ];
        for (name, points, look) in charts {
            load(points, &mut series);
            let chart = chart(&look).ok_or(fmt::Error)?;
            let mut draw = || {
                let done = chart.draw(&series, chart.config(), look.viewport, frame);
                assert!(done.is_ok());
            };
            let count = ticks(&mut syst, &mut draw);
            let instructions = u64::from(count) * u64::from(ROUNDS * LOOP) / u64::from(unit);
            let stack = stack(&mut draw);
            writeln!(out, "cost {name} instructions={instructions} stack={stack}")?;
        }
        out.flush()
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        image::exit(run(&mut image::Out::new()).is_ok())
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        image::panicked(info)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        image::exit(false)
    }
}

#[cfg(not(target_os = "none"))]
fn main() {
    eprintln!("cost: build it for thumbv6m-none-eabi");
}
