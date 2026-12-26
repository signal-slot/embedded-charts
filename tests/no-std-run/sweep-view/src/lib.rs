//! Seeded sweep of the axes, grids, legends, dashboards and interaction of
//! embedded-charts, without `std` or an allocator. A host program and the
//! emulated images call [`run`] and print the same lines. See README.md.
#![cfg_attr(not(test), no_std)]

mod cases;
mod frame;
mod rng;

pub use frame::{Frame, Sum};
pub use rng::Rng;

use core::fmt::Write;
use embedded_charts::math::Math;

/// Draws and calculates one case. `false` if the library returned an error;
/// that is a result to compare like any other.
type Case = fn(&mut Rng, &mut Frame, &mut Sum) -> bool;

/// Cases that share a generator.
struct Family {
    name: &'static str,
    count: u32,
    /// Whether the cases draw, so that their lines give the lit pixels.
    draws: bool,
    case: Case,
}

const FAMILIES: &[Family] = &[
    family("axis_f32", 96, true, cases::axis::axis_f32),
    family("axis_i32", 48, true, cases::axis::axis_i32),
    family("ticks_log", 32, false, cases::axis::ticks_log),
    family("nice_range", 48, false, cases::axis::nice_range),
    family("grid", 80, true, cases::grid::grid),
    family("grid_axes", 48, true, cases::grid::grid_with_axes),
    family("legend", 96, true, cases::legend::legend),
    family("dashboard", 80, true, cases::dashboard::dashboard),
    family("cells", 48, false, cases::dashboard::cells),
    family("interact", 112, true, cases::interact::interact),
];

const fn family(name: &'static str, count: u32, draws: bool, case: Case) -> Family {
    Family {
        name,
        count,
        draws,
        case,
    }
}

/// The family and number at which the `fault-*` features act.
const FAULT_AT: (&str, u32) = ("legend", 7);

/// Runs every case and prints a line for each.
///
/// # Panics
///
/// If the console cannot be written.
pub fn run(out: &mut dyn Write) {
    // 16 KiB on the stack: the emulated machines have 4 MiB.
    let frame = &mut Frame::new();
    let mut cases = 0;
    print(out, format_args!("BACKEND {}\n", backend()));
    for family in FAMILIES {
        for number in 0..family.count {
            let faulty = (family.name, number) == FAULT_AT;
            if cfg!(feature = "fault-missing") && faulty {
                continue;
            }
            // Written before the call, so that a panic or a hang shows its case.
            print(out, format_args!("{} {number:03} ", family.name));
            if cfg!(feature = "fault-panic") && faulty {
                panic!("deliberate fault");
            }
            if cfg!(feature = "fault-hang") && faulty {
                loop {
                    core::hint::spin_loop();
                }
            }
            let (ok, mut sum) = run_case(family, number, frame);
            if cfg!(feature = "fault-sum") && faulty {
                sum ^= 1;
            }
            let result = if ok { "ok" } else { "err" };
            print(out, format_args!("{result} sum={sum:08x} lit="));
            if family.draws {
                print(out, format_args!("{}\n", frame.lit()));
            } else {
                print(out, format_args!("-\n"));
            }
            cases += 1;
        }
    }
    print(out, format_args!("END cases={cases}\n"));
}

fn print(out: &mut dyn Write, text: core::fmt::Arguments<'_>) {
    out.write_fmt(text).expect("write to the console");
}

fn run_case(family: &Family, number: u32, frame: &mut Frame) -> (bool, u32) {
    let mut sum = Sum::new();
    frame.reset();
    let ok = (family.case)(&mut Rng::new(family.name, number), frame, &mut sum);
    if family.draws {
        frame.add_to(&mut sum);
    }
    (ok, sum.value())
}

/// The library's active backend by its type, so that check.sh sees which one
/// was built.
fn backend() -> &'static str {
    fn type_name<T>(_: &T) -> &'static str {
        core::any::type_name::<T>()
    }
    let path = type_name(&Math::backend());
    path.rsplit("::").next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_case_gives_one_complete_line() {
        let mut text = String::new();
        run(&mut text);
        let cases: u32 = FAMILIES.iter().map(|f| f.count).sum();
        assert!(cases >= 200);
        assert_eq!(text.lines().count() as u32, cases + 2);
        assert!(text.ends_with(&format!("END cases={cases}\n")));
    }

    /// Cases that only see an empty frame or an error would compare nothing.
    #[test]
    fn most_cases_of_each_family_draw_something_or_succeed() {
        for family in FAMILIES {
            let mut useful = 0;
            for number in 0..family.count {
                let mut frame = Frame::new();
                let (ok, _) = run_case(family, number, &mut frame);
                useful += u32::from(ok && (!family.draws || frame.lit() > 0));
            }
            assert!(2 * useful > family.count, "{}: {useful}", family.name);
        }
    }
}
