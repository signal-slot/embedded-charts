//! Draws generated charts at unusual places and prints one line per case, so
//! that the output of an emulated image can be compared with that of the host.
//!
//! A line is `<chart type> <case> <place> <adapter> <result> sum=<frame checksum>
//! lit=<pixels>`; the result is `ok` or the library's error. The first line
//! names the seed and the maths backend, the last one counts the cases.
#![no_std]
#![forbid(unsafe_code)]

mod cases;
mod frame;
mod place;
#[cfg(not(target_os = "none"))]
pub mod properties;
mod rng;

pub use cases::FAMILIES;
pub use frame::Frame;
pub use place::{Adapter, Place, Placement};

use core::fmt::{self, Write};

/// A decimal number from the environment of the build, or the default.
const fn setting(value: Option<&str>, default: u32) -> u32 {
    let Some(text) = value else { return default };
    match u32::from_str_radix(text, 10) {
        Ok(v) => v,
        Err(_) => panic!("SWEEP_SEED and SWEEP_CASES must be decimal numbers"),
    }
}

/// The seed (`SWEEP_SEED` at build time).
pub const SEED: u32 = setting(option_env!("SWEEP_SEED"), 595);
/// Cases per chart type (`SWEEP_CASES` at build time).
pub const CASES: u32 = setting(option_env!("SWEEP_CASES"), 40);

/// The type of the maths backend that the library uses.
#[must_use]
pub fn backend() -> &'static str {
    let path = core::any::type_name_of_val(&embedded_charts::math::Math::backend());
    path.rsplit("::").next().unwrap_or(path)
}

/// Draws one case into a cleared frame and writes its line.
fn run_case(family: u32, case: u32, frame: &mut Frame, out: &mut impl Write) -> fmt::Result {
    let placement = Placement::new(family, case);
    frame.reset();
    write!(
        out,
        "{} {case} {:?} {} ",
        FAMILIES[family as usize],
        placement.place,
        placement.adapter.name()
    )?;
    match placement.draw(family, case, frame) {
        Ok(()) => write!(out, "ok")?,
        Err(e) => write!(out, "{e:?}")?,
    }
    let sum = frame.sum() ^ u32::from(cfg!(feature = "fault-checksum") && (family, case) == (0, 1));
    writeln!(out, " sum={sum:08x} lit={}", frame.lit())
}

/// Runs every case.
///
/// # Errors
///
/// Only those of `out`.
pub fn run(frame: &mut Frame, out: &mut impl Write) -> fmt::Result {
    writeln!(out, "BEGIN seed={SEED} backend={}", backend())?;
    let mut count = 0;
    for family in 0..FAMILIES.len() as u32 {
        for case in 0..CASES {
            if (family, case) == (0, 1) {
                if cfg!(feature = "fault-missing") {
                    continue;
                }
                if cfg!(feature = "fault-panic") {
                    panic!("deliberate fault");
                }
                while cfg!(feature = "fault-hang") {
                    core::hint::spin_loop();
                }
            }
            run_case(family, case, frame, out)?;
            count += 1;
        }
    }
    writeln!(out, "END cases={count}")
}
