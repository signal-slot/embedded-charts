//! A checksum and a random number generator.

/// FNV-1a.
#[derive(Clone, Copy)]
pub struct Sum(pub u32);

impl Sum {
    pub const fn new() -> Self {
        Self(0x811c_9dc5)
    }

    pub fn add(&mut self, word: u32) {
        for byte in word.to_le_bytes() {
            self.0 = (self.0 ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    }
}

impl Default for Sum {
    fn default() -> Self {
        Self::new()
    }
}

/// xorshift32.
pub struct Rng(u32);

impl Rng {
    /// A generator of its own for every `case`.
    pub fn new(case: u32) -> Self {
        let mut rng = Self(case.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995 | 1);
        rng.next();
        rng.next();
        rng
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// 0 to `n - 1`.
    pub fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 8) % n
    }
}
