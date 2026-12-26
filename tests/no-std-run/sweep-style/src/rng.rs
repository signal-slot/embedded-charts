//! The generator of the inputs: xorshift32, integers only.

/// The seed of the whole sweep. Another value gives another set of cases.
pub const SEED: u32 = 0x57E1_5EED;

/// Inputs of one case. They depend only on [`SEED`], the family's name and the
/// case number, so a case stays the same when others are added or removed.
pub struct Rng(u32);

impl Rng {
    #[must_use]
    pub fn new(name: &str, number: u32) -> Self {
        let mut h = core::hint::black_box(SEED);
        for b in name.bytes().chain(number.to_le_bytes()) {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
        // Spread neighbouring case numbers over all bits.
        h = (h ^ (h >> 16)).wrapping_mul(0x85EB_CA6B);
        h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
        h ^= h >> 16;
        Self(if h == 0 { SEED } else { h })
    }

    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// A number from `lo` to `hi`, both included.
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 {
        let count = u64::from(hi.abs_diff(lo)) + 1;
        let offset = (u64::from(self.next()) * count) >> 32;
        (i64::from(lo) + offset as i64) as i32
    }

    /// The same for unsigned numbers up to `i32::MAX`.
    pub fn uint(&mut self, lo: u32, hi: u32) -> u32 {
        self.int(lo as i32, hi as i32) as u32
    }

    pub fn index(&mut self, len: usize) -> usize {
        self.uint(0, len as u32 - 1) as usize
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.index(items.len())]
    }

    /// True once in `n` times.
    pub fn one_in(&mut self, n: u32) -> bool {
        self.uint(1, n) == 1
    }

    pub fn flag(&mut self) -> bool {
        self.one_in(2)
    }

    /// `int(lo, hi) / divisor`. Zero is always `0.0`, never `-0.0`.
    pub fn ratio(&mut self, lo: i32, hi: i32, divisor: u32) -> f32 {
        self.int(lo, hi) as f32 / divisor as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_in_their_limits_and_reach_them() {
        let mut rng = Rng::new("test", 0);
        let mut seen = [false; 5];
        for _ in 0..1_000 {
            seen[(rng.int(-2, 2) + 2) as usize] = true;
        }
        assert_eq!(seen, [true; 5]);
    }

    #[test]
    fn zero_has_no_sign() {
        let mut rng = Rng::new("test", 0);
        for _ in 0..1_000 {
            let v = rng.ratio(-1, 1, 10);
            assert!(v != 0.0 || v.is_sign_positive());
        }
    }

    #[test]
    fn a_case_depends_on_its_name_and_number_only() {
        let first = |name, number| Rng::new(name, number).next();
        assert_eq!(first("a", 1), first("a", 1));
        assert_ne!(first("a", 1), first("a", 2));
        assert_ne!(first("a", 1), first("b", 1));
    }
}
