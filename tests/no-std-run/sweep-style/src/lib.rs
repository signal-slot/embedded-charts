//! Seeded sweep of the colours, themes, time providers, series iterators,
//! preset builders and text rendering of embedded-charts, without `std` or an
//! allocator. A host program and the emulated images call [`run`] and print the
//! same lines. See README.md.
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
type Case = fn(u32, &mut Rng, &mut Frame, &mut Sum) -> bool;

/// Cases that share a generator.
struct Family {
    name: &'static str,
    count: u32,
    /// Whether the cases draw, so that their lines give the lit pixels.
    draws: bool,
    case: Case,
}

// check.sh has its own copy of the names and counts, so that a family which is
// lost here is noticed.
const FAMILIES: &[Family] = &[
    family("palette", 48, true, cases::color::palette),
    family("interpolate", 96, false, cases::color::interpolate),
    family("hex", 64, false, cases::color::hex),
    // 512 colours each: together every Rgb565 colour once.
    family("contrast", 128, false, cases::color::contrast),
    family("theme", 80, true, cases::theme::theme),
    family("time_manual", 96, false, cases::time::manual),
    family("time_monotonic", 96, false, cases::time::monotonic),
    family("frame_timer", 64, false, cases::frames::timer),
    family("animated_frame", 48, true, cases::frames::animated),
    family("series_static", 64, false, cases::series::fixed),
    family("series_window", 64, false, cases::series::window),
    family("series_ring", 64, false, cases::series::ring),
    family("fluent_line", 96, true, cases::fluent::line),
    family("fluent_bar", 80, true, cases::fluent::bar),
    family("text", 112, true, cases::text::text),
];

const fn family(name: &'static str, count: u32, draws: bool, case: Case) -> Family {
    Family {
        name,
        count,
        draws,
        case,
    }
}

/// The family and number at which the `fault-*` features act; `fault-missing`
/// and `fault-lost` drop the whole family.
const FAULT_AT: (&str, u32) = ("theme", 7);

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
        let dropped = cfg!(any(feature = "fault-missing", feature = "fault-lost"));
        if dropped && family.name == FAULT_AT.0 {
            continue;
        }
        for number in 0..family.count {
            let faulty = (family.name, number) == FAULT_AT;
            // Written before the call, so that a panic or a hang shows its case.
            print(out, format_args!("{} {number:03} ", family.name));
            if cfg!(feature = "fault-panic") && faulty {
                panic!("deliberate fault");
            }
            if cfg!(feature = "fault-hang") && faulty {
                hang();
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

fn hang() {
    while core::hint::black_box(true) {
        core::hint::spin_loop();
    }
}

fn print(out: &mut dyn Write, text: core::fmt::Arguments<'_>) {
    out.write_fmt(text).expect("write to the console");
}

fn run_case(family: &Family, number: u32, frame: &mut Frame) -> (bool, u32) {
    let mut sum = Sum::new();
    frame.reset();
    let mut rng = Rng::new(family.name, number);
    let ok = (family.case)(number, &mut rng, frame, &mut sum);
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
