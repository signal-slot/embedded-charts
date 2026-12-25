//! Checksums: FNV-1a, and its use over data values.

/// FNV-1a, 32 bits.
#[derive(Clone, Copy, Debug)]
pub struct Fnv1a(u32);

impl Fnv1a {
    /// A fresh hash.
    #[must_use]
    pub const fn new() -> Self {
        Self(0x811C_9DC5)
    }

    /// Hashes bytes in order.
    pub fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }

    /// The hash so far.
    #[must_use]
    pub const fn value(&self) -> u32 {
        self.0
    }
}

impl Default for Fnv1a {
    fn default() -> Self {
        Self::new()
    }
}

/// The checksum of a data scenario: FNV-1a over the values it computed, in the
/// order they are added, each as little-endian bytes.
#[derive(Clone, Copy, Debug, Default)]
pub struct DataSum {
    hash: Fnv1a,
    count: u32,
}

impl DataSum {
    /// A checksum of no values.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            hash: Fnv1a::new(),
            count: 0,
        }
    }

    fn add(&mut self, bytes: &[u8]) {
        self.hash.bytes(bytes);
        self.count = self.count.wrapping_add(1);
    }

    /// Adds an `f32` by its bits, so `0.0` and `-0.0` differ.
    ///
    /// Every NaN is added as `f32::NAN`: Rust does not specify the sign and
    /// payload of a computed NaN, and x86 and Arm do produce different ones.
    pub fn f32(&mut self, v: f32) {
        let v = if v.is_nan() { f32::NAN } else { v };
        self.add(&v.to_bits().to_le_bytes());
    }

    /// Adds an `i32`.
    pub fn i32(&mut self, v: i32) {
        self.add(&v.to_le_bytes());
    }

    /// Adds a `u32`.
    pub fn u32(&mut self, v: u32) {
        self.add(&v.to_le_bytes());
    }

    /// Adds a `usize` as 64 bits: its own size differs between host and target.
    pub fn usize(&mut self, v: usize) {
        self.add(&(v as u64).to_le_bytes());
    }

    /// Adds a `bool`.
    pub fn bool(&mut self, v: bool) {
        self.add(&[u8::from(v)]);
    }

    /// Adds bytes, for example a formatted text.
    pub fn bytes(&mut self, v: &[u8]) {
        self.add(v);
    }

    /// Number of values added.
    #[must_use]
    pub const fn count(&self) -> u32 {
        self.count
    }

    /// The checksum so far.
    #[must_use]
    pub const fn value(&self) -> u32 {
        self.hash.value()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_fnv1a_vectors() {
        for (text, want) in [
            ("", 0x811c_9dc5),
            ("a", 0xe40c_292c),
            ("foobar", 0xbf9c_f968),
        ] {
            let mut h = Fnv1a::new();
            h.bytes(text.as_bytes());
            assert_eq!(h.value(), want, "{text:?}");
        }
    }

    fn of(v: f32) -> u32 {
        let mut s = DataSum::new();
        s.f32(v);
        s.value()
    }

    #[test]
    fn f32_is_hashed_by_its_bits() {
        assert_ne!(of(0.0), of(-0.0));
        assert_ne!(of(1.0), of(f32::from_bits(1.0f32.to_bits() + 1)));
        assert_eq!(of(f32::from_bits(0xFFC0_0000)), of(f32::NAN));
        assert_ne!(of(f32::INFINITY), of(f32::NAN));
        let mut u = DataSum::new();
        u.u32(1.5f32.to_bits());
        assert_eq!(of(1.5), u.value());
    }

    #[test]
    fn data_sum_counts_values_and_sees_their_order() {
        let (mut a, mut b) = (DataSum::new(), DataSum::new());
        a.i32(1);
        a.i32(2);
        b.i32(2);
        b.i32(1);
        assert_ne!(a.value(), b.value());
        assert_eq!(a.count(), 2);
    }
}
