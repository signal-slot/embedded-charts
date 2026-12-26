//! Runs the library's data and scale code and five charts and prints one line
//! per case. The same program is built for the host and for QEMU's mps2-an505
//! (Cortex-M33 with FPU, thumbv8m.main-none-eabihf); `check.sh` compares the
//! `CASE` lines of the two.
//!
//! ```text
//! CASE <name> ok=<0|1> n=<values in the checksum> sum=<FNV-1a, hex>
//! INFO <name> ...
//! DONE cases=<n> info=<n>
//! ```
//!
//! The image also prints an `FPU` line before and after these.
#![cfg_attr(target_os = "none", no_std, no_main)]

mod cases;
#[cfg(target_os = "none")]
mod image;
mod known;
mod sum;

use core::fmt::{self, Write};

// The build stops when a feature does not select the backend of its name.
#[cfg(feature = "floating-point")]
const _: fn() -> embedded_charts::math::FloatingPointBackend = embedded_charts::math::Math::backend;
#[cfg(feature = "libm-math")]
const _: fn() -> embedded_charts::math::LibmBackend = embedded_charts::math::Math::backend;
#[cfg(feature = "fixed-point")]
const _: fn() -> embedded_charts::math::FixedPointBackend = embedded_charts::math::Math::backend;
#[cfg(feature = "integer-math")]
const _: fn() -> embedded_charts::math::IntegerBackend = embedded_charts::math::Math::backend;
#[cfg(feature = "cordic-math")]
const _: fn() -> embedded_charts::math::CordicBackend = embedded_charts::math::Math::backend;

fn run(out: &mut impl Write) -> fmt::Result {
    for (i, (name, case)) in cases::CASES.iter().enumerate() {
        let mut sum = sum::Sum::new();
        let ok = case(&mut sum).is_some();
        let mut value = sum.value();
        // The deliberate failures of `check.sh selftest`, half way through.
        if i == cases::CASES.len() / 2 {
            if cfg!(feature = "selftest-change") {
                value ^= 1;
            }
            if cfg!(feature = "selftest-missing") {
                continue;
            }
            if cfg!(feature = "selftest-panic") {
                panic!("selftest");
            }
            while cfg!(feature = "selftest-hang") {
                core::hint::spin_loop();
            }
        }
        writeln!(
            out,
            "CASE {name} ok={} n={} sum={value:08x}",
            u8::from(ok),
            sum.count()
        )?;
    }
    known::write_all(out)?;
    writeln!(
        out,
        "DONE cases={} info={}",
        cases::CASES.len(),
        known::COUNT
    )
}

#[cfg(not(target_os = "none"))]
fn main() {
    let mut text = String::new();
    run(&mut text).expect("a line could not be written");
    print!("{text}");
}
