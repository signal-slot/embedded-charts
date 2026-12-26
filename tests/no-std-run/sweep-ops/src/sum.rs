//! Checksum over everything that the operations return and the state shows.

use core::fmt::{Debug, Write};
use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::Point2D;

/// Every NaN as one value and both zeros as one value: their bits are known to
/// differ between processors, see `../findings/nan-bits.md` and `zero-sign.md`.
pub fn canonical(x: f32) -> u32 {
    if x.is_nan() {
        0x7FC0_0000
    } else if x == 0.0 {
        0
    } else {
        x.to_bits()
    }
}

/// FNV-1a over 32-bit words. For a trace, each value is also printed with its
/// label.
pub struct Sum<'a> {
    hash: u64,
    trace: Option<&'a mut dyn Write>,
    /// Self-test: change the lowest bit of the next number.
    pub flip: bool,
}

impl<'a> Sum<'a> {
    pub fn new(trace: Option<&'a mut dyn Write>) -> Self {
        Self {
            hash: 0xcbf2_9ce4_8422_2325,
            trace,
            flip: false,
        }
    }

    pub fn value(&self) -> u64 {
        self.hash
    }

    fn word(&mut self, word: u32) {
        self.hash = (self.hash ^ u64::from(word)).wrapping_mul(0x0100_0000_01b3);
        // Without this the upper bits of a word would reach few bits.
        self.hash ^= self.hash >> 32;
    }

    fn print(&mut self, label: &str, value: core::fmt::Arguments<'_>) {
        if let Some(out) = &mut self.trace {
            // A console that fails ends the run at the next line.
            let _ = writeln!(out, "  {label} {value}");
        }
    }

    /// The operation that follows, for the trace only.
    pub fn operation(&mut self, index: u32, op: &dyn Debug) {
        if let Some(out) = &mut self.trace {
            let _ = writeln!(out, "OP {index} {op:?}");
        }
    }

    pub fn f32(&mut self, label: &str, x: f32) {
        let bits = canonical(x) ^ u32::from(core::mem::take(&mut self.flip));
        self.word(bits);
        let x = f32::from_bits(bits);
        self.print(label, format_args!("{bits:08x} {x:e}"));
    }

    /// Counts and flags.
    pub fn int(&mut self, label: &str, x: impl Into<u64>) {
        let x = x.into();
        self.word(x as u32);
        self.word((x >> 32) as u32);
        self.print(label, format_args!("{x}"));
    }

    pub fn i32(&mut self, label: &str, x: i32) {
        self.word(x as u32);
        self.print(label, format_args!("{x}"));
    }

    /// As 64 bits: the size of a `usize` is no result.
    pub fn len(&mut self, label: &str, x: usize) {
        self.int(label, x as u64);
    }

    /// An error or another enum, by its `Debug` text.
    pub fn debug(&mut self, label: &str, x: impl Debug) {
        let mut text = heapless::String::<64>::new();
        if write!(text, "{x:?}").is_err() {
            panic!("the text of {label} is too long");
        }
        for byte in text.bytes() {
            self.word(u32::from(byte));
        }
        self.print(label, format_args!("{text}"));
    }

    /// The error of `r` if it has one.
    pub fn done<E: Debug>(&mut self, label: &str, r: Result<(), E>) {
        match r {
            Ok(()) => self.int(label, true),
            Err(e) => self.debug(label, e),
        }
    }

    pub fn point(&mut self, label: &str, p: Point2D) {
        self.f32(label, p.x);
        self.f32(label, p.y);
    }

    pub fn numbers(&mut self, label: &str, numbers: impl IntoIterator<Item = f32>) {
        let mut n = 0u32;
        for x in numbers {
            self.f32(label, x);
            n += 1;
        }
        self.int(label, n);
    }

    /// Also for an `Option`: a missing point counts as none.
    pub fn points(&mut self, label: &str, points: impl IntoIterator<Item = Point2D>) {
        self.numbers(label, points.into_iter().flat_map(|p| [p.x, p.y]));
    }

    pub fn bounds(&mut self, label: &str, b: Option<FloatBounds>) {
        let b = b.map(|b| [b.min_x, b.max_x, b.min_y, b.max_y]);
        self.numbers(label, b.into_iter().flatten());
    }
}
