//! The scenarios as thumbv6m-none-eabi code for QEMU's mps2-an385, printing
//! through semihosting. It defines no global allocator, so it does not link if
//! anything in it needs one.
//!
//! The `selftest-*` features put a fault at the third scenario, for
//! selftest.sh.
#![no_std]
#![no_main]

use core::fmt::Write;
use cortex_m_rt::entry;
use cortex_m_semihosting::{debug, hio};
use no_backend_check::{begin, draw, end, report, Frame, SCENARIOS};

/// Ends QEMU with exit status 1.
fn fail() -> ! {
    debug::exit(debug::EXIT_FAILURE);
    loop {
        core::hint::spin_loop();
    }
}

#[entry]
fn main() -> ! {
    let Ok(mut out) = hio::hstdout() else { fail() };
    let mut frame = Frame::new();
    let mut count = 0;
    if begin(&mut out).is_err() {
        fail();
    }
    for (index, scenario) in SCENARIOS.iter().enumerate() {
        let faulty = index == 2;
        if faulty && cfg!(feature = "selftest-panic") {
            panic!("selftest");
        }
        if faulty && cfg!(feature = "selftest-hang") {
            loop {
                core::hint::spin_loop();
            }
        }
        if faulty && cfg!(feature = "selftest-missing") {
            continue;
        }
        let ok = draw(scenario, &mut frame);
        if faulty && cfg!(feature = "selftest-checksum") {
            frame.corrupt();
        }
        if report(&mut out, scenario.name, ok, &frame).is_err() {
            fail();
        }
        count += 1;
    }
    if end(&mut out, count).is_err() {
        fail();
    }
    debug::exit(debug::EXIT_SUCCESS);
    fail()
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    if let Ok(mut out) = hio::hstdout() {
        let _ = writeln!(out, "PANIC {info}");
    }
    fail()
}
