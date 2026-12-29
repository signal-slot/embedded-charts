//! The emulated image: SysTick takes the samples, the main loop draws them.
//! Also the faults that `check.sh --self-test` injects.

use core::{cell::RefCell, fmt::Write, mem::MaybeUninit};

use cortex_m::peripheral::{syst::SystClkSource, SYST};
use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hio};
use critical_section::Mutex;
use interrupts::{write_end, write_start, Samples, Scene, FIRST_SAMPLES, FRAMES};

/// Processor clocks between two interrupts, at the machine's 25 MHz.
const PERIOD: u32 = 25_000;

/// Set at build time by the self-test; unset or empty in a normal build.
const FAULT: Option<&str> = option_env!("INTERRUPTS_FAULT");
/// The frame in which an injected fault happens.
const FAULT_FRAME: u32 = 5;

struct Shared {
    samples: Samples,
    /// Interrupts whose handler made the FPU save the main loop's registers.
    fpu_saves: u32,
}

static SHARED: Mutex<RefCell<Option<Shared>>> = Mutex::new(RefCell::new(None));

/// Run `f` on the shared state in a critical section.
fn with_shared<R>(f: impl FnOnce(&mut Shared) -> R) -> R {
    critical_section::with(|cs| match SHARED.borrow_ref_mut(cs).as_mut() {
        Some(shared) => f(shared),
        None => panic!("interrupt before the set-up"),
    })
}

/// The FPU state of an exception (FPCCR.LSPACT): space for the FP registers of
/// the interrupted code is reserved, but they are not saved yet. The first FP
/// instruction of the handler saves them and clears the bit.
#[cfg(target_abi = "eabihf")]
fn fpu_save_pending() -> bool {
    // SAFETY: reads a register that has no read side effects.
    unsafe { (*cortex_m::peripheral::FPU::PTR).fpccr.read() & 1 != 0 }
}
#[cfg(not(target_abi = "eabihf"))]
fn fpu_save_pending() -> bool {
    false
}

/// Not inlined, so that no FP instruction comes before the first look at LSPACT.
#[inline(never)]
fn take_sample() {
    with_shared(|shared| shared.samples.take());
}

#[exception]
fn SysTick() {
    let pending = fpu_save_pending();
    take_sample();
    if pending && !fpu_save_pending() {
        with_shared(|shared| shared.fpu_saves += 1);
    }
}

/// Samples and FPU saves so far.
fn counts() -> (u32, u32) {
    with_shared(|shared| (shared.samples.taken(), shared.fpu_saves))
}

#[inline(never)]
fn run(scene: &mut Scene, syst: &mut SYST, out: &mut hio::HostStream) -> core::fmt::Result {
    write_start(out)?;
    let mut wanted = FIRST_SAMPLES;
    for n in 1..=FRAMES {
        let fault = FAULT.filter(|_| n == FAULT_FRAME);
        while counts().0 < wanted {
            cortex_m::asm::wfi();
        }
        wanted = with_shared(|shared| {
            scene.copy(&shared.samples);
            shared.samples.taken() + 1
        });

        if FAULT == Some("idle") {
            syst.disable_interrupt();
        }
        let before = counts();
        scene.draw();
        let after = counts();
        syst.enable_interrupt();

        match fault {
            Some("checksum") => scene.spoil(),
            Some("panic") => panic!("injected by the self-test"),
            Some("hardfault") => cortex_m::asm::udf(),
            Some("short") => return Ok(()),
            Some("hang") => loop {
                cortex_m::asm::nop();
            },
            _ => {}
        }
        if fault != Some("missing") {
            scene.write_line(n, out)?;
        }
        let (during, saves) = (after.0 - before.0, after.1 - before.1);
        writeln!(out, "DURING n={n} interrupts={during} fpu={saves}")?;
    }
    write_end(out)
}

#[entry]
fn main() -> ! {
    static mut SCENE: MaybeUninit<Scene> = MaybeUninit::uninit();

    let (Some(p), Ok(mut out)) = (cortex_m::Peripherals::take(), hio::hstdout()) else {
        stop()
    };
    // `check.sh --self-test`: without ASPEN and LSPEN the processor does not
    // save the FP registers of the code that an interrupt stops.
    #[cfg(target_abi = "eabihf")]
    if FAULT == Some("fpu") {
        // SAFETY: breaks the main loop's floating-point results, on purpose.
        unsafe { p.FPU.fpccr.modify(|v| v & !(0b11 << 30)) };
        cortex_m::asm::isb();
    }

    let scene = SCENE.write(Scene::new());
    critical_section::with(|cs| {
        SHARED.replace(
            cs,
            Some(Shared {
                samples: Samples::new(),
                fpu_saves: 0,
            }),
        )
    });
    let mut syst = p.SYST;
    syst.set_clock_source(SystClkSource::Core);
    syst.set_reload(PERIOD - 1);
    syst.clear_current();
    syst.enable_counter();
    syst.enable_interrupt();

    if run(scene, &mut syst, &mut out).is_ok() {
        debug::exit(debug::EXIT_SUCCESS);
    }
    stop()
}

/// End QEMU with a failure.
fn stop() -> ! {
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::nop();
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // The message must not be mixed with samples that still arrive.
    cortex_m::interrupt::disable();
    if let Ok(mut out) = hio::hstdout() {
        let _ = writeln!(out, "PANIC {info}");
    }
    stop()
}

#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    if let Ok(mut out) = hio::hstdout() {
        let _ = writeln!(out, "HARDFAULT pc={:#010x}", frame.pc());
    }
    stop()
}
