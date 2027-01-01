//! Stand-in for the `rtt-target` crate, as in `../../qemu-frdm-firmware`: the up
//! channel writes to the host over semihosting, and the down channel yields the
//! fixed command list [`COMMANDS`], then ends the emulation. Before each command
//! and at the end it marks the trace of the [`recorder`]: at that point the
//! picture of the boot or of the previous command is complete.
#![no_std]

pub mod recorder;

use cortex_m_semihosting::{debug, hprint, hprintln};

/// What the "host" types. `../panel.py` (`PICTURES`) lists which command leaves
/// which picture.
const COMMANDS: &[u8] = b"scn line\nrun 1\nscn bar\nrun 1\nscn pie\nrun 1\n";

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
        let line_start = self.0 == 0 || COMMANDS[self.0 - 1] == b'\n';
        if line_start {
            // The firmware reads again only after it has handled every line.
            recorder::mark();
        }
        if rest.is_empty() {
            recorder::finish();
            hprintln!("# commands done");
            debug::exit(debug::EXIT_SUCCESS);
        }
        // At most up to the next LF, so that a line is handled before the next
        // one is announced.
        let line = rest.split(|&b| b == b'\n').next().unwrap_or(rest);
        if line_start {
            hprintln!("# cmd: {}", core::str::from_utf8(line).unwrap_or("?"));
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

/// What `rtt_init!` returns. The firmware calls it before it touches the shield.
pub fn channels() -> Channels {
    recorder::start();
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
