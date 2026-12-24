//! Checksum over the bits of everything a case gets back from the library.

use core::fmt::{Debug, Write};
use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::Point2D;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Two FNV-1a checksums over the added values: of their bits, and with every NaN
/// counted as `f32::NAN`. With the `trace` feature each value is also printed
/// with its label.
pub struct Sum<'a> {
    bits: u64,
    values: u64,
    /// Whether the library returned a NaN as a value, not as an error.
    nan: bool,
    out: &'a mut dyn Write,
}

fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
    }
    hash
}

impl<'a> Sum<'a> {
    pub fn new(out: &'a mut dyn Write) -> Self {
        Self {
            bits: FNV_OFFSET,
            values: FNV_OFFSET,
            nan: false,
            out,
        }
    }

    /// The checksum of the bits and the one of the values.
    pub fn checksums(&self) -> (u64, u64) {
        (self.bits, self.values)
    }

    pub fn returned_nan(&self) -> bool {
        self.nan
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.bits = fnv(self.bits, bytes);
        self.values = fnv(self.values, bytes);
    }

    pub fn f32(&mut self, label: &str, x: f32) {
        let value = if x.is_nan() { f32::NAN } else { x };
        self.bits = fnv(self.bits, &x.to_bits().to_le_bytes());
        self.values = fnv(self.values, &value.to_bits().to_le_bytes());
        self.nan |= x.is_nan();
        if cfg!(feature = "trace") {
            let _ = writeln!(self.out, "  {label} {:08x} {x:e}", x.to_bits());
        }
    }

    /// Counts and flags. A `usize` goes in as `u64`: its size is no result.
    pub fn int(&mut self, label: &str, x: u64) {
        self.bytes(&x.to_le_bytes());
        if cfg!(feature = "trace") {
            let _ = writeln!(self.out, "  {label} {x}");
        }
    }

    pub fn len(&mut self, label: &str, x: usize) {
        self.int(label, x as u64);
    }

    pub fn text(&mut self, label: &str, s: &str) {
        self.len(label, s.len());
        self.bytes(s.as_bytes());
        if cfg!(feature = "trace") {
            let _ = writeln!(self.out, "  {label} '{s}'");
        }
    }

    /// An error or another enum, by its `Debug` text.
    pub fn debug(&mut self, label: &str, x: impl Debug) {
        let mut s = heapless::String::<64>::new();
        let _ = write!(s, "{x:?}");
        self.text(label, &s);
    }

    pub fn point(&mut self, label: &str, p: Point2D) {
        self.f32(label, p.x);
        self.f32(label, p.y);
    }

    pub fn points(&mut self, label: &str, points: impl IntoIterator<Item = Point2D>) {
        let mut n = 0;
        for p in points {
            self.point(label, p);
            n += 1;
        }
        self.int(label, n);
    }

    pub fn option_point(&mut self, label: &str, p: Option<Point2D>) {
        self.points(label, p);
    }

    pub fn bounds(&mut self, label: &str, b: &FloatBounds) {
        for x in [b.min_x, b.max_x, b.min_y, b.max_y] {
            self.f32(label, x);
        }
    }

    pub fn option_bounds(&mut self, label: &str, b: Option<FloatBounds>) {
        self.int(label, u64::from(b.is_some()));
        if let Some(b) = b {
            self.bounds(label, &b);
        }
    }

    /// `Ok` value through `add`, or the error's name.
    pub fn result<T, E: Debug>(
        &mut self,
        label: &str,
        r: Result<T, E>,
        add: impl FnOnce(&mut Self, T),
    ) {
        match r {
            Ok(x) => add(self, x),
            Err(e) => self.debug(label, e),
        }
    }
}
