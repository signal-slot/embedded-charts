//! Runs every scenario of `no-std-run` on QEMU's mps2-an385 and prints the
//! lines through semihosting, so that `check.sh` can compare them with the host
//! program built from the same commit.
//!
//! The scenarios come from the library's registry; none is named here. A panic
//! and a HardFault print a line that contains `PANIC` and end QEMU with a
//! failure status.
#![no_std]
#![no_main]

use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hio};
use no_std_run::{write_dec, write_hex8, FrameBuffer, Sink};

/// Semihosting stdout.
struct Out(hio::HostStream);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        if self.0.write_all(bytes).is_err() {
            exit(debug::EXIT_FAILURE);
        }
    }
}

/// Ends QEMU.
fn exit(status: debug::ExitStatus) -> ! {
    debug::exit(status);
    loop {
        cortex_m::asm::nop();
    }
}

fn stdout() -> Out {
    match hio::hstdout() {
        Ok(stream) => Out(stream),
        Err(()) => exit(debug::EXIT_FAILURE),
    }
}

#[entry]
fn main() -> ! {
    static mut FB: FrameBuffer = FrameBuffer::new();
    run(FB, &mut stdout());
    exit(debug::EXIT_SUCCESS)
}

#[cfg(not(any(
    feature = "selftest-panic",
    feature = "selftest-hang",
    feature = "selftest-checksum",
    feature = "selftest-missing"
)))]
use no_std_run::run_all as run;

#[cfg(any(
    feature = "selftest-panic",
    feature = "selftest-hang",
    feature = "selftest-checksum",
    feature = "selftest-missing"
))]
use selftest::run;

/// The faulty images of `selftest.sh`.
#[cfg(any(
    feature = "selftest-panic",
    feature = "selftest-hang",
    feature = "selftest-checksum",
    feature = "selftest-missing"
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
            loop {
                cortex_m::asm::nop();
            }
        }

        static BAD: Scenario = Scenario::data("selftest_fault", fault);
        run_scenarios(all_scenarios().take(1).chain([&BAD]), fb, sink);
    }

    /// Leaves out the first scenario.
    #[cfg(feature = "selftest-missing")]
    pub fn run<S: Sink>(fb: &mut FrameBuffer, sink: &mut S) {
        run_scenarios(all_scenarios().skip(1), fb, sink);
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

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // The newline ends a line that the panic may have cut off.
    let mut out = stdout();
    out.write(b"\nPANIC");
    if let Some(at) = info.location() {
        out.write(b" at ");
        out.write(at.file().as_bytes());
        out.write(b":");
        write_dec(&mut out, at.line());
    }
    out.write(b"\n");
    exit(debug::EXIT_FAILURE)
}

#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    let mut out = stdout();
    out.write(b"\nPANIC HardFault pc=");
    write_hex8(&mut out, frame.pc());
    out.write(b" lr=");
    write_hex8(&mut out, frame.lr());
    out.write(b"\n");
    exit(debug::EXIT_FAILURE)
}
