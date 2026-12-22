//! The checksums the kernel scenarios (`k_sqrt`, `k_sin`, `k_cos`, `k_line`,
//! `k_rect`) of the board firmwares should print, computed on the host from
//! the firmware sources, and a comparison with a board log. See README.md.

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

const USAGE: &str = "usage: kernel-reference <frdm-mcxa153|m5stack-core-basic> [check <logfile>]";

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
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let word = |i: usize| args.get(i).and_then(|a| a.to_str());
    let Some(board) = word(0).and_then(Board::parse) else {
        return usage(USAGE);
    };
    match args.len() {
        1 => {
            print!("{}", board.expected());
            ExitCode::SUCCESS
        }
        3 if word(1) == Some("check") => match std::fs::read(&args[2]) {
            // Serial boot noise need not be UTF-8.
            Ok(log) => {
                let log = String::from_utf8_lossy(&log);
                if check::check(board, &board.expected(), &log) {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(e) => usage(&format!("cannot read {}: {e}", args[2].to_string_lossy())),
        },
        _ => usage(USAGE),
    }
}
