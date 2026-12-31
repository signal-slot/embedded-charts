//! A small random test of the ticks and labels of linear axes.
//!
//! The seeds are fixed, so every run and every maths backend sees the same
//! cases. A failure names the number of failing cases and the one with the
//! shortest text.

use embedded_charts::axes::{
    traits::{Tick, TickGenerator},
    LinearTickGenerator,
};
use std::fmt::Debug;

/// Cases per test
const CASES: usize = 20_000;

/// See [`f32_labels_differ`]: just above the smallest normal `f32`
const SMALLEST_DISTINCT: f32 = 1.2e-38;

/// See [`f32_labels_read_back`]
const NARROWEST_EXACT: f32 = 1e-36;

/// SplitMix64
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// An integer in `-n..=n`
    fn within(&mut self, n: u32) -> i32 {
        self.below(2 * u64::from(n) + 1) as i32 - n as i32
    }

    /// A magnitude `m * 10^e` with `e` in `low..=high`, of either sign
    fn magnitude(&mut self, low: i32, high: i32) -> f32 {
        let exponent = low + self.below((high - low + 1) as u64) as i32;
        let value = f64::from(self.within(1_000_000)) / 1e5 * 10f64.powi(exponent);
        value.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32
    }
}

/// The place of `value` in the order of all finite `f32`
fn ordinal(value: f32) -> i64 {
    let magnitude = i64::from(value.to_bits() & 0x7fff_ffff);
    if value.is_sign_negative() {
        -magnitude
    } else {
        magnitude
    }
}

/// The `f32` that many places after `value`
fn steps_from(value: f32, steps: i64) -> f32 {
    let max = ordinal(f32::MAX);
    let place = (ordinal(value) + steps).clamp(-max, max);
    let magnitude = f32::from_bits(place.unsigned_abs() as u32);
    if place < 0 {
        -magnitude
    } else {
        magnitude
    }
}

/// Distance from `|value|` to the next `f32` away from zero
fn spacing(value: f32) -> f64 {
    let magnitude = value.abs().min(steps_from(f32::MAX, -1));
    f64::from(steps_from(magnitude, 1)) - f64::from(magnitude)
}

/// The limits and settings of one axis
#[derive(Debug, Clone, Copy)]
struct Case<T> {
    min: T,
    max: T,
    /// Preferred tick count
    count: usize,
    /// Minor ticks between two major ticks, 0 for none
    minor: usize,
    max_ticks: usize,
}

impl<T: Copy + PartialOrd> Case<T> {
    fn new(random: &mut Random, a: T, b: T) -> Self {
        let (min, max) = if a < b { (a, b) } else { (b, a) };
        let minor = random.below(2) * (1 + random.below(10));
        let max_ticks = if random.below(4) == 0 {
            1 + random.below(32)
        } else {
            32
        };
        Self {
            min,
            max,
            count: 1 + random.below(32) as usize,
            minor: minor as usize,
            max_ticks: max_ticks as usize,
        }
    }

    fn generator(&self) -> LinearTickGenerator {
        let generator = LinearTickGenerator::new(self.count);
        if self.minor > 0 {
            generator.with_minor_ticks(self.minor)
        } else {
            generator
        }
    }
}

/// Limits as people write them: short decimals such as -0.25..12 or 0..5000
fn ordinary_f32(random: &mut Random) -> Case<f32> {
    loop {
        let scale = 10f64.powi(random.below(9) as i32 - 4);
        let mut limit = || (f64::from(random.within(1000)) * scale) as f32;
        let (a, b) = (limit(), limit());
        if a != b {
            return Case::new(random, a, b);
        }
    }
}

/// Any finite limits: ordinary ones, narrow ones, huge and tiny ones
fn any_f32(random: &mut Random) -> Case<f32> {
    loop {
        let (a, b) = match random.below(8) {
            0 => return ordinary_f32(random),
            1 => (
                f32::from_bits(random.next() as u32),
                f32::from_bits(random.next() as u32),
            ),
            2 => (random.magnitude(-45, 37), random.magnitude(-45, 37)),
            // A few f32 steps wide
            3 => {
                let a = random.magnitude(-12, 37);
                (a, steps_from(a, 1 + random.below(200) as i64))
            }
            // Narrow and far from zero
            4 => {
                let a = random.magnitude(-3, 12);
                let part = 1.0 / (1u64 << random.below(24)) as f32;
                (a, a + a.abs() * part)
            }
            // At the ends of f32
            5 => (
                random.within(1000) as f32 * (f32::MAX / 1000.0),
                random.within(1000) as f32 * (f32::MAX / 1000.0),
            ),
            // Below the smallest normal f32
            6 => (
                steps_from(0.0, i64::from(random.within(0x7f_ffff))),
                steps_from(0.0, i64::from(random.within(0x7f_ffff))),
            ),
            _ => (0.0, random.magnitude(-15, 37)),
        };
        if a.is_finite() && b.is_finite() && a != b {
            return Case::new(random, a, b);
        }
    }
}

/// Whole limits that `f32` holds exactly, up to 2^24
fn ordinary_i32(random: &mut Random) -> Case<i32> {
    loop {
        let limit = match random.below(3) {
            0 => 10,
            1 => 1000,
            _ => 1 << 24,
        };
        let (a, b) = (random.within(limit), random.within(limit));
        if a != b {
            return Case::new(random, a, b);
        }
    }
}

/// Any limits, including those at the ends of `i32`
fn any_i32(random: &mut Random) -> Case<i32> {
    loop {
        let (a, b) = match random.below(6) {
            0 => return ordinary_i32(random),
            1 => (random.next() as i32, random.next() as i32),
            2 => {
                let a = random.next() as i32;
                (a, a.saturating_add(1 + random.below(1000) as i32))
            }
            3 => {
                let a = i32::MAX - random.below(1000) as i32;
                (a, i32::MAX - random.below(3) as i32)
            }
            4 => {
                let a = i32::MIN + random.below(1000) as i32;
                (a, i32::MIN + random.below(3) as i32)
            }
            _ => (i32::MIN + random.below(3) as i32, random.next() as i32),
        };
        if a != b {
            return Case::new(random, a, b);
        }
    }
}

/// What a test requires of the ticks of one axis
type Property<T> = fn(&Case<T>, &[Tick<T>]) -> Result<(), String>;

/// Run `property` on the ticks of `CASES` random axes.
#[track_caller]
fn check<T: Copy + Debug>(
    seed: u64,
    case: fn(&mut Random) -> Case<T>,
    ticks: fn(&Case<T>) -> Vec<Tick<T>>,
    property: Property<T>,
) {
    let mut random = Random(seed);
    let mut failures = 0;
    let mut shortest: Option<String> = None;
    for _ in 0..CASES {
        let case = case(&mut random);
        if let Err(reason) = property(&case, &ticks(&case)) {
            failures += 1;
            let text = format!("{case:?}: {reason}");
            if shortest.as_ref().is_none_or(|old| text.len() < old.len()) {
                shortest = Some(text);
            }
        }
    }
    if let Some(text) = shortest {
        panic!("{failures} of {CASES} cases fail, for example {text}");
    }
}

fn f32_ticks(case: &Case<f32>) -> Vec<Tick<f32>> {
    let ticks = case
        .generator()
        .generate_ticks(case.min, case.max, case.max_ticks);
    ticks.iter().cloned().collect()
}

fn i32_ticks(case: &Case<i32>) -> Vec<Tick<i32>> {
    let ticks = case
        .generator()
        .generate_ticks(case.min, case.max, case.max_ticks);
    ticks.iter().cloned().collect()
}

fn values<T: Copy>(ticks: &[Tick<T>]) -> Vec<T> {
    ticks.iter().map(|tick| tick.value).collect()
}

/// `(value, label)` of the major ticks
fn major_labels<T: Copy + Debug>(ticks: &[Tick<T>]) -> Result<Vec<(T, &str)>, String> {
    ticks
        .iter()
        .filter(|tick| tick.is_major)
        .map(|tick| match &tick.label {
            Some(label) => Ok((tick.value, label.as_str())),
            None => Err(format!("no label at {:?}", tick.value)),
        })
        .collect()
}

/// At most `max_ticks` ticks, inside the limits and strictly ascending. A
/// value that is not finite is never inside the limits.
fn ascend_inside<T: Copy + PartialOrd + Debug>(
    case: &Case<T>,
    ticks: &[Tick<T>],
) -> Result<(), String> {
    let inside = |tick: &Tick<T>| tick.value >= case.min && tick.value <= case.max;
    let ascending = ticks.windows(2).all(|pair| pair[0].value < pair[1].value);
    if ticks.len() <= case.max_ticks && ascending && ticks.iter().all(inside) {
        Ok(())
    } else {
        Err(format!("ticks {:?}", values(ticks)))
    }
}

/// Every minor tick has a major tick on both sides, differs from both and has
/// no label. Minor ticks appear only when asked for.
fn minor_between_major<T: Copy + PartialOrd + Debug>(
    case: &Case<T>,
    ticks: &[Tick<T>],
) -> Result<(), String> {
    for (index, tick) in ticks.iter().enumerate() {
        if tick.is_major {
            continue;
        }
        let before = ticks[..index].iter().rev().find(|other| other.is_major);
        let after = ticks[index + 1..].iter().find(|other| other.is_major);
        let between = matches!(
            (before, after),
            (Some(low), Some(high)) if low.value < tick.value && tick.value < high.value
        );
        if case.minor == 0 || tick.label.is_some() || !between {
            return Err(format!(
                "minor tick {:?} in {:?}",
                tick.value,
                values(ticks)
            ));
        }
    }
    Ok(())
}

/// Two major ticks, if `max_ticks` leaves room for them
fn two_major<T: Copy + Debug>(case: &Case<T>, ticks: &[Tick<T>]) -> Result<(), String> {
    let majors = ticks.iter().filter(|tick| tick.is_major).count();
    if majors >= case.max_ticks.min(2) {
        Ok(())
    } else {
        Err(format!("ticks {:?}", values(ticks)))
    }
}

/// Every major label of an `f32` axis is a number, and within six significant
/// digits (or one `f32` step) of its tick.
///
/// The closeness is not required on an axis narrower than [`NARROWEST_EXACT`].
/// There the tick step can lie below the smallest normal `f32`, where it has
/// few digits: the ticks drift from the round numbers that the labels show.
fn f32_labels_read_back(case: &Case<f32>, ticks: &[Tick<f32>]) -> Result<(), String> {
    for (value, label) in major_labels(ticks)? {
        let allowed = if case.max - case.min < NARROWEST_EXACT {
            f64::INFINITY
        } else {
            5.1e-6 * f64::from(value.abs()) + spacing(value)
        };
        match label.parse::<f64>() {
            Ok(shown) if (shown - f64::from(value)).abs() <= allowed => {}
            _ => return Err(format!("{value:e} reads {label:?}")),
        }
    }
    Ok(())
}

/// Neighbouring major ticks have different labels, however close they are.
///
/// Not required if both limits are below [`SMALLEST_DISTINCT`], where `f32`
/// has fewer digits.
fn f32_labels_differ(case: &Case<f32>, ticks: &[Tick<f32>]) -> Result<(), String> {
    if case.min.abs().max(case.max.abs()) < SMALLEST_DISTINCT {
        return Ok(());
    }
    for pair in major_labels(ticks)?.windows(2) {
        let [(low, low_label), (high, high_label)] = [pair[0], pair[1]];
        if low_label == high_label {
            return Err(format!("{low:e} and {high:e} both read {low_label:?}"));
        }
    }
    Ok(())
}

/// The label of a major tick of an `i32` axis is the number itself, so
/// neighbouring labels always differ.
fn i32_labels_are_exact(_: &Case<i32>, ticks: &[Tick<i32>]) -> Result<(), String> {
    for (value, label) in major_labels(ticks)? {
        if label.parse() != Ok(value) {
            return Err(format!("{value} reads {label:?}"));
        }
    }
    Ok(())
}

#[test]
fn f32_ticks_ascend_inside_the_limits() {
    check(1, any_f32, f32_ticks, ascend_inside);
}

#[test]
fn f32_minor_ticks_lie_between_major_ticks() {
    check(2, any_f32, f32_ticks, minor_between_major);
}

#[test]
fn f32_axes_with_ordinary_limits_have_two_ticks() {
    check(3, ordinary_f32, f32_ticks, two_major);
}

#[test]
fn f32_labels_read_back_as_their_ticks() {
    check(4, any_f32, f32_ticks, f32_labels_read_back);
}

#[test]
fn f32_neighbouring_labels_differ() {
    check(5, any_f32, f32_ticks, f32_labels_differ);
}

#[test]
fn i32_ticks_ascend_inside_the_limits() {
    check(6, any_i32, i32_ticks, ascend_inside);
}

#[test]
fn i32_minor_ticks_lie_between_major_ticks() {
    check(7, any_i32, i32_ticks, minor_between_major);
}

#[test]
fn i32_axes_with_ordinary_limits_have_two_ticks() {
    check(8, ordinary_i32, i32_ticks, two_major);
}

#[test]
fn i32_labels_are_the_numbers_of_their_ticks() {
    check(9, any_i32, i32_ticks, i32_labels_are_exact);
}
