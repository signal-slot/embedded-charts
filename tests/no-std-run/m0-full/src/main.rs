//! Runs every scenario of `no-std-run` on QEMU's `microbit` machine (a
//! Cortex-M0 model, with enlarged memory, see memory.x) and prints the lines
//! through semihosting, so that `check.sh` can compare them with the host
//! program built from the same commit.
//!
//! The scenarios come from the library's registry; none is named here. A panic
//! and a HardFault print a line that contains `PANIC` and end QEMU with a
//! failure status. After a stack overflow there is no stack left for the fault
//! handler: the processor locks up and QEMU prints `Lockup`.
#![no_std]
#![no_main]

use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hio};
use no_std_run::{
    all_scenarios, run_scenarios, write_dec, write_hex8, DataSum, FrameBuffer, Scenario, Sink,
};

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
    let mut out = stdout();
    // `cfg!` instead of `#[cfg]`, so that every branch is always compiled. The
    // optimiser removes the ones that are off.
    if cfg!(any(
        feature = "selftest-panic",
        feature = "selftest-hang",
        feature = "selftest-lockup"
    )) {
        // The first scenario, then one that does not come back.
        static BAD: Scenario = Scenario::data("selftest_fault", fault);
        run_scenarios(all_scenarios().take(1).chain([&BAD]), FB, &mut out);
    } else {
        let skip = usize::from(cfg!(feature = "selftest-missing"));
        let take = if cfg!(feature = "selftest-empty") {
            0
        } else {
            usize::MAX
        };
        let mut sink = Tamper {
            out,
            state: State::Before,
        };
        run_scenarios(all_scenarios().skip(skip).take(take), FB, &mut sink);
    }
    exit(debug::EXIT_SUCCESS)
}

/// The scenario of the images that panic, hang or overflow the stack.
fn fault(_: &mut DataSum) -> bool {
    if cfg!(feature = "selftest-panic") {
        let values = [true; 4];
        return values[core::hint::black_box(4)];
    }
    if cfg!(feature = "selftest-lockup") {
        return overflow(core::hint::black_box(1_000_000)) != 0;
    }
    loop {
        cortex_m::asm::nop();
    }
}

/// Recurses until the stack leaves the RAM.
#[inline(never)]
fn overflow(depth: u32) -> u32 {
    let frame = core::hint::black_box([depth; 16]);
    if depth == 0 {
        return frame[0];
    }
    overflow(depth - 1).wrapping_add(frame[1])
}

enum State {
    Before,
    /// The next bytes are the value that the fault changes.
    At,
    Done,
}

/// Passes the output on; the faulty images of `selftest.sh` change it here.
struct Tamper {
    out: Out,
    state: State,
}

impl Sink for Tamper {
    fn write(&mut self, bytes: &[u8]) {
        if cfg!(feature = "selftest-no-end") && bytes.starts_with(b"END ") {
            exit(debug::EXIT_SUCCESS);
        }
        if cfg!(feature = "selftest-checksum") {
            // Changes the first digit of the first checksum.
            match (&self.state, bytes) {
                (State::At, [first, rest @ ..]) => {
                    self.out.write(if *first == b'0' { b"1" } else { b"0" });
                    self.out.write(rest);
                    self.state = State::Done;
                    return;
                }
                (State::Before, _) if bytes.ends_with(b" sum=") => self.state = State::At,
                _ => {}
            }
        }
        if cfg!(feature = "selftest-backend") {
            // Replaces the backend's name in the BEGIN line.
            match self.state {
                State::At => {
                    self.out.write(b"none");
                    self.state = State::Done;
                    return;
                }
                State::Before if bytes == b"BEGIN backend=" => self.state = State::At,
                _ => {}
            }
        }
        self.out.write(bytes);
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

#[exception]
unsafe fn DefaultHandler(irqn: i16) {
    let mut out = stdout();
    out.write(b"\nPANIC unexpected exception ");
    write_dec(&mut out, u32::from(irqn.unsigned_abs()));
    out.write(b"\n");
    exit(debug::EXIT_FAILURE)
}
