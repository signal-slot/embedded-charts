//! QEMU mps2-an385: semihosting. The emulated core is a Cortex-M3 that runs the
//! Cortex-M0 code of this image.

use core::fmt;
use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{
    debug,
    hio::{self, HostStream},
};

/// Semihosting stdout.
pub struct Out(HostStream);

impl Out {
    pub fn new() -> Self {
        match hio::hstdout() {
            Ok(stream) => Self(stream),
            Err(()) => exit(false),
        }
    }
}

impl fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.write_all(s.as_bytes()).map_err(|()| fmt::Error)
    }
}

/// Ends QEMU, with exit status 0 or 1.
pub fn exit(ok: bool) -> ! {
    debug::exit(if ok {
        debug::EXIT_SUCCESS
    } else {
        debug::EXIT_FAILURE
    });
    loop {
        cortex_m::asm::nop();
    }
}

#[entry]
fn main() -> ! {
    crate::start()
}

#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    panic!("HardFault {frame:?}")
}
