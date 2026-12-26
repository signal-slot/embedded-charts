//! The printed lines: a checksum per function and input group, or with the
//! `detail` feature every input and result.

use crate::platform::Console;
use core::fmt::{self, Write};
use embedded_charts::math::Math;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// The function and group at which the `fault-*` features act.
const FAULT_AT: (&str, &str) = ("Math::sin", "ordinary");

/// One 32-bit word of a result.
#[derive(Clone, Copy)]
pub struct Word {
    bits: u32,
    nan: bool,
}

impl Word {
    pub fn float(x: f32) -> Self {
        Self {
            bits: x.to_bits(),
            nan: x.is_nan(),
        }
    }

    pub fn integer(x: i32) -> Self {
        Self {
            bits: x as u32,
            nan: false,
        }
    }
}

/// FNV-1a over the little-endian bytes of `word`.
fn fnv1a(hash: u64, word: u32) -> u64 {
    word.to_le_bytes().iter().fold(hash, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    })
}

/// Collects a piece of output, so that it is written in one go.
struct Out {
    console: Console,
    buffer: [u8; 256],
    used: usize,
}

impl Out {
    fn flush(&mut self) {
        self.console.write(&self.buffer[..self.used]);
        self.used = 0;
    }
}

impl Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for &byte in s.as_bytes() {
            if self.used == self.buffer.len() {
                self.flush();
            }
            self.buffer[self.used] = byte;
            self.used += 1;
        }
        Ok(())
    }
}

pub struct Report {
    out: Out,
    name: &'static str,
    group: &'static str,
    count: u32,
    /// Checksum of the result bits
    hash: u64,
    /// The same with every NaN as the bits of `f32::NAN`
    values: u64,
    lines: u32,
}

impl Report {
    pub fn new(console: Console) -> Self {
        let mut out = Out {
            console,
            buffer: [0; 256],
            used: 0,
        };
        let _ = writeln!(out, "BACKEND {}", type_name(&Math::backend()));
        out.flush();
        Self {
            out,
            name: "",
            group: "",
            count: 0,
            hash: FNV_OFFSET,
            values: FNV_OFFSET,
            lines: 0,
        }
    }

    /// One output line: `f` adds the results of `name` for `group`.
    pub fn line(&mut self, name: &'static str, group: &'static str, f: impl FnOnce(&mut Self)) {
        self.name = name;
        self.group = group;
        self.count = 0;
        self.hash = FNV_OFFSET;
        self.values = FNV_OFFSET;
        let faulty = (name, group) == FAULT_AT;
        if cfg!(feature = "fault-missing") && faulty {
            return;
        }
        if !cfg!(feature = "detail") {
            // Written before the calls, so that a panic shows its group.
            let _ = write!(self.out, "{name} {group} ");
            self.out.flush();
        }
        if cfg!(feature = "fault-panic") && faulty {
            panic!("deliberate fault");
        }
        if cfg!(feature = "fault-hang") && faulty {
            loop {
                core::hint::spin_loop();
            }
        }
        f(self);
        if !cfg!(feature = "detail") {
            let _ = writeln!(
                self.out,
                "n={} fnv={:016x} values={:016x}",
                self.count, self.hash, self.values
            );
            self.out.flush();
        }
        self.lines += 1;
    }

    /// One call: `input` describes it in the detail output, `call` makes it
    /// and passes each word of the result on.
    pub fn call(&mut self, input: fmt::Arguments<'_>, call: impl FnOnce(&mut dyn FnMut(Word))) {
        if cfg!(feature = "detail") {
            let _ = write!(self.out, "{} {} {input} ->", self.name, self.group);
            self.out.flush();
        }
        let flip = cfg!(feature = "fault-result")
            && (self.name, self.group) == FAULT_AT
            && self.count == 0;
        self.count += 1;
        call(&mut |word| {
            let bits = word.bits ^ u32::from(flip);
            let value = if word.nan { f32::NAN.to_bits() } else { bits };
            self.hash = fnv1a(self.hash, bits);
            self.values = fnv1a(self.values, value);
            if cfg!(feature = "detail") {
                let mark = if word.nan { "n" } else { "" };
                let _ = write!(self.out, " {bits:08x}{mark}");
            }
        });
        if cfg!(feature = "detail") {
            let _ = writeln!(self.out);
            self.out.flush();
        }
    }

    /// The last line: without it the output is incomplete.
    pub fn finish(mut self) {
        let _ = writeln!(self.out, "END lines={}", self.lines);
        self.out.flush();
    }
}

/// The active backend by its type, so that check.sh sees which one was built.
fn type_name<T>(_: &T) -> &'static str {
    let path = core::any::type_name::<T>();
    path.rsplit("::").next().unwrap_or(path)
}
