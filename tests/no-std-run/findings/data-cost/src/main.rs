//! On the host `data-cost trace` prints the checksums of every case,
//! `data-cost sums` those of the emulated part, `data-cost reads` how often the
//! aggregation reads a point, and `data-cost visits` (built by check.sh with
//! `--cfg counted`) the points that a push into the streaming buffer visits. As
//! an image for QEMU mps2-an385 it prints the sums and, with the feature `count`,
//! the instructions of the rows of the cost tables.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

use core::fmt::{self, Write};

use data_cost::{cost, Rng, Sum};

/// The lines that must be equal on the host and on the target.
fn sums(out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "backend|{}",
        core::any::type_name_of_val(&embedded_charts::math::Math::backend())
    )?;
    let (mut cases, mut total) = (0u32, Sum::default());
    data_cost::run(1, &mut |_, _, sum| {
        cases += 1;
        total.add(sum);
    });
    writeln!(out, "sum|{cases}|{:08x}|{:08x}", total.any_nan, total.exact)
}

fn sizes(out: &mut impl Write) -> fmt::Result {
    for (name, bytes) in cost::type_sizes() {
        writeln!(out, "bytes|{name}|{bytes}")?;
    }
    Ok(())
}

#[cfg(target_os = "none")]
mod image {
    use core::fmt::{self, Write};
    use core::hint::black_box;

    use cortex_m::peripheral::{syst::SystClkSource, SYST};
    use cortex_m_semihosting::{debug, hio};
    use embedded_charts::data::streaming::UnifiedStreamingBuffer;
    use embedded_charts::data::{Point2D, StaticDataSeries};

    use super::{cost, Rng};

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

    /// Under `-icount` the clock of the emulated machine advances by a fixed
    /// time with every instruction. SysTick then counts instructions.
    struct Counter {
        syst: SYST,
        unit: u32,
    }

    impl Counter {
        fn new(mut syst: SYST) -> Self {
            syst.set_clock_source(SystClkSource::Core);
            syst.set_reload(0x00ff_ffff);
            syst.enable_counter();
            let mut counter = Self { syst, unit: 1 };
            counter.unit = counter.ticks(|| {
                // SAFETY: only counts a register down to zero.
                unsafe {
                    core::arch::asm!("2:", "subs {n}, #1", "bne 2b", n = inout(reg) ROUNDS => _);
                }
            });
            counter
        }

        fn ticks(&mut self, f: impl FnOnce()) -> u32 {
            self.syst.clear_current();
            // The counter reads 0 until its first tick, which reloads it.
            while SYST::get_current() == 0 {}
            self.syst.has_wrapped();
            let start = SYST::get_current();
            f();
            let end = SYST::get_current();
            // The timer counts down. A wrap would make the count useless.
            assert!(!self.syst.has_wrapped() && end < start);
            start - end
        }

        fn instructions(&mut self, f: impl FnOnce()) -> u64 {
            u64::from(self.ticks(f)) * u64::from(ROUNDS * LOOP) / u64::from(self.unit)
        }
    }

    fn aggregation<const N: usize>(counter: &mut Counter, out: &mut Out) -> fmt::Result {
        for (row, name) in cost::AGGREGATIONS.iter().enumerate() {
            let mut rng = Rng::new(row as u32);
            let mut series = StaticDataSeries::<Point2D, N>::new();
            for i in 0..N {
                let (x, y) = cost::aggregation_input(row, i, N, &mut rng);
                series.push(Point2D::new(x, y)).map_err(|_| fmt::Error)?;
            }
            let mut result = StaticDataSeries::<Point2D, N>::new();
            let count = counter.instructions(|| {
                black_box(cost::aggregate(row, black_box(&series), &mut result)).unwrap()
            });
            black_box(result.as_slice());
            writeln!(out, "aggregate|{name}|{N}|{count}")?;
        }
        Ok(())
    }

    /// Per push into a buffer with free space (the `clear` before each filling
    /// included), per push into a full one, and per point read.
    fn stream<const N: usize>(counter: &mut Counter, out: &mut Out) -> fmt::Result {
        for (row, name) in cost::STREAMS.iter().enumerate() {
            let mut rng = Rng::new(row as u32);
            let mut points = [Point2D::new(0.0, 0.0); PUSHES];
            let mut buffer = UnifiedStreamingBuffer::<N>::new();
            let mut next = 0;
            let mut refill = |points: &mut [Point2D; PUSHES]| {
                for point in points {
                    *point = cost::stream_input(row, next, &mut rng);
                    next += 1;
                }
            };
            refill(&mut points);
            let free = counter.instructions(|| {
                for filling in points.chunks(N) {
                    buffer.clear();
                    for point in filling {
                        let _ = black_box(buffer.push(*point));
                    }
                }
            });
            while buffer.len() < N {
                refill(&mut points);
                for point in &points {
                    let _ = buffer.push(*point);
                }
            }
            refill(&mut points);
            let full = counter.instructions(|| {
                for point in &points {
                    let _ = black_box(buffer.push(*point));
                }
            });
            black_box(buffer.bounds());
            let read = counter.instructions(|| {
                for point in buffer.data() {
                    black_box(point);
                }
            });
            writeln!(
                out,
                "stream|{name}|{N}|{}|{}|{}",
                free / PUSHES as u64,
                full / PUSHES as u64,
                read / N as u64
            )?;
        }
        Ok(())
    }

    fn run(out: &mut Out) -> fmt::Result {
        super::sums(out)?;
        super::sizes(out)?;
        if cfg!(feature = "count") {
            costs(out)?;
        }
        writeln!(out, "end")
    }

    fn costs(out: &mut Out) -> fmt::Result {
        let syst = cortex_m::Peripherals::take().ok_or(fmt::Error)?.SYST;
        let mut counter = Counter::new(syst);
        aggregation::<64>(&mut counter, out)?;
        aggregation::<256>(&mut counter, out)?;
        aggregation::<1024>(&mut counter, out)?;
        stream::<32>(&mut counter, out)?;
        stream::<100>(&mut counter, out)?;
        stream::<512>(&mut counter, out)?;
        stream::<2048>(&mut counter, out)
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

/// Reads of a coordinate per input point, for the rows of the aggregation table.
#[cfg(not(target_os = "none"))]
mod reads {
    use std::cell::Cell;

    use embedded_charts::data::{DataPoint, StaticDataSeries};

    use super::{cost, Rng};

    thread_local!(static READS: Cell<usize> = const { Cell::new(0) });

    #[derive(Clone, Copy, PartialEq)]
    struct Counted(f32, f32);

    impl DataPoint for Counted {
        type X = f32;
        type Y = f32;
        fn new(x: f32, y: f32) -> Self {
            Self(x, y)
        }
        fn x(&self) -> f32 {
            READS.set(READS.get() + 1);
            self.0
        }
        fn y(&self) -> f32 {
            READS.set(READS.get() + 1);
            self.1
        }
    }

    fn size<const N: usize>() {
        for (row, name) in cost::AGGREGATIONS.iter().enumerate() {
            let mut rng = Rng::new(row as u32);
            let mut series = StaticDataSeries::<Counted, N>::new();
            for i in 0..N {
                let (x, y) = cost::aggregation_input(row, i, N, &mut rng);
                series.push(Counted(x, y)).unwrap();
            }
            let mut result = StaticDataSeries::<Counted, N>::new();
            READS.set(0);
            cost::aggregate(row, &series, &mut result).unwrap();
            println!("reads|{name}|{N}|{:.1}", READS.get() as f64 / N as f64);
        }
    }

    pub fn print() {
        size::<64>();
        size::<256>();
        size::<1024>();
    }
}

/// The library copy counts every point that it reads from the streaming buffer.
#[cfg(counted)]
mod visits {
    use std::sync::atomic::Ordering::Relaxed;

    use embedded_charts::data::streaming::UnifiedStreamingBuffer;

    use super::{cost, Rng};

    const PUSHES: u32 = 20_000;

    fn size<const N: usize>() {
        for (row, name) in cost::STREAMS.iter().enumerate() {
            let mut rng = Rng::new(row as u32);
            let mut buffer = UnifiedStreamingBuffer::<N>::new();
            for i in 0..N as u32 {
                buffer.push(cost::stream_input(row, i, &mut rng)).unwrap();
            }
            embedded_charts::VISITS.store(0, Relaxed);
            for i in 0..PUSHES {
                buffer
                    .push(cost::stream_input(row, N as u32 + i, &mut rng))
                    .unwrap();
            }
            let visits = f64::from(embedded_charts::VISITS.load(Relaxed));
            println!("visits|{name}|{N}|{:.1}", visits / f64::from(PUSHES));
        }
    }

    pub fn print() {
        size::<32>();
        size::<100>();
        size::<512>();
        size::<2048>();
    }
}

#[cfg(not(target_os = "none"))]
fn main() -> std::io::Result<()> {
    use std::io::Write as _;

    let mut text = String::new();
    match std::env::args().nth(1).as_deref() {
        Some("trace") => {
            let mut out = std::io::BufWriter::new(std::io::stdout().lock());
            let mut result = Ok(());
            data_cost::run(data_cost::HOST_FACTOR, &mut |name, case, sum| {
                if result.is_ok() {
                    result = writeln!(
                        out,
                        "{name}, case {case}: {:08x} {:08x}",
                        sum.any_nan, sum.exact
                    );
                }
            });
            result?;
            return out.flush();
        }
        Some("sums") => sums(&mut text).unwrap(),
        Some("bytes") => sizes(&mut text).unwrap(),
        Some("reads") => reads::print(),
        #[cfg(counted)]
        Some("visits") => visits::print(),
        _ => {
            eprintln!("usage: data-cost trace | sums | bytes | reads | visits (only in check.sh)");
            std::process::exit(2);
        }
    }
    print!("{text}");
    Ok(())
}
