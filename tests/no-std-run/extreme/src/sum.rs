//! Checksum of the values that a case computes.

use core::fmt;

/// FNV-1a, 32 bits.
pub struct Sum(u32);

impl Sum {
    /// The checksum of nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self(0x811C_9DC5)
    }

    /// The checksum so far.
    #[must_use]
    pub const fn get(&self) -> u32 {
        self.0
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }

    /// Adds an integer.
    pub fn int(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }

    /// Adds a length. It must fit 32 bits, as it does on the targets.
    pub fn len(&mut self, v: usize) {
        self.bytes(&(v as u32).to_le_bytes());
    }

    /// Adds a number. Every NaN counts as the same value and so do both zeros:
    /// the sign of a computed NaN or zero is a known difference between
    /// processors that has its own findings.
    pub fn num(&mut self, v: f32) {
        let v = if v.is_nan() {
            f32::NAN
        } else if v == 0.0 {
            0.0
        } else {
            v
        };
        self.bytes(&v.to_bits().to_le_bytes());
    }

    /// Adds text.
    pub fn text(&mut self, s: &str) {
        self.len(s.len());
        self.bytes(s.as_bytes());
    }

    /// Adds a number or the error in its place.
    pub fn result<E: fmt::Debug>(&mut self, v: Result<f32, E>) {
        match v {
            Ok(v) => self.num(v),
            Err(e) => self.error(&e),
        }
    }

    /// Adds an error.
    pub fn error(&mut self, e: &impl fmt::Debug) {
        // `write_str` below never fails.
        let _ = fmt::write(self, format_args!("{e:?}"));
    }
}

impl Default for Sum {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Write for Sum {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.bytes(s.as_bytes());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Sum;

    fn of(v: f32) -> u32 {
        let mut s = Sum::new();
        s.num(v);
        s.get()
    }

    #[test]
    fn nan_and_zero_have_one_value_each() {
        assert_eq!(of(f32::NAN), of(-f32::NAN));
        assert_eq!(of(f32::NAN), of(f32::from_bits(0x7F80_0001)));
        assert_eq!(of(0.0), of(-0.0));
        assert_ne!(of(0.0), of(f32::from_bits(1)));
        assert_ne!(of(f32::INFINITY), of(f32::NEG_INFINITY));
        assert_ne!(of(f32::INFINITY), of(f32::NAN));
    }
}
