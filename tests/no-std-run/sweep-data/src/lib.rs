//! Seeded sweep of the data code of embedded-charts: the same calls on the host
//! and on emulated processors, one checksum line per case. See README.md.
#![no_std]

mod families;
mod input;
mod sum;

use core::fmt::{self, Write};
use embedded_charts::error::ChartResult;
use embedded_charts::math::Math;
use input::Input;
use sum::Sum;

/// One kind of library call. `run` adds everything it gets back to the sum;
/// an error that ends the case is its result.
pub struct Family {
    pub name: &'static str,
    pub cases: u32,
    pub run: fn(&mut Input, &mut Sum) -> ChartResult<()>,
}

/// The case at which the `fault-*` features act.
const FAULT_AT: (&str, u32) = ("lttb", 7);

/// Runs all cases and prints
///
/// ```text
/// BACKEND LibmBackend
/// CASE lttb 7 ok 0123456789abcdef
/// END cases=1
/// ```
pub fn run(out: &mut dyn Write) -> fmt::Result {
    writeln!(out, "BACKEND {}", type_name(&Math::backend()))?;
    let mut lines = 0;
    for family in families::ALL {
        for case in 0..family.cases {
            if run_case(family, case, out)? {
                lines += 1;
            }
        }
    }
    writeln!(out, "END cases={lines}")
}

fn run_case(family: &Family, case: u32, out: &mut dyn Write) -> Result<bool, fmt::Error> {
    let faulty = (family.name, case) == FAULT_AT;
    if cfg!(feature = "fault-missing") && faulty {
        return Ok(false);
    }
    if cfg!(feature = "fault-panic") && faulty {
        panic!("deliberate fault");
    }
    if cfg!(feature = "fault-hang") && faulty {
        loop {
            core::hint::spin_loop();
        }
    }
    let mut input = Input::new(family.name, case);
    if cfg!(feature = "trace") {
        writeln!(out, "TRACE {} {case} {:?}", family.name, input.range)?;
    }
    let mut sum = Sum::new(out);
    let result = (family.run)(&mut input, &mut sum);
    let value = sum.value() ^ u64::from(cfg!(feature = "fault-sum") && faulty);
    write!(out, "CASE {} {case} ", family.name)?;
    match result {
        Ok(()) => write!(out, "ok")?,
        Err(e) => write!(out, "{e:?}")?,
    }
    writeln!(out, " {value:016x}")?;
    Ok(true)
}

/// The active backend by its type, so that check.sh sees which one was built.
fn type_name<T>(_: &T) -> &'static str {
    let path = core::any::type_name::<T>();
    path.rsplit("::").next().unwrap_or(path)
}
