//! Runs the sweep of `sweep-charts`: on the host and on QEMU's mps2-an386.
#![cfg_attr(target_os = "none", no_std, no_main)]

/// Semihosting output, exit, entry point and `HardFault` handler, shared with
/// the Cortex-M3 image of `sweep-charts`. The entry point runs after the reset
/// handler of `cortex-m-rt`, which switches the FPU on in an `eabihf` image.
#[cfg(target_os = "none")]
#[path = "../../sweep-charts/src/arm.rs"]
mod machine;

/// Called by the entry point of the machine.
#[cfg(target_os = "none")]
fn sweep() -> ! {
    let mut out = machine::Out::new();
    let done = sweep_charts::run(&mut sweep_charts::Frame::new(), &mut out);
    machine::exit(done.is_ok())
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    use core::fmt::Write;
    // Starts with a newline: the output may have stopped inside a line.
    let mut out = machine::Out::new();
    let _ = write!(out, "\nPANIC {}", info.message());
    if let Some(at) = info.location() {
        let _ = write!(out, " at {at}");
    }
    let _ = out.write_str("\n");
    machine::exit(false)
}

#[cfg(not(target_os = "none"))]
fn main() {
    let mut out = String::new();
    sweep_charts::run(&mut sweep_charts::Frame::new(), &mut out).expect("String never fails");
    print!("{out}");
}
