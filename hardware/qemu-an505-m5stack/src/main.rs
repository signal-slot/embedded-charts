//! Runs the M5Stack Core Basic profile's commands on QEMU's mps2-an505
//! (Cortex-M33, thumbv8m.main-none-eabi) and prints the lines through
//! semihosting, so `check.sh` can compare them with the host reference built
//! from the same commit. The board itself is an Xtensa ESP32: see README.md.
//!
//! The commands are [`COMMANDS`]. The target is chart-bench's [`NullTarget`]
//! (320x240 Rgb565, no frame buffer), so `draw=` checksums the draw calls and
//! `fnv=- lit=-` as on the board and on the host. The probe is [`NoProbe`],
//! so `cycles=- us=- stack=-`.
#![no_std]
#![no_main]

use chart_bench::{run_command, write_banner, NoProbe, NullTarget, Sink, M5STACK_CORE_BASIC};
use cortex_m_rt::entry;
use cortex_m_semihosting::{debug, hio};

/// What is run, in order. The image prints each command as a `CMD <command>`
/// line before running it, and check.sh runs the host reference for exactly
/// the commands it reads from those lines. Each `run` differs from the
/// standard set (line48, bar6, pie5r50); radius 54 is the profile's largest.
pub const COMMANDS: [&[u8]; 4] = [
    b"std",
    b"run kind=line n=200",
    b"run kind=bar n=9",
    b"run kind=pie n=11 radius=54",
];

/// Semihosting stdout.
struct Out(hio::HostStream);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        if self.0.write_all(bytes).is_err() {
            debug::exit(debug::EXIT_FAILURE);
        }
    }
}

#[entry]
fn main() -> ! {
    let Ok(stdout) = hio::hstdout() else {
        debug::exit(debug::EXIT_FAILURE);
        loop {
            core::hint::spin_loop();
        }
    };
    let mut out = Out(stdout);
    let mut panel = NullTarget;
    write_banner(M5STACK_CORE_BASIC.board, &mut out);
    for cmd in COMMANDS {
        out.write(b"CMD ");
        out.write(cmd);
        out.write(b"\n");
        run_command(cmd, &M5STACK_CORE_BASIC, &mut panel, &mut NoProbe, &mut out);
    }
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    if let Ok(mut err) = hio::hstderr() {
        let _ = err.write_all(b"PANIC\n");
    }
    debug::exit(debug::EXIT_FAILURE);
    loop {
        core::hint::spin_loop();
    }
}
