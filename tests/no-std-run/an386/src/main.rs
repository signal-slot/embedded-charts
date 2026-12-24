//! Runs chart-bench's line, bar and pie commands on QEMU's mps2-an386
//! (Cortex-M4 with FPU, thumbv7em-none-eabihf) and prints the lines through
//! semihosting, so `check.sh` can compare them with the host reference built
//! from the same commit and maths backend.
//!
//! As in hardware/qemu-an505, the profile is [`FRDM_MCXA153`], the target is
//! chart-bench's 128x64 [`FrameBuffer`] and the probe is [`NoProbe`].
//!
//! Besides chart-bench's lines the image prints `CMD <command>` before each
//! command, an `FPU` line before and after the commands, and `DONE` last.
#![no_std]
#![no_main]

use chart_bench::{run_command, write_banner, FrameBuffer, NoProbe, Sink, FRDM_MCXA153};
use chart_bench::{write_dec, write_hex8};
use cortex_m::peripheral::{CPUID, FPU, SCB};
use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hio};

/// What is run, in order. The only copy of the list: check.sh runs the host
/// reference for the commands it reads from the `CMD` lines.
const COMMANDS: &[&[u8]] = &[
    b"std",
    b"run kind=line n=1",
    b"run kind=line n=2",
    b"run kind=line n=3",
    b"run kind=line n=7",
    b"run kind=line n=17",
    b"run kind=line n=64",
    b"run kind=line n=100",
    b"run kind=line n=127",
    b"run kind=line n=129",
    b"run kind=line n=255",
    b"run kind=line n=256",
    b"run kind=bar n=1",
    b"run kind=bar n=2",
    b"run kind=bar n=3",
    b"run kind=bar n=9",
    b"run kind=bar n=10",
    b"run kind=bar n=11",
    b"run kind=bar n=64",
    b"run kind=bar n=128",
    b"run kind=bar n=256",
    b"run kind=pie n=1 radius=1",
    b"run kind=pie n=1 radius=32",
    b"run kind=pie n=2 radius=2",
    b"run kind=pie n=3 radius=13",
    b"run kind=pie n=4 radius=32",
    b"run kind=pie n=6 radius=31",
    b"run kind=pie n=7 radius=20",
    b"run kind=pie n=11 radius=29",
    b"run kind=pie n=13 radius=7",
    b"run kind=pie n=16 radius=32",
];

/// Semihosting stdout.
struct Out {
    stream: hio::HostStream,
    /// `selftest-change`: the next `ok=1` is written as `ok=0`.
    change: bool,
}

impl Sink for Out {
    fn write(&mut self, mut bytes: &[u8]) {
        if self.change && bytes == b" ok=1" {
            self.change = false;
            bytes = b" ok=0";
        }
        if self.stream.write_all(bytes).is_err() {
            debug::exit(debug::EXIT_FAILURE);
        }
    }
}

/// `FPU cpacr=<hex> mvfr0=<hex> cpuid=<hex> fpca=<0|1>`: whether the FPU is
/// there (MVFR0), enabled (CPACR, set by cortex-m-rt for this target) and
/// used so far (CONTROL.FPCA, set by the first floating-point instruction).
fn write_fpu_state(out: &mut Out) {
    // SAFETY: reads of read-only or plain configuration registers.
    let (cpacr, mvfr0, cpuid) = unsafe {
        (
            (*SCB::PTR).cpacr.read(),
            (*FPU::PTR).mvfr[0].read(),
            (*CPUID::PTR).base.read(),
        )
    };
    out.write(b"FPU cpacr=");
    write_hex8(out, cpacr);
    out.write(b" mvfr0=");
    write_hex8(out, mvfr0);
    out.write(b" cpuid=");
    write_hex8(out, cpuid);
    out.write(b" fpca=");
    write_dec(
        out,
        u64::from(cortex_m::register::control::read().fpca().is_active()),
    );
    out.write(b"\n");
}

#[entry]
fn main() -> ! {
    let Ok(stream) = hio::hstdout() else {
        fail(b"NO STDOUT\n");
    };
    let mut out = Out {
        stream,
        change: cfg!(feature = "selftest-change"),
    };
    let mut fb = FrameBuffer::new();
    write_banner(FRDM_MCXA153.board, &mut out);
    write_fpu_state(&mut out);
    for (i, cmd) in COMMANDS.iter().enumerate() {
        out.write(b"CMD ");
        out.write(cmd);
        out.write(b"\n");
        if cfg!(feature = "selftest-missing") && i + 1 == COMMANDS.len() {
            continue;
        }
        run_command(cmd, &FRDM_MCXA153, &mut fb, &mut NoProbe, &mut out);
        selftest_stop();
    }
    write_fpu_state(&mut out);
    out.write(b"DONE commands=");
    write_dec(&mut out, COMMANDS.len() as u64);
    out.write(b"\n");
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        core::hint::spin_loop();
    }
}

/// The deliberate panic, hard fault or endless loop of `check.sh selftest`;
/// does nothing in a normal build.
fn selftest_stop() {
    #[cfg(feature = "selftest-panic")]
    panic!("selftest");
    #[cfg(feature = "selftest-fault")]
    cortex_m::asm::udf();
    #[cfg(feature = "selftest-hang")]
    loop {
        core::hint::spin_loop();
    }
}

/// Reports on semihosting stderr and ends QEMU with a failure.
fn fail(message: &[u8]) -> ! {
    if let Ok(mut err) = hio::hstderr() {
        let _ = err.write_all(message);
    }
    debug::exit(debug::EXIT_FAILURE);
    loop {
        core::hint::spin_loop();
    }
}

/// Also takes usage, bus and memory faults: they are not enabled on their own
/// and escalate to a hard fault.
#[exception]
unsafe fn HardFault(_: &ExceptionFrame) -> ! {
    fail(b"HARDFAULT\n")
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    fail(b"PANIC\n")
}
