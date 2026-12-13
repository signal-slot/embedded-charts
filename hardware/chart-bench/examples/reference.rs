//! Host reference: prints what a board prints, rendered on the host.
//!
//! ```text
//! cargo run -q --manifest-path hardware/chart-bench/Cargo.toml --example reference \
//!     -- <frdm-mcxa153|m5stack-core-basic> [command...]
//! ```
//!
//! Without a command it runs `std`. The output is `READY`, then the command's
//! lines, ending with `END`, exactly as the board prints them except that the
//! no-op probe leaves `cycles=- us=- stack=-`. The math backend is chosen by
//! the features of chart-bench (default `floating-point`).

use chart_bench::{
    run_command, write_banner, FrameBuffer, NoProbe, NullTarget, Sink, FRDM_MCXA153,
    M5STACK_CORE_BASIC,
};

struct Buf(Vec<u8>);

impl Sink for Buf {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// The boards this reference knows.
pub const BOARDS: [&str; 2] = ["frdm-mcxa153", "m5stack-core-basic"];

/// `READY` line plus the output of `command` on `board`, or `None` for an
/// unknown board.
pub fn reference(board: &str, command: &str) -> Option<String> {
    let mut out = Buf(Vec::new());
    write_banner(board, &mut out);
    match board {
        "frdm-mcxa153" => run_command(
            command.as_bytes(),
            &FRDM_MCXA153,
            &mut FrameBuffer::new(),
            &mut NoProbe,
            &mut out,
        ),
        "m5stack-core-basic" => run_command(
            command.as_bytes(),
            &M5STACK_CORE_BASIC,
            &mut NullTarget,
            &mut NoProbe,
            &mut out,
        ),
        _ => return None,
    }
    Some(String::from_utf8(out.0).expect("output is ASCII"))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let board = args.next().unwrap_or_default();
    let command = args.collect::<Vec<_>>().join(" ");
    let command = if command.is_empty() { "std" } else { &command };
    match reference(&board, command) {
        Some(text) => print!("{text}"),
        None => {
            eprintln!("usage: reference <{}> [command...]", BOARDS.join("|"));
            std::process::exit(2);
        }
    }
}
