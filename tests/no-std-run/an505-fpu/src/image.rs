//! Entry point, output and fault handlers of the image.

use core::fmt::{self, Write};
use core::panic::PanicInfo;
use cortex_m::peripheral::{CPUID, FPU, SCB};
use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hio};

/// Semihosting stdout.
struct Out(hio::HostStream);

impl Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.write_all(s.as_bytes()).map_err(|()| fmt::Error)
    }
}

/// `FPU cpuid=<hex> mvfr0=<hex> cpacr=<hex> fpca=<0|1>`: whether the CPU has
/// an FPU (MVFR0 is not 0), whether it is enabled (CPACR bits 20 to 23) and
/// whether a floating-point instruction has run (CONTROL.FPCA).
fn write_fpu(out: &mut Out) -> fmt::Result {
    let fpca = cortex_m::register::control::read().fpca().is_active();
    // SAFETY: plain reads of registers without side effects.
    let (cpuid, mvfr0, cpacr) = unsafe {
        (
            (*CPUID::PTR).base.read(),
            (*FPU::PTR).mvfr[0].read(),
            (*SCB::PTR).cpacr.read(),
        )
    };
    writeln!(
        out,
        "FPU cpuid={cpuid:08x} mvfr0={mvfr0:08x} cpacr={cpacr:08x} fpca={}",
        u8::from(fpca)
    )
}

fn report(out: &mut Out) -> fmt::Result {
    write_fpu(out)?;
    crate::run(out)?;
    write_fpu(out)
}

#[entry]
fn main() -> ! {
    let Ok(stdout) = hio::hstdout() else {
        exit(debug::EXIT_FAILURE);
    };
    exit(if report(&mut Out(stdout)).is_ok() {
        debug::EXIT_SUCCESS
    } else {
        debug::EXIT_FAILURE
    })
}

/// Ends QEMU.
fn exit(status: debug::ExitStatus) -> ! {
    debug::exit(status);
    loop {
        core::hint::spin_loop();
    }
}

fn fail(message: fmt::Arguments) -> ! {
    if let Ok(err) = hio::hstderr() {
        let _ = Out(err).write_fmt(message);
    }
    exit(debug::EXIT_FAILURE)
}

/// Also takes the usage fault of a floating-point instruction with the FPU
/// off: usage faults are not enabled on their own and escalate.
#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    fail(format_args!("HARDFAULT pc={:08x}\n", frame.pc()))
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    fail(format_args!("PANIC {info}\n"))
}
