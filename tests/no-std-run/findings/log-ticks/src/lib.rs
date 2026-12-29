//! The ticks of logarithmic scales against the rule that README.md states: which
//! powers of the base have no tick. No allocator, no `std`.
#![no_std]

use core::fmt::{self, Write};
use core::hint::black_box;
use core::ops::Deref;

use embedded_charts::axes::scale::{LogarithmicScale, ScaleConfig, ScaleTransform};

const BASES: [(&str, f64); 3] = [("10", 10.0), ("2", 2.0), ("e", core::f32::consts::E as f64)];
const STARTS: [f64; 4] = [1.0, 0.001, 2.0, 0.025];
/// Lines of the survey: 9 widths for each base and start.
const SURVEY: usize = BASES.len() * STARTS.len() * 9;
/// Random ranges whose ticks have always fitted.
const KEPT: u32 = 3000;

/// `base^n` in `f64`, which rounds to the nearest `f32`.
fn power(base: f64, n: i32) -> f64 {
    let product = (0..n.abs()).fold(1.0, |product, _| product * base);
    if n < 0 {
        1.0 / product
    } else {
        product
    }
}

/// The powers of `base` inside the range, as `(first, last)` exponents.
fn powers(base: f64, min: f32, max: f32) -> (i32, i32) {
    let mut first = -40;
    while power(base, first) as f32 <= min.next_down() {
        first += 1;
    }
    let mut last = first - 1;
    while power(base, last + 1) as f32 <= max {
        last += 1;
    }
    (first, last)
}

fn close(a: f32, b: f64) -> bool {
    let difference = f64::from(a) / b - 1.0;
    (-1e-5..1e-5).contains(&difference)
}

fn get_ticks(base: f64, min: f32, max: f32) -> impl Deref<Target = [f32]> {
    LogarithmicScale::new(ScaleConfig::new(black_box(min), max), base as f32)
        .and_then(|scale| scale.get_ticks(5))
        .expect("the range is valid")
}

/// The number of ticks with all values 2 to 9 times a power below 1000.
fn all_values(min: f32, max: f32, (first, last): (i32, i32)) -> i32 {
    let between = (first - 1..=last.min(2))
        .flat_map(|n| (2..10).map(move |i| f64::from(i) * power(10.0, n)))
        .filter(|&value| {
            value >= f64::from(min) * 0.999_999 && value <= f64::from(max) * 1.000_001
        });
    last - first + 1 + between.count() as i32
}

/// One range: the exponents without a tick, or how the ticks lie.
fn survey(out: &mut impl Write, name: &str, base: f64, min: f32, max: f32) -> fmt::Result {
    let ticks = get_ticks(base, min, max);
    let (first, last) = powers(base, min, max);
    let has = |n: i32| ticks.iter().any(|&tick| close(tick, power(base, n)));
    let count = last - first + 1;
    // Every power, or every second, third, ... if more than 16 lie in the range
    let stride = (count + 15) / 16;
    let due = |n: i32| (n - first) % stride == 0;

    write!(
        out,
        "base {name} {min}..{max} powers {first}..{last}: {} ticks, ",
        ticks.len()
    )?;
    if (first..=last).all(|n| has(n) == due(n)) {
        let powers_only = ticks.len() as i32 == (count + stride - 1) / stride;
        let all = name == "10" && ticks.len() as i32 == all_values(min, max, (first, last));
        return match (stride, powers_only, all) {
            (1, true, _) => writeln!(out, "OK every power"),
            (1, _, true) => writeln!(out, "OK every power and all values between"),
            (_, true, _) => writeln!(out, "OK every {stride}. power"),
            _ => writeln!(out, "UNEXPECTED {:?}", &*ticks),
        };
    }
    write!(out, "MISSING")?;
    let mut n = first;
    while n <= last {
        let from = n;
        while n <= last && !has(n) {
            n += 1;
        }
        match n - from {
            0 => n += 1,
            1 => write!(out, " {from}")?,
            _ => write!(out, " {from}..{}", n - 1)?,
        }
    }
    writeln!(out)
}

/// A checksum of the bits of all ticks of `KEPT` random base 10, 2 and e ranges
/// that have at most 16 ticks by the old rule too. It must not depend on the
/// patch. Limits within 0.01 % of a power are left out: see README.md, "Limits".
fn kept(out: &mut impl Write) -> fmt::Result {
    let mut state = 0x2545_f491u32;
    let mut random = |below: u32| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state % below
    };
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let (mut ranges, mut ticks_seen) = (0, 0);
    while ranges < KEPT {
        let (name, base) = BASES[random(3) as usize];
        let min =
            ((1.0 + f64::from(random(9000)) / 1000.0) * power(10.0, random(12) as i32 - 6)) as f32;
        let factor = 1.0 + f64::from(random(9000)) / 1000.0;
        let max = (f64::from(min) * factor * power(10.0, random(4) as i32)) as f32;
        let (first, last) = powers(base, min, max);
        let near = |limit: f32| {
            (first - 1..=last + 1).any(|n| (f64::from(limit) / power(base, n) - 1.0).abs() < 1e-4)
        };
        let count = if name == "10" {
            all_values(min, max, (first, last))
        } else {
            last - first + 1
        };
        if min >= max || count > 16 || near(min) || near(max) {
            continue;
        }
        let ticks = get_ticks(base, min, max);
        for byte in ticks.iter().flat_map(|tick| tick.to_bits().to_le_bytes()) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
        hash = (hash ^ ticks.len() as u64).wrapping_mul(0x100_0000_01b3);
        ranges += 1;
        ticks_seen += ticks.len();
    }
    writeln!(
        out,
        "kept {ranges} ranges, {ticks_seen} ticks, checksum {hash:016x}"
    )
}

/// Bases near 1, whose exponents are beyond 2^24 and do not change when 1 is
/// added, and infinite limits: every call must return, with rising ticks inside
/// the range. A call that does not return is caught by the time limit of check.sh.
fn odd(out: &mut impl Write) -> fmt::Result {
    let (mut ranges, mut wrong) = (0, 0);
    let mut call = |base: f32, min: f32, max: f32| {
        ranges += 1;
        let Ok(scale) = LogarithmicScale::new(ScaleConfig::new(black_box(min), max), base) else {
            return; // refused, which is right too
        };
        let ticks = scale.get_ticks(5).expect("a scale has ticks");
        let rising = ticks.windows(2).all(|pair| pair[0] < pair[1]);
        wrong += i32::from(!rising || !ticks.iter().all(|tick| (min..=max).contains(tick)));
    };
    for base in [
        1.000_003_3,
        1.000_003_7,
        1.0f32.next_up(),
        1.0f32.next_down(),
    ] {
        for min in [1e-37f32, 1e-30, 0.5, 1.0, 1e30] {
            call(base, min, min * 1.000_000_1);
            call(base, min, min * 10.0);
        }
    }
    for base in [10.0, 2.0, 0.5, 1.000_003_3] {
        for min in [1e-30, 1.0, 1e5, 1e38] {
            call(base, min, f32::INFINITY);
        }
    }
    writeln!(out, "odd {ranges} ranges, {wrong} wrong")
}

/// Writes the backend, one line per range, the checksum, the count of the odd
/// ranges and a last line `done`.
pub fn report(out: &mut impl Write) -> fmt::Result {
    let backend = core::any::type_name_of_val(&embedded_charts::math::Math::backend());
    writeln!(out, "backend={backend}")?;
    for (name, base) in BASES {
        for min in STARTS {
            for decades in 1..=9 {
                let max = min * power(10.0, decades);
                survey(out, name, base, min as f32, max as f32)?;
            }
        }
    }
    kept(out)?;
    odd(out)?;
    writeln!(out, "done {SURVEY}")
}
