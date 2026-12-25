//! Runs the sweep: on the host, on QEMU's mps2-an385 and on QEMU's riscv32 virt.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg_attr(target_arch = "arm", path = "arm.rs")]
#[cfg_attr(target_arch = "riscv32", path = "riscv.rs")]
#[cfg(target_os = "none")]
mod machine;

/// Called by the start-up code of the machine.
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
