//! Runs the scenarios of `scenarios.txt` on QEMU's `microbit` machine, a
//! Cortex-M0 model with its real 256 KiB of flash and 16 KiB of RAM, and prints
//! the lines through semihosting, so that `check.sh` can compare them with the
//! host program built from the same commit.
//!
//! A panic and a HardFault print a line that contains `PANIC` and end QEMU with
//! a failure status. After a stack overflow there is no stack left for the fault
//! handler: the processor locks up and QEMU prints `Lockup`.
#![no_std]
#![no_main]

use cortex_m_rt::{entry, exception, ExceptionFrame};
use cortex_m_semihosting::{debug, hio};
use no_std_run::{
    run_scenarios, write_dec, write_hex8, DataSum, FrameBuffer, Scenario, Sink, FAMILIES,
};

// `NAMES`, from scenarios.txt.
include!(concat!(env!("OUT_DIR"), "/names.rs"));

/// The listed scenarios. They are looked up while compiling, so that only their
/// code is in the flash and an unknown name is a build error that shows it.
static SELECTED: [Scenario; NAMES.len()] = {
    let mut selected = [Scenario::data("", fault); NAMES.len()];
    let mut i = 0;
    while i < NAMES.len() {
        selected[i] = find(NAMES[i]);
        i += 1;
    }
    selected
};

/// The library's scenario of this name.
const fn find(name: &str) -> Scenario {
    let mut f = 0;
    while f < FAMILIES.len() {
        let scenarios = FAMILIES[f].scenarios;
        let mut s = 0;
        while s < scenarios.len() {
            if equal(scenarios[s].name.as_bytes(), name.as_bytes()) {
                return scenarios[s];
            }
            s += 1;
        }
        f += 1;
    }
    // A constant panic takes no text around the name.
    panic!("{}", name)
}

const fn equal(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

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
        feature = "selftest-overflow",
        feature = "selftest-hang"
    )) {
        // The first scenario, then one that does not come back.
        static BAD: Scenario = Scenario::data("selftest_fault", fault);
        run_scenarios(SELECTED.iter().take(1).chain([&BAD]), FB, &mut out);
    } else if cfg!(feature = "selftest-checksum") {
        let mut sink = WrongSum {
            out,
            state: State::Before,
        };
        run_scenarios(&SELECTED, FB, &mut sink);
    } else {
        let skip = usize::from(cfg!(feature = "selftest-missing"));
        run_scenarios(SELECTED.iter().skip(skip), FB, &mut out);
    }
    exit(debug::EXIT_SUCCESS)
}

/// The scenario of the images that panic, overflow the stack or hang.
fn fault(_: &mut DataSum) -> bool {
    if cfg!(feature = "selftest-panic") {
        let values = [true; 4];
        return values[core::hint::black_box(4)];
    }
    if cfg!(feature = "selftest-overflow") {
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
    /// The next bytes are the checksum to change.
    At,
    Done,
}

/// Passes the output on, but changes the first digit of the first checksum.
struct WrongSum {
    out: Out,
    state: State,
}

impl Sink for WrongSum {
    fn write(&mut self, bytes: &[u8]) {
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
