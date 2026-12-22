//! The checksums the kernel scenarios (`k_sqrt`, `k_sin`, `k_cos`, `k_line`,
//! `k_rect`) of the board firmwares should print, computed on the host from
//! the firmware sources, and a comparison with a board log, which also
//! compares the chart scenarios (`line`, `bar`, `pie`). See README.md.

mod charts;
mod check;
#[allow(dead_code, clippy::all)]
mod frdm;
mod m5;
#[allow(dead_code, clippy::all)]
mod platform;

// What the firmware code calls `crate::data`, `crate::Out`, `crate::Panel`.
use m5::{Out, Panel};
mod data {
    pub use embedded_charts::data::Point2D;
}

use std::process::ExitCode;

const USAGE: &str =
    "usage: kernel-reference <frdm-mcxa153|m5stack-core-basic> [check [--partial] <logfile>]";

const HELP: &str = "
Without check, prints the RUN line each kernel scenario should print.

check compares the RUN scn=... lines of a saved log, kernels and charts, and
also reports:
  FAULT    an ERR, PANIC or HARDFAULT line, a NUL byte after READY, or a
           banner with another backend than floating-point
  BADRUN   a RUN line with neither scn= nor board=
  BLOCK    a block without END n=, with another number of RUN lines or a gap
           in i=, or a damaged END line
  MISSING  a scenario or variant of the board that the log does not contain

  --partial  MISSING lines are still printed but do not fail the check

Exit status:
  0  at least one line matches and nothing is wrong
  1  a DIFF, NOREF, FAULT, BADRUN or BLOCK, a MISSING without --partial, or
     no line matches
  2  wrong usage, or the log cannot be read";

#[derive(Clone, Copy)]
pub enum Board {
    Frdm,
    M5,
}

impl Board {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "frdm-mcxa153" => Some(Board::Frdm),
            "m5stack-core-basic" => Some(Board::M5),
            _ => None,
        }
    }

    /// The expected `RUN` lines, with `-` for what only a board can measure.
    fn expected(self) -> String {
        let lines = match self {
            Board::Frdm => frdm::lines(),
            Board::M5 => m5::lines(),
        };
        // The stand-in counters all read 0.
        lines
            .replace(" cycles=0 ", " cycles=- ")
            .replace(" stack=0 ", " stack=- ")
            .replace(" us=0 ", " us=- ")
    }
}

fn usage(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    let word = |i: usize| args.get(i).and_then(|a| a.to_str());
    if args.len() == 1 && matches!(word(0), Some("--help" | "-h")) {
        println!("{USAGE}\n{HELP}");
        return ExitCode::SUCCESS;
    }
    let Some(board) = word(0).and_then(Board::parse) else {
        return usage(USAGE);
    };
    if args.len() == 1 {
        print!("{}", board.expected());
        return ExitCode::SUCCESS;
    }
    if word(1) != Some("check") {
        return usage(USAGE);
    }
    args.drain(..2);
    let before = args.len();
    args.retain(|a| a != "--partial");
    let partial = args.len() < before;
    let [path] = args.as_slice() else {
        return usage(USAGE);
    };
    match std::fs::read(path) {
        // Serial boot noise need not be UTF-8.
        Ok(log) => {
            let log = String::from_utf8_lossy(&log);
            if check::check(board, &board.expected(), &log, partial) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => usage(&format!("cannot read {}: {e}", path.to_string_lossy())),
    }
}
