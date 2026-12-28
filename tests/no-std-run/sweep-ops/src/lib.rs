//! Generated operation sequences on the stateful types of embedded-charts: the
//! same calls on the host and on emulated processors, one line per sequence.
//! See README.md.
#![no_std]

pub mod rng;
pub mod sum;
pub mod types;

use core::fmt::{self, Debug, Write};
use embedded_charts::math::Math;
use rng::Rng;
use sum::Sum;

/// Sequences of each type.
pub const SEQUENCES: u32 = 120;

/// A stateful object with its operations, which are plain data.
pub trait Subject {
    type Op: Copy + Debug;

    /// The next operation of the sequence.
    fn next_op(&self, rng: &mut Rng) -> Self::Op;
    /// Does the operation and adds what it returns.
    fn apply(&mut self, op: Self::Op, sum: &mut Sum);
    /// Adds everything that can be read from the object.
    fn state(&mut self, sum: &mut Sum);
}

/// Where the lines go.
pub trait Console: Write {
    /// Sends what is written so far, so that it is seen if nothing follows.
    fn flush(&mut self) -> fmt::Result;
}

/// One stateful type of the library.
pub struct Type {
    pub name: &'static str,
    /// Runs one sequence and returns its number of operations.
    pub run: fn(&mut Rng, &mut Sum, Fault) -> u32,
}

/// What the `fault-*` features do to a sequence.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    None,
    Value,
    Panic,
    Hang,
}

/// The sequence and the operation at which the `fault-*` features act.
const FAULT_AT: (&str, u32) = ("viewport", 7);
const FAULT_OP: u32 = 30;
/// The type that `fault-type` leaves out.
const LOST_TYPE: &str = "manager";

/// Runs one sequence: after each operation the whole state is added.
pub fn drive(mut subject: impl Subject, rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    let length = rng.length();
    subject.state(sum);
    // Operations that do nothing on the host and on the target give equal
    // checksums, so this is checked apart.
    let start = state_of(&mut subject);
    let mut changed = false;
    for index in 0..length {
        let op = subject.next_op(rng);
        sum.operation(index, &op);
        subject.apply(op, sum);
        if index == FAULT_OP {
            match fault {
                Fault::None => {}
                Fault::Value => sum.flip = true,
                Fault::Panic => panic!("deliberate fault"),
                Fault::Hang => loop {
                    core::hint::spin_loop();
                },
            }
        }
        subject.state(sum);
        changed = changed || state_of(&mut subject) != start;
    }
    assert!(changed, "no operation changed the object");
    length
}

/// A checksum of the state alone.
fn state_of(subject: &mut impl Subject) -> u64 {
    let mut sum = Sum::new(None);
    subject.state(&mut sum);
    sum.value()
}

/// Runs all sequences and prints
///
/// ```text
/// BACKEND LibmBackend
/// CASE ring 7 seed=0123456789abcdef ops=133 sum=0123456789abcdef
/// END cases=1
/// ```
///
/// If the crate was built with `SWEEP_TRACE="ring 7"` in the environment, only
/// that sequence runs, and every operation and value is printed.
pub fn run(out: &mut dyn Console) -> fmt::Result {
    writeln!(out, "BACKEND {}", type_name(&Math::backend()))?;
    let mut cases = 0;
    if let Some((name, number)) = traced() {
        for subject in types::ALL.iter().filter(|t| t.name == name) {
            run_case(subject, number, true, out)?;
            cases += 1;
        }
        return writeln!(out, "END cases={cases}");
    }
    for subject in types::ALL {
        if cfg!(feature = "fault-type") && subject.name == LOST_TYPE {
            continue;
        }
        for number in 0..SEQUENCES {
            if cfg!(feature = "fault-missing") && (subject.name, number) == FAULT_AT {
                continue;
            }
            run_case(subject, number, false, out)?;
            cases += 1;
        }
    }
    writeln!(out, "END cases={cases}")
}

fn run_case(subject: &Type, number: u32, trace: bool, out: &mut dyn Console) -> fmt::Result {
    let fault = if (subject.name, number) != FAULT_AT {
        Fault::None
    } else if cfg!(feature = "fault-value") {
        Fault::Value
    } else if cfg!(feature = "fault-panic") {
        Fault::Panic
    } else if cfg!(feature = "fault-hang") {
        Fault::Hang
    } else {
        Fault::None
    };
    let mut rng = Rng::new(subject.name, number);
    let seed = rng.seed();
    // Before the sequence runs, so that a panic or a hang shows which it is.
    write!(out, "CASE {} {number} seed={seed:016x} ", subject.name)?;
    if trace {
        writeln!(out, "values={:?}", rng.values())?;
    }
    out.flush()?;
    let (ops, sum) = {
        let mut sum = Sum::new(if trace {
            Some(out as &mut dyn Write)
        } else {
            None
        });
        let ops = (subject.run)(&mut rng, &mut sum, fault);
        (ops, sum.value())
    };
    writeln!(out, "ops={ops} sum={sum:016x}")
}

/// The sequence to trace, from the environment of the build.
fn traced() -> Option<(&'static str, u32)> {
    let (name, number) = option_env!("SWEEP_TRACE")?.split_once(' ')?;
    Some((name, number.parse().ok()?))
}

/// The active backend by its type, so that check.sh sees which one was built.
fn type_name<T>(_: &T) -> &'static str {
    let path = core::any::type_name::<T>();
    path.rsplit("::").next().unwrap_or(path)
}
