//! On the host `ring-push trace` prints the state after every operation, and
//! `ring-push visits` (built by check.sh with `--cfg counted`) the points that
//! pushes visit. As an image for QEMU mps2-an385 it prints a checksum over the
//! same operations and counts the instructions of pushes.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image {
    use core::fmt::{self, Write};
    use core::hint::black_box;

    use cortex_m::peripheral::{syst::SystClkSource, SYST};
    use cortex_m_semihosting::{debug, hio};
    use embedded_charts::data::{Point2D, PointRingBuffer};
    use ring_push::{input, ops, Rng, INPUTS};

    struct Out;

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let mut out = hio::hstdout().map_err(|_| fmt::Error)?;
            out.write_all(s.as_bytes()).map_err(|_| fmt::Error)
        }
    }

    /// Pushes in one count.
    const PUSHES: usize = 1024;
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

    /// Instructions per push into a buffer with free space (the `clear` before
    /// each filling included) and into a full one.
    fn count<const N: usize>(syst: &mut SYST, unit: u32, out: &mut Out) -> fmt::Result {
        let per_push = |ticks: u32| {
            u64::from(ticks) * u64::from(ROUNDS * LOOP) / u64::from(unit) / PUSHES as u64
        };
        for (kind, name) in INPUTS.iter().enumerate() {
            let mut rng = Rng::new(kind as u32);
            let mut points = [Point2D::new(0.0, 0.0); PUSHES];
            let mut ring = PointRingBuffer::<N>::new();
            for (i, point) in points.iter_mut().enumerate() {
                *point = input(kind, i as u32, &mut rng);
            }
            let free = ticks(syst, || {
                for filling in points.chunks(N) {
                    ring.clear();
                    for point in filling {
                        let _ = black_box(ring.push_point(*point));
                    }
                }
            });
            assert!(ring.is_full());
            for (i, point) in points.iter_mut().enumerate() {
                *point = input(kind, (PUSHES + i) as u32, &mut rng);
            }
            let full = ticks(syst, || {
                for point in &points {
                    let _ = black_box(ring.push_point(*point));
                }
            });
            black_box(ring.bounds());
            writeln!(
                out,
                "instructions|{name}|{N}|{}|{}",
                per_push(free),
                per_push(full)
            )?;
        }
        Ok(())
    }

    fn run(out: &mut Out) -> fmt::Result {
        let (mut steps, mut sum) = (0u32, 0);
        ops::run(&mut |step| {
            steps += 1;
            sum = step.sum(sum);
        });
        writeln!(out, "operations|{steps}|{sum:08x}")?;
        writeln!(out, "bytes|{}", size_of::<PointRingBuffer<32>>())?;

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
        count::<8>(&mut syst, unit, out)?;
        count::<32>(&mut syst, unit, out)?;
        count::<128>(&mut syst, unit, out)?;
        count::<512>(&mut syst, unit, out)?;
        writeln!(out, "end")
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

/// The library copy counts every point that a scan for bounds visits.
#[cfg(counted)]
mod visits {
    use std::sync::atomic::Ordering::Relaxed;

    use embedded_charts::data::{
        Point2D, PointRingBuffer, SourceConfig, StreamingDataSource, UnifiedStreamingBuffer,
    };
    use ring_push::{input, Rng, INPUTS};

    /// Fills `N` places, then pushes `PUSHES` more. Prints scans per 100 pushes
    /// and visited points per push, before and after the buffer is full.
    const PUSHES: u32 = 20_000;

    fn count(what: &str, capacity: usize, mut push: impl FnMut(Point2D)) {
        let (what, kind) = what.split_once('|').unwrap();
        let kind: usize = kind.parse().unwrap();
        let mut rng = Rng::new(kind as u32);
        print!("visits|{what}|{}|{capacity}", INPUTS[kind]);
        let capacity = capacity as u32;
        for (from, to) in [(0, capacity), (capacity, capacity + PUSHES)] {
            let (mut scans, mut points) = (0, 0);
            for i in from..to {
                let point = input(kind, i, &mut rng);
                embedded_charts::VISITS.store(0, Relaxed);
                push(point);
                let visited = embedded_charts::VISITS.load(Relaxed);
                scans += (visited > 0) as u32;
                points += visited;
            }
            let pushes = f64::from(to - from);
            print!(
                "|{:.1}|{:.1}",
                f64::from(scans) * 100.0 / pushes,
                points as f64 / pushes
            );
        }
        println!();
    }

    fn capacity<const N: usize>() {
        for kind in 0..INPUTS.len() {
            let mut ring = PointRingBuffer::<N>::new();
            count(&format!("ring|{kind}"), N, |p| ring.push_point(p).unwrap());
            let mut buffer = UnifiedStreamingBuffer::<N>::new();
            count(&format!("streaming buffer|{kind}"), N, |p| {
                buffer.push(p).unwrap()
            });
            // It refuses a NaN if it validates the data.
            let config = SourceConfig::new().with_validate_data(false);
            let mut source = StreamingDataSource::<N>::with_config(1, config);
            count(&format!("data source|{kind}"), N, |p| {
                source.update(p).unwrap()
            });
        }
    }

    pub fn print() {
        capacity::<8>();
        capacity::<32>();
        capacity::<128>();
        capacity::<512>();
    }
}

#[cfg(not(target_os = "none"))]
fn main() -> std::io::Result<()> {
    use std::io::Write;

    match std::env::args().nth(1).as_deref() {
        Some("trace") => {
            let mut out = std::io::BufWriter::new(std::io::stdout().lock());
            let mut result = Ok(());
            ring_push::ops::run(&mut |s| {
                if result.is_ok() {
                    result = writeln!(
                        out,
                        "capacity={} mode={:?} tracked={} seed={} step={} {}={:x} len={} \
                         bounds={:x?} counters={:?} events={:08x} order={:08x},{:08x}",
                        s.capacity,
                        s.mode,
                        s.tracked,
                        s.seed,
                        s.step,
                        s.operation,
                        s.result,
                        s.len,
                        s.bounds,
                        s.counters,
                        s.events,
                        s.time_order,
                        s.storage_order,
                    );
                }
            });
            result?;
            out.flush()
        }
        #[cfg(counted)]
        Some("visits") => {
            visits::print();
            Ok(())
        }
        Some("bytes") => {
            let size = size_of::<embedded_charts::data::PointRingBuffer<32>>();
            println!("bytes|{size}");
            Ok(())
        }
        _ => {
            eprintln!("usage: ring-push trace | bytes | visits (only in check.sh)");
            std::process::exit(2);
        }
    }
}
