//! Runs every scenario of `no-std-run` on an ESP32 and prints the lines on
//! UART0, so that `check.sh` can compare them with the host program built from
//! the same source tree.
//!
//! The scenarios come from the library's registry; none is named here. A panic,
//! including a CPU exception (esp-hal panics on one), prints a line that
//! contains `PANIC`. The image never ends: `check.sh` stops QEMU.
#![no_std]
#![no_main]

use esp_hal::main;
use esp_println::{println, Printer};
use no_std_run::{FrameBuffer, Sink};

esp_bootloader_esp_idf::esp_app_desc!();

#[cfg(feature = "selftest-build")]
compile_error!("selftest-build: this build is meant to fail");

/// UART0.
struct Uart0;

impl Sink for Uart0 {
    fn write(&mut self, bytes: &[u8]) {
        Printer::write_bytes(bytes);
    }
}

/// Does nothing, for good.
fn halt() -> ! {
    loop {
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // The newline ends a line that the panic may have cut off.
    println!("\nPANIC {}", info);
    halt()
}

#[main]
fn main() -> ! {
    let _peripherals = esp_hal::init(esp_hal::Config::default());
    // 16 KiB on the main stack.
    let mut fb = FrameBuffer::new();
    run(&mut fb, &mut Uart0);
    halt()
}

#[cfg(not(any(
    feature = "selftest-panic",
    feature = "selftest-hang",
    feature = "selftest-checksum",
    feature = "selftest-missing",
    feature = "selftest-empty"
)))]
use no_std_run::run_all as run;

#[cfg(any(
    feature = "selftest-panic",
    feature = "selftest-hang",
    feature = "selftest-checksum",
    feature = "selftest-missing",
    feature = "selftest-empty"
))]
use selftest::run;

/// The faulty images of `selftest.sh`.
#[cfg(any(
    feature = "selftest-panic",
    feature = "selftest-hang",
    feature = "selftest-checksum",
    feature = "selftest-missing",
    feature = "selftest-empty"
))]
mod selftest {
    use no_std_run::{all_scenarios, run_scenarios, FrameBuffer, Sink};

    /// Runs the first scenario, then one that panics or never returns.
    #[cfg(any(feature = "selftest-panic", feature = "selftest-hang"))]
    pub fn run<S: Sink>(fb: &mut FrameBuffer, sink: &mut S) {
        use no_std_run::{DataSum, Scenario};

        #[cfg(feature = "selftest-panic")]
        fn fault(_: &mut DataSum) -> bool {
            let values = [true; 4];
            values[core::hint::black_box(4)]
        }
        #[cfg(not(feature = "selftest-panic"))]
        fn fault(_: &mut DataSum) -> bool {
            crate::halt()
        }

        static BAD: Scenario = Scenario::data("selftest_fault", fault);
        run_scenarios(all_scenarios().take(1).chain([&BAD]), fb, sink);
    }

    /// Leaves out the first scenario.
    #[cfg(feature = "selftest-missing")]
    pub fn run<S: Sink>(fb: &mut FrameBuffer, sink: &mut S) {
        run_scenarios(all_scenarios().skip(1), fb, sink);
    }

    /// Adds a scenario that leaves the frame black.
    #[cfg(feature = "selftest-empty")]
    pub fn run<S: Sink>(fb: &mut FrameBuffer, sink: &mut S) {
        use no_std_run::Scenario;

        static EMPTY: Scenario = Scenario::draw("selftest_empty", |_| true);
        run_scenarios(all_scenarios().chain([&EMPTY]), fb, sink);
    }

    /// Changes the first digit of the first checksum.
    #[cfg(feature = "selftest-checksum")]
    pub fn run<S: Sink>(fb: &mut FrameBuffer, sink: &mut S) {
        enum State {
            Before,
            AtSum,
            Done,
        }
        struct Changed<'a, S>(&'a mut S, State);
        impl<S: Sink> Sink for Changed<'_, S> {
            fn write(&mut self, bytes: &[u8]) {
                match (&self.1, bytes) {
                    (State::AtSum, [first, rest @ ..]) => {
                        self.0.write(if *first == b'0' { b"1" } else { b"0" });
                        self.0.write(rest);
                        self.1 = State::Done;
                    }
                    (State::Before, _) if bytes.ends_with(b" sum=") => {
                        self.0.write(bytes);
                        self.1 = State::AtSum;
                    }
                    _ => self.0.write(bytes),
                }
            }
        }
        run_scenarios(all_scenarios(), fb, &mut Changed(sink, State::Before));
    }
}
