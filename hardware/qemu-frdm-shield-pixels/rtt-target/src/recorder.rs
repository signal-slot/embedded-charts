//! Takes the place of the shield driver's register access. Every write goes to
//! the file `trace.bin` in QEMU's working directory, as two little-endian `u32`:
//! address and value. `../../panel.py` reads it.
//!
//! Reads are answered by a small model of the MCXA153: clocks and resets are
//! ready at once, and the transmit FIFO and the shifter of LPSPI1 drain by one
//! step per poll. Three addresses that are no registers carry notes:
//! [`MARK`], [`FAULT`] and [`END`].
use core::cell::UnsafeCell;
use core::mem::MaybeUninit;
use cortex_m_semihosting::{debug, hprintln, syscall};

/// Before each command and after the last one; the value counts from 0.
const MARK: u32 = 0xFFFF_FF00;
/// The driver used the bus wrongly; the value is one of the `FAULT_*` codes.
const FAULT: u32 = 0xFFFF_FF04;
/// The last record, so that a cut trace is noticed.
const END: u32 = 0xFFFF_FF08;

const FAULT_OVERRUN: u32 = 1;
const FAULT_LINE_WHILE_BUSY: u32 = 2;

const SCG0_SIRCCSR: u32 = 0x4008_F200;
const SIRC_VLD: u32 = 1 << 24;
const MRCC_GLB_RST0: u32 = 0x4009_1000;
const MRCC_GLB_RST1: u32 = 0x4009_1010;
const SYSCON_CLKUNLOCK: u32 = 0x4009_13FC;
const GPIO2: u32 = 0x4010_4000;
const GPIO3: u32 = 0x4010_5000;
const PSOR: u32 = 0x44;
const PCOR: u32 = 0x48;
const PDDR: u32 = 0x54;
const LPSPI1_PARAM: u32 = 0x4009_D004;
const LPSPI1_SR: u32 = 0x4009_D014;
const LPSPI1_FSR: u32 = 0x4009_D05C;
const LPSPI1_TDR: u32 = 0x4009_D064;
const SR_MBF: u32 = 1 << 24;
const FIFO_WORDS: u32 = 4;
/// The lines the panel sees while it takes a byte: CS and D/CX.
const CS: u32 = 1 << 6;
const DC: u32 = 1 << 1;

const RECORDS: usize = 1024;

struct Recorder {
    /// Semihosting file handle.
    file: usize,
    marks: u32,
    /// Words in the transmit FIFO, and whether the shifter still sends.
    fifo: u32,
    shifting: bool,
    sircsr: u32,
    /// Direction registers of GPIO2 and GPIO3.
    pddr: [u32; 2],
    used: usize,
    records: [[u32; 2]; RECORDS],
}

struct Shared(UnsafeCell<MaybeUninit<Recorder>>);

// SAFETY: one core, and no interrupt or fault handler uses the recorder.
unsafe impl Sync for Shared {}

/// In memory of its own (see `../../memory.x`), not in the firmware's RAM.
#[link_section = ".recorder"]
static RECORDER: Shared = Shared(UnsafeCell::new(MaybeUninit::uninit()));

fn recorder() -> &'static mut Recorder {
    // SAFETY: `start` runs before the first use, and no function here holds the
    // reference while it calls another one that takes it.
    unsafe { (*RECORDER.0.get()).assume_init_mut() }
}

fn give_up(why: &str) -> ! {
    hprintln!("# recorder: {}", why);
    loop {
        debug::exit(debug::EXIT_FAILURE);
    }
}

impl Recorder {
    fn put(&mut self, addr: u32, v: u32) {
        self.records[self.used] = [addr, v];
        self.used += 1;
        if self.used == RECORDS {
            self.flush();
        }
    }

    fn flush(&mut self) {
        // SAFETY: SYS_WRITE reads `used` initialised records of 8 bytes.
        let left = unsafe { syscall!(WRITE, self.file, self.records.as_ptr(), self.used * 8) };
        if left != 0 {
            give_up("cannot write trace.bin");
        }
        self.used = 0;
    }
}

pub fn start() {
    let name = b"trace.bin\0";
    // SAFETY: SYS_OPEN with a NUL-terminated name; mode 5 is "wb".
    let file = unsafe { syscall!(OPEN, name.as_ptr(), 5, name.len() - 1) };
    if file == usize::MAX {
        give_up("cannot create trace.bin");
    }
    let r = RECORDER.0.get().cast::<Recorder>();
    // SAFETY: `r` points to the static; all fields but `records` are set here,
    // and zeroes are valid for that one.
    unsafe {
        r.write_bytes(0, 1);
        (*r).file = file;
    }
}

pub fn mark() {
    let r = recorder();
    r.put(MARK, r.marks);
    r.marks += 1;
}

pub fn finish() {
    let r = recorder();
    r.put(END, 0);
    r.flush();
    // SAFETY: closes the handle that `start` opened.
    unsafe { syscall!(CLOSE, r.file) };
}

/// The driver's register write.
pub fn wr(addr: u32, v: u32) {
    let r = recorder();
    match addr {
        LPSPI1_TDR => {
            if r.fifo == FIFO_WORDS {
                r.put(FAULT, FAULT_OVERRUN);
            } else {
                r.fifo += 1;
            }
        }
        a if (a & !0xFFF == GPIO2 && v & CS != 0 || a & !0xFFF == GPIO3 && v & DC != 0)
            && (a & 0xFFF == PSOR || a & 0xFFF == PCOR)
            && (r.fifo != 0 || r.shifting) =>
        {
            r.put(FAULT, FAULT_LINE_WHILE_BUSY);
        }
        a if a == GPIO2 + PDDR => r.pddr[0] = v,
        a if a == GPIO3 + PDDR => r.pddr[1] = v,
        SCG0_SIRCCSR => r.sircsr = v,
        _ => {}
    }
    r.put(addr, v);
}

/// The driver's register read.
pub fn rd(addr: u32) -> u32 {
    let r = recorder();
    match addr {
        LPSPI1_FSR => {
            let words = r.fifo;
            if words != 0 {
                r.fifo -= 1;
                r.shifting = true;
            }
            words
        }
        LPSPI1_SR => {
            let busy = r.fifo != 0 || r.shifting;
            r.shifting = false;
            if busy {
                SR_MBF
            } else {
                0
            }
        }
        // TXFIFO = 2: four words.
        LPSPI1_PARAM => 2,
        SCG0_SIRCCSR => r.sircsr | SIRC_VLD,
        MRCC_GLB_RST0 | MRCC_GLB_RST1 => u32::MAX,
        SYSCON_CLKUNLOCK => 0,
        a if a == GPIO2 + PDDR => r.pddr[0],
        a if a == GPIO3 + PDDR => r.pddr[1],
        _ => {
            hprintln!("# recorder: read of {:#010x}", addr);
            give_up("the driver reads a register that recorder.rs does not model")
        }
    }
}
