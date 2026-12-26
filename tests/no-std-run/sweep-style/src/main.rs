//! Prints the sweep on standard output (host) or on the emulator's console.
//! `check.sh` compares the lines. See README.md.
#![cfg_attr(target_os = "none", no_std, no_main)]

mod platform;

/// Runs the sweep. The platform's entry point calls this and then exits.
fn run() {
    sweep_style::run(&mut platform::Console::new());
}

#[cfg(not(target_os = "none"))]
fn main() {
    run();
}
