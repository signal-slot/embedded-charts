//! Feeds extreme inputs to the charts, to the axis range and tick functions and
//! to the aggregation functions, and prints one line per case, so that the
//! output of an emulated image can be compared with that of the host.
//!
//! A line is `<name> <result> sum=<frame checksum> lit=<pixels> val=<checksum of
//! the values>`. The name is printed before the case runs, so that a hang or a
//! crash names its case. The first line names the maths backend, the last one
//! counts the cases.
#![no_std]
#![forbid(unsafe_code)]

mod charts;
mod data;
mod frame;
mod inputs;
mod ranges;
mod sum;

use core::fmt::{self, Write};
use embedded_charts::{error::ChartResult, heapless::String};
use frame::Frame;
use sum::Sum;

/// Cases that never end, see README.md. They are left out; the feature
/// `findings` runs them and nothing else.
const HANGING: &[&str] = &[
    #[cfg(not(any(feature = "fixed-point", feature = "integer-math")))]
    "ticks/log/nan..inf",
    #[cfg(not(any(feature = "fixed-point", feature = "integer-math")))]
    "ticks/log_minor/nan..inf",
    #[cfg(not(any(feature = "fixed-point", feature = "integer-math")))]
    "ticks/log2/nan..inf",
    "axis/left/view=i32_min",
    "axis/left/view=i32_max",
    "axis/left/view=i32_min_max",
    "axis/bottom/view=i32_max",
    "axis/bottom/view=i32_max_empty",
];

/// Runs cases one after the other.
struct Runner<'a, W> {
    out: &'a mut W,
    frame: Frame,
    count: u32,
}

impl<W: Write> Runner<'_, W> {
    /// Prints the name, runs the case with a black frame, prints its result.
    fn case(
        &mut self,
        name: fmt::Arguments,
        run: impl FnOnce(&mut Frame, &mut Sum) -> ChartResult<()>,
    ) -> fmt::Result {
        let mut text = String::<64>::new();
        write!(text, "{name}")?;
        if HANGING.contains(&text.as_str()) != cfg!(feature = "findings") {
            return Ok(());
        }
        // The second case carries the deliberate faults of the self-test.
        let faulty = self.count == 1;
        self.count += 1;
        if faulty && cfg!(feature = "fault-missing") {
            return Ok(());
        }
        write!(self.out, "{text} ")?;
        if faulty && cfg!(feature = "fault-panic") {
            panic!("deliberate fault");
        }
        if faulty && cfg!(feature = "fault-hang") {
            loop {
                core::hint::spin_loop();
            }
        }
        self.frame.reset();
        let mut sum = Sum::new();
        match run(&mut self.frame, &mut sum) {
            Ok(()) => write!(self.out, "ok")?,
            Err(e) => write!(self.out, "{e:?}")?,
        }
        let frame = self.frame.sum() ^ u32::from(faulty && cfg!(feature = "fault-checksum"));
        let lit = self.frame.lit();
        writeln!(self.out, " sum={frame:08x} lit={lit} val={:08x}", sum.get())
    }
}

/// Runs every case.
///
/// # Errors
///
/// Only those of `out`.
pub fn run(out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "BEGIN backend={}",
        core::any::type_name_of_val(&embedded_charts::math::Math::backend())
    )?;
    let mut runner = Runner {
        out,
        frame: Frame::new(),
        count: 0,
    };
    charts::run(&mut runner)?;
    ranges::run(&mut runner)?;
    data::run(&mut runner)?;
    let count = runner.count;
    writeln!(out, "END cases={count}")
}
