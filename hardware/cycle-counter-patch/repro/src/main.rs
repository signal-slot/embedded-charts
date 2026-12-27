//! Times loops of known length with the counting code of the FRDM-MCXA153
//! firmware, on QEMU's mps2-an505 with `-icount shift=6`.
//!
//! One instruction then takes 2^6 ns. The board model's core clock is 20 MHz
//! (50 ns), so an instruction is 1.28 SysTick ticks and one wrap (2^24 ticks)
//! is 13,107,200 instructions. These are emulator ticks, not board cycles.
//!
//! Output: `CLOCK <dwt|systick>`, one `RUN` line per loop, one `EDGE` line per
//! PRIMASK state, `DONE runs=<n>`.
#![no_std]
#![no_main]

use core::arch::asm;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use cortex_m::peripheral::{syst::SystClkSource, DWT, SCB};
use cortex_m_rt::{entry, exception};
use cortex_m_semihosting::{debug, hprintln};

// RELOAD, WRAPS, DWT_CLOCK, SysTick, now, since and start_clock, copied from
// the firmware by build.rs.
include!(concat!(env!("OUT_DIR"), "/clock.rs"));

/// Instructions per wrap.
const WRAP: u32 = 13_107_200;
/// Loop lengths in tenths of a wrap.
const LOOPS: [u32; 3] = [1, 10, 33];
/// Start phases in thousandths of a wrap.
const PHASES: [u32; 6] = [0, 250, 500, 750, 950, 999];

/// Executes `2 * n` instructions (n > 0).
#[inline(always)]
fn burn(n: u32) {
    // SAFETY: changes one register and the flags.
    unsafe {
        asm!("2: subs {n}, {n}, #1", "bne 2b", n = inout(reg) n => _, options(nomem, nostack));
    }
}

/// Back to the state after a reset, with PRIMASK as asked; then the
/// firmware's own start of the clock.
fn restart(masked: bool) {
    cortex_m::interrupt::disable();
    // SAFETY: single-threaded, and the earlier instance is gone.
    let mut cp = unsafe { cortex_m::Peripherals::steal() };
    cp.SYST.disable_counter();
    cp.SYST.disable_interrupt();
    SCB::clear_pendst();
    WRAPS.store(0, Ordering::Relaxed);
    if !masked {
        // SAFETY: no critical section is open.
        unsafe { cortex_m::interrupt::enable() };
    }
    start_clock(cp);
}

#[entry]
fn main() -> ! {
    let mut runs = 0;
    restart(false);
    let dwt = DWT_CLOCK.load(Ordering::Relaxed);
    hprintln!("CLOCK {}", if dwt { "dwt" } else { "systick" });

    for masked in [true, false] {
        for tenths in LOOPS {
            for phase in PHASES {
                let insns = WRAP / 10 * tenths;
                restart(masked);
                burn(WRAP / 1000 * phase / 2 + 1);
                let t0 = now();
                burn(insns / 2);
                let got = since(t0);
                // 1.28 ticks per instruction.
                let expect = (u64::from(insns) * 32 / 25) as u32;
                // Missing ticks (stamps count modulo 2^32), rounded to whole
                // wraps; `off` is the rest.
                let missing = expect.wrapping_sub(got) as i32;
                let lost = (missing + (1 << 23)) >> 24;
                let off = (lost << 24) - missing;
                hprintln!(
                    "RUN primask={} wraps={}.{} phase=0.{:03} expect={} got={} lost={} off={}",
                    u8::from(masked),
                    tenths / 10,
                    tenths % 10,
                    phase,
                    expect,
                    got,
                    lost,
                    off
                );
                runs += 1;
            }
        }
        // Stamps in quick succession across a wrap, at 64 alignments: each
        // must be a little later than the one before it.
        let (mut bad, mut steps) = (0, 0);
        for shift in 1..=64 {
            restart(masked);
            burn(WRAP / 2 - 400 + shift);
            let mut last = now();
            for _ in 0..100 {
                let t = now();
                bad += u32::from(t.wrapping_sub(last) > 1000);
                steps += 1;
                last = t;
            }
        }
        hprintln!(
            "EDGE primask={} steps={} bad={}",
            u8::from(masked),
            steps,
            bad
        );
    }
    hprintln!("DONE runs={}", runs);
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    hprintln!("PANIC");
    debug::exit(debug::EXIT_FAILURE);
    loop {
        core::hint::spin_loop();
    }
}
