//! Ticks of random axes, to compare two trees of the library.

use std::io::{self, Write};

use embedded_charts::axes::{
    range::{calculate_nice_range, RangeCalculationConfig},
    traits::AxisValue,
    LinearTickGenerator, TickGenerator,
};

/// Axes of each kind.
const AXES: u32 = 40_000;

/// The kinds, all with five wanted ticks. Widths and the largest value of `i32`
/// are spread evenly over their decades.
///
/// - `symmetric`: -y..y, 4 to 1e6 wide
/// - `from-zero`: 0..y, 4 to 1e6 wide
/// - `anywhere`: 4 to 1e6 wide, the lower end up to two widths from zero
/// - `narrow`: as `anywhere`, 1e-3 to 4 wide
/// - `large`: as `anywhere`, 1e6 to 1e12 wide
/// - `nice`: the limits of `calculate_nice_range` for data as in `anywhere`,
///   1e-3 to 1e6 wide
/// - `i32`: as `anywhere`, 4 to 4e9 wide, moved into the range of the type
const KINDS: [&str; 7] = [
    "symmetric",
    "from-zero",
    "anywhere",
    "narrow",
    "large",
    "nice",
    "i32",
];

/// xorshift64
struct Random(u64);

impl Random {
    /// From 0 to below 1.
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 12) as f64 / (1u64 << 52) as f64
    }

    /// Spread evenly over the decades from `low` to `high`.
    fn decades(&mut self, low: f64, high: f64) -> f64 {
        low * (high / low).powf(self.unit())
    }
}

/// `<kind> <min> <max> | <tick> ...`
fn line<T: AxisValue>(out: &mut impl Write, kind: &str, min: T, max: T) -> io::Result<()> {
    write!(out, "{kind} {min} {max} |")?;
    for tick in &LinearTickGenerator::new(single_tick::COUNT).generate_ticks(min, max, 32) {
        write!(out, " {}", tick.value)?;
    }
    writeln!(out)
}

pub fn write(out: &mut impl Write) -> io::Result<()> {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for kind in KINDS {
        for _ in 0..AXES {
            let width = match kind {
                "narrow" => random.decades(1.0e-3, 4.0),
                "large" => random.decades(1.0e6, 1.0e12),
                "nice" => random.decades(1.0e-3, 1.0e6),
                "i32" => random.decades(4.0, 4.0e9),
                _ => random.decades(4.0, 1.0e6),
            };
            let min = match kind {
                "symmetric" => width * -0.5,
                "from-zero" => 0.0,
                _ => width * (random.unit() * 4.0 - 2.0),
            };
            let max = min + width;
            match kind {
                "i32" => {
                    let min = min.clamp(f64::from(i32::MIN), f64::from(i32::MAX) - width);
                    line(out, kind, min as i32, (min + width) as i32)?
                }
                "nice" => {
                    let config = RangeCalculationConfig::default();
                    let (min, max) = calculate_nice_range(min as f32, max as f32, config);
                    line(out, kind, min, max)?;
                }
                _ => line(out, kind, min as f32, max as f32)?,
            }
        }
    }
    Ok(())
}
