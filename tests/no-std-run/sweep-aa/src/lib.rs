//! Draws generated gradient and pattern fills and, with the floating-point
//! backend, anti-aliased marks and charts. Prints one line per case, so that the
//! output of an emulated image can be compared with that of the host.
//!
//! A line is `<family> <case> <result> sum=<frame checksum> lit=<pixels>`; the
//! result is `ok` or the library's error. The first line names the seed and the
//! maths backend, the last one counts the cases of both groups.
#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "floating-point")]
mod aa;
mod cases;
mod frame;
mod rng;

pub use cases::{Draw, FILLS};
pub use frame::Frame;
pub use rng::Rng;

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
/// Cases per family (`SWEEP_CASES` at build time).
pub const CASES: u32 = setting(option_env!("SWEEP_CASES"), 40);

/// The anti-aliased families. The library's `anti-aliasing` feature forces the
/// floating-point backend, so the others have none.
#[cfg(feature = "floating-point")]
pub const MARKS: &[(&str, Draw)] = &aa::MARKS;
/// The anti-aliased families: none with this backend.
#[cfg(not(feature = "floating-point"))]
pub const MARKS: &[(&str, Draw)] = &[];

/// Every family with its number, which is part of the seed. The fills come
/// first, so that they are the same cases with every backend.
fn families() -> impl Iterator<Item = (u32, (&'static str, Draw))> {
    (0..).zip(FILLS.iter().chain(MARKS).copied())
}

/// Draws one case into a cleared frame and writes its line.
fn run_case(
    name: &str,
    draw: Draw,
    (family, case): (u32, u32),
    frame: &mut Frame,
    out: &mut impl Write,
) -> fmt::Result {
    frame.reset();
    write!(out, "{name} {case} ")?;
    match draw(&mut Rng::new(SEED, family, case), frame) {
        Ok(()) => write!(out, "ok")?,
        Err(e) => write!(out, "{e:?}")?,
    }
    if cfg!(feature = "fault-checksum") && (family, case) == (0, 1) {
        frame.disturb();
    }
    writeln!(out, " sum={:08x} lit={}", frame.sum(), frame.lit())
}

/// Runs every case.
///
/// # Errors
///
/// Only those of `out`.
pub fn run(frame: &mut Frame, out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "BEGIN seed={SEED} backend={}",
        core::any::type_name_of_val(&embedded_charts::math::Math::backend())
    )?;
    let (mut fills, mut marks) = (0, 0);
    for (family, (name, draw)) in families() {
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
            run_case(name, draw, (family, case), frame, out)?;
            if (family as usize) < FILLS.len() {
                fills += 1;
            } else {
                marks += 1;
            }
        }
    }
    writeln!(out, "END fills={fills} anti-aliased={marks}")
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::{families, Frame, Rng, CASES, SEED};
    use std::collections::BTreeSet;

    /// The sweep is only worth something if most cases draw a picture of their own.
    #[test]
    fn most_cases_draw_different_pictures() {
        let mut frame = Frame::new();
        for (family, (name, draw)) in families() {
            let mut sums = BTreeSet::new();
            for case in 0..CASES {
                frame.reset();
                let result = draw(&mut Rng::new(SEED, family, case), &mut frame);
                if result.is_ok() && frame.lit() > 0 {
                    sums.insert(frame.sum());
                }
            }
            assert!(
                sums.len() * 10 >= CASES as usize * 8,
                "{name}: only {} pictures in {CASES} cases",
                sums.len()
            );
        }
    }
}
