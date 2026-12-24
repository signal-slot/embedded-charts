//! Entry point, output and fault reports of the emulated image.
use core::fmt::Write;
use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hprintln};

struct Semihosting;

impl Write for Semihosting {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        cortex_m_semihosting::hio::hstdout()
            .map_err(|_| core::fmt::Error)?
            .write_str(s)
    }
}

#[entry]
fn main() -> ! {
    let frame = cortex_m::singleton!(: [u16; draw_fail::PIXELS] = [0; draw_fail::PIXELS]);
    let ok = frame.is_some_and(|f| draw_fail::run(f, &mut Semihosting).is_ok());
    debug::exit(if ok {
        debug::EXIT_SUCCESS
    } else {
        debug::EXIT_FAILURE
    });
    loop {
        cortex_m::asm::wfi();
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    hprintln!("PANIC {}", info);
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::wfi();
    }
}

#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    hprintln!("HARDFAULT {:?}", frame);
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::wfi();
    }
}
