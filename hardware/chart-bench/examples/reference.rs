//! Host reference: prints the lines a board prints for a command, rendered
//! on the host from the same commit, so a board run is checked by comparing
//! lines instead of looking at a photo.
//!
//! ```text
//! cargo run -q --manifest-path hardware/chart-bench/Cargo.toml --example reference -- <frdm-mcxa153|m5stack-core-basic> [command...]
//! ```
//!
//! Without a command it runs `std`. The output starts with the boot banner
//! `READY board=<board> backend=<BACKEND>`, then the command's lines up to
//! `END`, exactly as the board writes them. The target is the board's frame
//! type (the 128x64 [`FrameBuffer`] for the FRDM-MCXA153, a [`NullTarget`]
//! standing in for the Core Basic panel, which `run_command` wraps in the
//! same draw-stream checksum as the board), and the probe is [`NoProbe`], so
//! `cycles=- us=- stack=-`. The math backend is this crate's features
//! (default `floating-point`; for another one:
//! `--no-default-features --features libm-math`).
//!
//! The board's `name kind n radius ok draw fnv lit` must match the host's
//! field for field when both are built from the same commit and backend.

use chart_bench::{
    handle_byte, write_banner, FrameBuffer, LineBuffer, NoProbe, NullTarget, Sink, FRDM_MCXA153,
    M5STACK_CORE_BASIC,
};

/// The boards the reference renders for.
pub const BOARDS: [&str; 2] = ["frdm-mcxa153", "m5stack-core-basic"];

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// What `board` prints after boot for `command` (`std` when empty): the
/// READY banner, then the command's lines, each ending in LF. The command is
/// fed byte by byte through the firmware's input loop (`handle_byte`), with a
/// terminating LF, so over-long lines and blank commands behave as on the
/// board. `None` for an unknown board.
pub fn render(board: &str, command: &str) -> Option<String> {
    let command = if command.trim().is_empty() {
        "std"
    } else {
        command
    };
    let mut out = Out(Vec::new());
    let mut buf = LineBuffer::new();
    match board {
        "frdm-mcxa153" => {
            let mut fb = FrameBuffer::new();
            write_banner(FRDM_MCXA153.board, &mut out);
            for &b in command.as_bytes().iter().chain(b"\n") {
                handle_byte(&mut buf, b, &FRDM_MCXA153, &mut fb, &mut NoProbe, &mut out);
            }
        }
        "m5stack-core-basic" => {
            let mut panel = NullTarget;
            write_banner(M5STACK_CORE_BASIC.board, &mut out);
            for &b in command.as_bytes().iter().chain(b"\n") {
                handle_byte(
                    &mut buf,
                    b,
                    &M5STACK_CORE_BASIC,
                    &mut panel,
                    &mut NoProbe,
                    &mut out,
                );
            }
        }
        _ => return None,
    }
    Some(String::from_utf8_lossy(&out.0).into_owned())
}

fn main() {
    let mut args = std::env::args().skip(1);
    let board = args.next().unwrap_or_default();
    let command = args.collect::<Vec<_>>().join(" ");
    match render(&board, &command) {
        Some(text) => print!("{text}"),
        None => {
            eprintln!(
                "usage: reference <{}> [command...]   (default command: std)",
                BOARDS.join("|")
            );
            std::process::exit(2);
        }
    }
}
