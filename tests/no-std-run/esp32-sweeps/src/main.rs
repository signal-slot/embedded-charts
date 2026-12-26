//! Runs a seeded sweep on an ESP32 and prints its lines on UART0, so that
//! `check.sh` can compare them with the sweep's own host program.
//!
//! The line `IMAGE` ends the boot output and `DONE` ends the sweep. A panic,
//! including a CPU exception (esp-hal panics on one), prints a line that starts
//! with `PANIC`. The image never ends: `check.sh` stops QEMU.
#![no_std]
#![no_main]

use core::fmt::{self, Write};
use esp_hal::main;
use esp_println::Printer;

esp_bootloader_esp_idf::esp_app_desc!();

#[cfg(not(any(feature = "charts", feature = "aa", feature = "data", feature = "view")))]
compile_error!("enable a sweep: charts, aa, data or view");

struct Uart0;

impl Write for Uart0 {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        Printer::write_bytes(s.as_bytes());
        Ok(())
    }
}

fn halt() -> ! {
    loop {
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // The newline ends a line that the panic may have cut off.
    let _ = writeln!(Uart0, "\nPANIC {info}");
    halt()
}

fn sweep(out: &mut Uart0) -> fmt::Result {
    out.write_str("\nIMAGE\n")?;
    #[cfg(feature = "charts")]
    sweep_charts::run(&mut sweep_charts::Frame::new(), out)?;
    #[cfg(feature = "aa")]
    sweep_aa::run(&mut sweep_aa::Frame::new(), out)?;
    #[cfg(feature = "data")]
    sweep_data::run(out)?;
    #[cfg(feature = "view")]
    sweep_view::run(out);
    out.write_str("DONE\n")
}

#[main]
fn main() -> ! {
    let _peripherals = esp_hal::init(esp_hal::Config::default());
    sweep(&mut Uart0).expect("UART0 never fails");
    halt()
}
