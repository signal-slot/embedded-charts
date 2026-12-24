//! Chart scenarios for a build of embedded-charts without a maths backend.
//!
//! The host program (`src/bin/host.rs`) and the emulated image
//! (`src/bin/image.rs`) run [`SCENARIOS`] and print
//!
//! ```text
//! BEGIN backend=fallback
//! RUN name=<name> ok=<0|1> sum=<8 hex> lit=<pixels that are not black>
//! END count=<RUN lines>
//! ```
#![no_std]

mod frame;
mod scenarios;

pub use frame::Frame;
pub use scenarios::{Scenario, SCENARIOS};

use core::fmt::{Result, Write};
use embedded_charts::math::{backends::FallbackBackend, Math};

// Compiles only when no maths backend feature is active: with one,
// `Math::backend` returns that backend's type.
const _: fn() -> FallbackBackend = Math::backend;

/// Prints the first line.
pub fn begin(out: &mut impl Write) -> Result {
    out.write_str("BEGIN backend=fallback\n")
}

/// Clears the frame, runs the scenario into it and returns whether it succeeded.
pub fn draw(scenario: &Scenario, frame: &mut Frame) -> bool {
    frame.clear();
    (scenario.draw)(frame)
}

/// Prints the line of one scenario.
pub fn report(out: &mut impl Write, name: &str, ok: bool, frame: &Frame) -> Result {
    writeln!(
        out,
        "RUN name={name} ok={} sum={:08x} lit={}",
        u8::from(ok),
        frame.sum(),
        frame.lit()
    )
}

/// Prints the last line.
pub fn end(out: &mut impl Write, count: usize) -> Result {
    writeln!(out, "END count={count}")
}
