//! Prints one checksum for every 50 cases of each family. `check.sh` compares
//! the lines of the tree with and without the patches, on both processors. The
//! host program takes a factor for the number of cases.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[path = "../platform.rs"]
mod platform;

use core::{fmt::Write, sync::atomic::Ordering::Relaxed};
use late_cost_probe::{cases::FAMILIES, Frame, Sum, NEGATIVE_NANS};

const GROUP: usize = 50;

#[cfg(target_os = "none")]
fn run() {
    compare(1);
}

/// Runs `factor` times the cases of each family.
fn compare(factor: u32) {
    static mut FRAME: Frame = Frame::new();
    // SAFETY: `run` is called once, and there is one thread.
    let frame = unsafe { &mut *core::ptr::addr_of_mut!(FRAME) };
    let mut out = platform::Console::new();
    for (name, case, count) in FAMILIES {
        let count = count * factor;
        for first in (0..count).step_by(GROUP) {
            let mut sum = Sum::new();
            for seed in first..count.min(first + GROUP as u32) {
                case(seed, frame, &mut sum);
            }
            let signs = NEGATIVE_NANS.load(Relaxed);
            NEGATIVE_NANS.store(0, Relaxed);
            let _ = writeln!(out, "{name} {first:06} {:08x} signs={signs}", sum.0);
        }
    }
    let _ = writeln!(out, "DONE");
}

#[cfg(not(target_os = "none"))]
fn main() {
    let factor = std::env::args().nth(1).map(|arg| arg.parse());
    compare(factor.unwrap_or(Ok(1)).expect("a whole number"));
}
