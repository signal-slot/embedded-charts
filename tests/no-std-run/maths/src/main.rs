//! Calls embedded-charts' maths functions over fixed inputs and prints one
//! checksum of the result bits per function and input group.
//!
//! The same program runs on the host, as thumbv6m-none-eabi code on QEMU's
//! mps2-an385 and as riscv32imac-unknown-none-elf code on QEMU's riscv32 virt
//! machine; `check.sh` compares the lines. See README.md.
#![cfg_attr(target_os = "none", no_std, no_main)]

mod inputs;
mod platform;
mod probe;
mod report;

/// Runs every probe. The platform's entry point calls this and then exits.
fn run() {
    let mut report = report::Report::new(platform::Console::new());
    probe::conversions(&mut report);
    probe::math(&mut report);
    probe::interpolation(&mut report);
    report.finish();
}

#[cfg(not(target_os = "none"))]
fn main() {
    run();
}
