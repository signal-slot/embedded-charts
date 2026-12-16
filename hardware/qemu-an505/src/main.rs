//! Runs the FRDM-MCXA153 profile's commands on QEMU's mps2-an505
//! (Cortex-M33, thumbv8m.main-none-eabi, soft-float like the board) and
//! prints the lines through semihosting, so `check.sh` can compare them with
//! the host reference built from the same commit.
//!
//! The commands are [`COMMANDS`]; the target is chart-bench's 128x64
//! [`FrameBuffer`] (the board's frame) and the probe is [`NoProbe`], so
//! `cycles=- us=- stack=-` as on the host.
#![no_std]
#![no_main]

use chart_bench::{run_command, write_banner, FrameBuffer, NoProbe, Sink, FRDM_MCXA153};
use cortex_m_rt::entry;
use cortex_m_semihosting::{debug, hio};

/// What is run, in order. The only copy of the list: the image prints each
/// command as a `CMD <command>` line before running it, and check.sh runs the
/// host reference for exactly the commands it reads from those lines.
pub const COMMANDS: [&[u8]; 2] = [b"std", b"run kind=pie n=7 radius=20"];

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
    let mut fb = FrameBuffer::new();
    write_banner(FRDM_MCXA153.board, &mut out);
    for cmd in COMMANDS {
        out.write(b"CMD ");
        out.write(cmd);
        out.write(b"\n");
        run_command(cmd, &FRDM_MCXA153, &mut fb, &mut NoProbe, &mut out);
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
    loop {}
}
