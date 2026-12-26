//! Runs the cases: on the host, on QEMU's mps2-an385 and on QEMU's riscv32 virt.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg_attr(target_arch = "arm", path = "arm.rs")]
#[cfg_attr(target_arch = "riscv32", path = "riscv.rs")]
#[cfg_attr(not(target_os = "none"), path = "host.rs")]
mod machine;

/// Called by the start-up code of the machine.
fn start() -> ! {
    let done = extreme_inputs::run(&mut machine::Out::new());
    machine::exit(done.is_ok())
}

#[cfg(not(target_os = "none"))]
fn main() {
    start()
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    use core::fmt::Write;
    // Starts with a newline: the output stopped behind the name of a case.
    let mut out = machine::Out::new();
    let _ = write!(out, "\nPANIC {}", info.message());
    if let Some(at) = info.location() {
        let _ = write!(out, " at {at}");
    }
    let _ = out.write_str("\n");
    machine::exit(false)
}
