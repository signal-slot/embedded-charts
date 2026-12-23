//! Stand-in for the `rtt-target` crate, so that the unchanged firmware source
//! runs under QEMU. It has only what `hardware/frdm-mcxa153/src/main.rs` uses:
//! the up channel writes to the host over semihosting, and the down channel
//! yields the fixed command list [`COMMANDS`], then ends the emulation.
#![no_std]

use cortex_m_semihosting::{debug, hprint, hprintln};

/// What the "host" types. For each kernel scenario, its own switch off, then
/// on; switches set for earlier scenarios stay on. `../expected.txt` lists the
/// same variants in the same order, and `../check.sh` expects 25 runs of each.
///
/// Then, from `std` on, the chart commands, one line of 81 bytes (one more
/// than the firmware accepts) and a command it must still answer. `../check.sh`
/// lists this part again (`chart_commands`), in the same order.
const COMMANDS: &[u8] = b"help\nlist\n\
scn k_sqrt\nopt sqrt off\nrun 25\nopt sqrt on\nrun 25\n\
scn k_sin\nopt sin off\nrun 25\nopt sin on\nrun 25\n\
scn k_cos\nopt cos off\nrun 25\nopt cos on\nrun 25\n\
scn k_line\nopt line off\nrun 25\nopt line on\nrun 25\n\
scn k_rect\nopt rect off\nrun 25\nopt rect on\nrun 25\n\
std\n\
run kind=line n=1\nrun kind=line n=256\nrun kind=bar n=256\n\
run kind=pie n=16 radius=1\nrun kind=pie n=16 radius=32\n\
scn line\nrun 2\n\
xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\
xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n\
run kind=bar n=1\n";

pub enum ChannelMode {
    BlockIfFull,
}

pub struct UpChannel(());

impl UpChannel {
    /// # Safety
    ///
    /// None needed here; `unsafe` only to match `rtt-target`.
    pub unsafe fn conjure(_number: usize) -> Option<Self> {
        Some(Self(()))
    }

    pub fn write(&mut self, buf: &[u8]) -> usize {
        // The firmware writes ASCII only.
        match core::str::from_utf8(buf) {
            Ok(s) => hprint!("{}", s),
            Err(_) => debug::exit(debug::EXIT_FAILURE),
        }
        buf.len()
    }
}

/// Holds how many bytes of [`COMMANDS`] have been read.
pub struct DownChannel(usize);

impl DownChannel {
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        let rest = &COMMANDS[self.0..];
        if rest.is_empty() {
            // The firmware reads again only after it has handled every line.
            hprintln!("# commands done");
            debug::exit(debug::EXIT_SUCCESS);
        }
        // At most up to the next LF, so that the firmware has answered one
        // line before the next one is announced. The `# cmd:` lines tell
        // `../check.sh` which command the following output belongs to.
        let line = rest.split(|&b| b == b'\n').next().unwrap_or(rest);
        if self.0 == 0 || COMMANDS[self.0 - 1] == b'\n' {
            match core::str::from_utf8(line) {
                Ok(s) => hprintln!("# cmd: {}", s),
                Err(_) => debug::exit(debug::EXIT_FAILURE),
            }
        }
        let n = rest.len().min(line.len() + 1).min(buf.len());
        buf[..n].copy_from_slice(&rest[..n]);
        self.0 += n;
        n
    }
}

pub struct Channels {
    pub up: (UpChannel,),
    pub down: (DownChannel,),
}

/// What `rtt_init!` returns. Also prints which CPU was emulated.
pub fn channels() -> Channels {
    // SAFETY: reads of architectural system control registers.
    let r = |a: u32| unsafe { (a as *const u32).read_volatile() };
    hprintln!(
        "# emulated cpu: CPUID={:08x} CPACR={:08x} MVFR0={:08x} ID_ISAR3={:08x} VTOR={:08x}",
        r(0xE000_ED00),
        r(0xE000_ED88),
        r(0xE000_EF40),
        r(0xE000_ED6C),
        r(0xE000_ED08)
    );
    Channels {
        up: (UpChannel(()),),
        down: (DownChannel(0),),
    }
}

/// Takes the firmware's channel description. Only the up channel's `mode` is
/// evaluated, so that the firmware's `ChannelMode` import is used.
#[macro_export]
macro_rules! rtt_init {
    (up: { 0: { size: $size:literal, mode: $mode:expr, name: $name:literal } } $($down:tt)*) => {{
        let _ = $mode;
        $crate::channels()
    }};
}
