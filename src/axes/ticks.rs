//! Tick generation algorithms for axes.

use crate::axes::scale::LogPowers;
use crate::axes::traits::{
    distance, format_short, nice_decade_step, AxisValue, StepDigits, Tick, TickGenerator,
    EXACT_NUMBERS, NO_NUMBER,
};
use crate::math::floor_f32;
use heapless::Vec;

/// Linear tick generator that creates evenly spaced ticks
#[derive(Debug, Clone)]
pub struct LinearTickGenerator {
    /// Preferred number of ticks
    preferred_count: usize,
    /// Whether to include minor ticks
    include_minor_ticks: bool,
    /// Ratio of minor ticks to major ticks
    minor_tick_ratio: usize,
}

impl LinearTickGenerator {
    /// Create a new linear tick generator
    ///
    /// `preferred_count` is clamped to 2..=20.
    pub fn new(preferred_count: usize) -> Self {
        Self {
            preferred_count: preferred_count.clamp(2, 20),
            include_minor_ticks: false,
            minor_tick_ratio: 4,
        }
    }

    /// Enable minor ticks with the specified ratio
    ///
    /// They divide the whole axis, also the parts before the first and after
    /// the last major tick. If a list from
    /// [`generate_ticks`](TickGenerator::generate_ticks) has no room for all of
    /// them, it starts at the first major tick and ends early.
    ///
    /// # Arguments
    /// * `ratio` - Number of minor ticks between major ticks, clamped to 1..=10
    pub fn with_minor_ticks(mut self, ratio: usize) -> Self {
        self.include_minor_ticks = true;
        self.minor_tick_ratio = ratio.clamp(1, 10);
        self
    }

    /// Disable minor ticks
    pub fn without_minor_ticks(mut self) -> Self {
        self.include_minor_ticks = false;
        self
    }

    /// Calculate nice tick spacing for the given range. `target_count` is at
    /// least 2.
    fn calculate_nice_step<T: AxisValue>(min: T, max: T, target_count: usize) -> f32 {
        let range = distance(min, max);
        if range <= 0.0 || range.is_nan() {
            return 1.0; // Fallback to 1.0
        }

        let intervals = (target_count - 1) as f32;
        let rough_step = if range.is_finite() {
            // At least the smallest f32: a quotient of 0 would give step 1
            (range / intervals).max(f32::from_bits(1))
        } else {
            // The limits are more than f32::MAX apart: halve them first
            let step = (max.to_f32() / 2.0 - min.to_f32() / 2.0) / intervals * 2.0;
            if step.is_finite() {
                step
            } else {
                f32::MAX
            }
        };

        // A nice step in the decade of the rough step
        step_of::<T>(nice_decade_step(rough_step))
    }

    /// Iterate the ticks `generate_ticks` would return, in the same order,
    /// as `(value, is_major)` pairs, without building any buffer.
    ///
    /// The draw paths of [`crate::axes::LinearAxis`] use this so that no
    /// `heapless::Vec<Tick<T>, 32>` (about 1 KiB on a 32-bit target) sits on
    /// the stack while drawing. [`LinearTicks::label`] gives a major tick's
    /// label. Without that buffer `max_ticks` may be more than 32; at most 32
    /// of the ticks are major ones.
    pub(crate) fn ticks<T: AxisValue>(&self, min: T, max: T, max_ticks: usize) -> LinearTicks<T> {
        let cap = max_ticks.min(32);
        let all_majors = MajorTicks::new(min, max, self.preferred_count);
        let digits = match &all_majors {
            MajorTicks::Stepped { step, .. } => Some(StepDigits::new(*step)),
            MajorTicks::Fallback { .. } => None,
        };
        let kept_majors = if self.include_minor_ticks {
            all_majors.clone().take(cap).count()
        } else {
            0
        };
        let minors = if self.include_minor_ticks {
            MinorTicks::new(
                all_majors.clone(),
                min,
                max,
                self.minor_tick_ratio as i8,
                // Far more than the minor ticks of 32 major ones
                max_ticks.saturating_sub(kept_majors).min(u16::MAX.into()) as u16,
            )
        } else {
            None
        };
        let mut majors = all_majors.take(cap);
        let mut minors = minors;
        let next_major = majors.next();
        let next_minor = minors.as_mut().and_then(|m| m.next());
        LinearTicks {
            majors,
            minors,
            next_major,
            next_minor,
            number: 0,
            digits,
        }
    }

    /// The ticks of a list of at most `max_ticks` and at most 32 ticks. If not
    /// all fit, those before the first major tick do not take the places of
    /// those after it.
    fn listed_ticks<T: AxisValue>(&self, min: T, max: T, max_ticks: usize) -> LinearTicks<T> {
        let max_ticks = max_ticks.min(32);
        let mut ticks = self.ticks(min, max, max_ticks);
        if self.include_minor_ticks && self.ticks(min, max, usize::MAX).nth(max_ticks).is_some() {
            ticks.skip_first_minors();
        }
        ticks
    }
}

/// The nice step `step` as an axis of `T` can use it: an integer axis cannot
/// have steps below 1. 0 if `T` has neither the step nor 1.
fn step_of<T: AxisValue>(step: f32) -> f32 {
    let held = T::from_f32(step).to_f32();
    if held <= 0.0 {
        T::from_f32(1.0).to_f32()
    } else {
        // Not the smaller value of a type that ends below the step
        step.max(held)
    }
}

/// How many multiples of the step are tried for the major ticks of one axis.
const MAX_ITERATIONS: u8 = 128;

/// Major ticks of a [`LinearTickGenerator`], produced lazily: the value and
/// the number of the tick, which counts the steps from zero.
#[derive(Debug, Clone)]
enum MajorTicks<T> {
    /// The step was unusable: a tick at `min` and, if different, at `max`.
    Fallback { min: T, max: T, emitted: u8 },
    /// Evenly spaced ticks starting at the first step multiple below `min`.
    Stepped {
        /// Number of the first tick that is tried
        first: i32,
        min: T,
        max: T,
        step: f32,
        /// [`whole_inverse`] of `step`, for all ticks
        inverse: f32,
        iterations: u8,
        emitted: u8,
        /// The last tick that was returned
        last: Option<T>,
    },
}

impl<T: AxisValue> MajorTicks<T> {
    fn new(min: T, max: T, preferred_count: usize) -> Self {
        let mut step = LinearTickGenerator::calculate_nice_step(min, max, preferred_count);
        let mut best = Self::with_step(min, max, step);
        let mut best_count = 0;

        // A step can be rounded up so far that only one multiple of it (or
        // none) lies on the axis: 50 on -45..45. It is at most 2.5 times the
        // range, so the second smaller nice step fits twice.
        for _ in 0..3 {
            let ticks = Self::with_step(min, max, step);
            let count = ticks.clone().take(2).count();
            // Without two ticks, one is better than none
            if count > best_count {
                best = ticks;
                best_count = count;
            }
            // 0.35 of 1, 2, 5 or 10 rounds up to the next smaller nice step
            // and stays clear of the limits between the steps.
            let smaller = step_of::<T>(nice_decade_step(step * 0.35));
            // Not a step that `with_step` refuses, such as one an integer
            // axis cuts to 0: there the ticks would be `min` and `max`.
            if count < 2 && smaller < step && smaller > 0.0 {
                step = smaller;
            } else {
                break;
            }
        }
        best
    }

    fn with_step(min: T, max: T, mut step: f32) -> Self {
        // Safety check: a step that is zero, negative or not a number. A
        // small step is safe, the iterator tries a bounded number of ticks.
        if step <= 0.0 || !step.is_finite() {
            return Self::Fallback {
                min,
                max,
                emitted: 0,
            };
        }

        let first = match min.whole_value() {
            Some(whole) => whole.div_euclid(step as i32),
            None => {
                // In f32: the quotient easily exceeds the fixed-point range.
                // From 2^23 on it can be too large by its rounding, so the
                // search starts earlier.
                let first = floor_f32(min.to_f32() / step);
                if first.abs() < 1_073_741_824.0 {
                    let first = first as i32;
                    first - (first.unsigned_abs() >> 23) as i32
                } else {
                    // Only if both limits are the same f32: one tick there
                    step = min.to_f32().abs();
                    if first < 0.0 {
                        -1
                    } else {
                        1
                    }
                }
            }
        };
        Self::Stepped {
            first,
            min,
            max,
            step,
            inverse: whole_inverse(step),
            iterations: 0,
            emitted: 0,
            last: None,
        }
    }
}

/// Value of the tick with this number, `None` if `T` does not reach it. The
/// number comes back as [`NO_NUMBER`] if `T` holds another value instead: 255
/// for tick 5 of step 100 in a type that wraps a `u8`. `inverse` is the
/// [`whole_inverse`] of `step`.
fn tick_at<T: AxisValue>(min: T, number: i32, step: f32, inverse: f32) -> Option<(T, i32)> {
    if min.whole_value().is_some() {
        // Exact, also from 2^24 on, where f32 has only some whole numbers.
        // A step above the range of i32 has no tick but zero.
        if number != 0 && step >= 2_147_483_648.0 {
            return None;
        }
        Some((
            T::from_whole_value(number.checked_mul(step as i32)?)?,
            number,
        ))
    } else {
        // From 2^24 on, f32 skips numbers, but holds every multiple of 256
        let wanted = if number.unsigned_abs() < EXACT_NUMBERS {
            tick_value(number as f32, step, inverse)
        } else {
            let rest = number & 0xff;
            tick_value((number - rest) as f32, step, inverse)
                + tick_value(rest as f32, step, inverse)
        };
        let value = T::from_f32(wanted);
        let held = value.to_f32() == wanted;
        Some((value, if held { number } else { NO_NUMBER }))
    }
}

/// `index * step`, without adding up rounding errors. `inverse` is the
/// [`whole_inverse`] of `step`.
///
/// A nice step below 1 is one over an integer (0.5, 0.2, 0.1, 0.05, ...). Down
/// to a step of 1e-10, `f32` holds that integer exactly, so the division gives
/// the `f32` nearest to the decimal value: tick 3 of step 0.1 is `0.3`, and the
/// last tick is not lost to a sum just above `max`.
fn tick_value(index: f32, step: f32, inverse: f32) -> f32 {
    // As bits: a float comparison is a call without an FPU
    if inverse.to_bits() != 0 {
        index / inverse
    } else {
        index * step
    }
}

/// The integer that a step below 1 is one over, for [`tick_value`]; 0 if there
/// is none.
fn whole_inverse(step: f32) -> f32 {
    if step < 1.0 {
        let inverse = floor_f32(1.0 / step + 0.5);
        // The inverse of a step below about 3e-39 is not finite
        if inverse.is_finite() {
            return inverse;
        }
    }
    0.0
}

impl<T: AxisValue> Iterator for MajorTicks<T> {
    /// `(value, number)`
    type Item = (T, i32);

    fn next(&mut self) -> Option<(T, i32)> {
        match self {
            Self::Fallback { min, max, emitted } => {
                let value = match *emitted {
                    0 => *min,
                    1 if min.to_f32() != max.to_f32() => *max,
                    _ => return None,
                };
                *emitted += 1;
                Some((value, 0))
            }
            Self::Stepped {
                first,
                min,
                max,
                step,
                inverse,
                iterations,
                emitted,
                last,
            } => {
                // Safety limits: at most 32 ticks and a bounded search
                while *emitted < 32 && *iterations < MAX_ITERATIONS {
                    let number = first.saturating_add(i32::from(*iterations));
                    *iterations += 1;
                    let Some((value, number)) = tick_at(*min, number, *step, *inverse) else {
                        continue;
                    };
                    // Compared as `T`: from 2^24 on, an `i32` limit and its
                    // `f32` differ
                    if value > *max {
                        break;
                    }
                    // A step finer than the values of `T` can repeat a value
                    let repeated = last.is_some_and(|last| value <= last);
                    if value >= *min && !repeated {
                        *last = Some(value);
                        *emitted += 1;
                        return Some((value, number));
                    }
                }
                None
            }
        }
    }
}

/// Minor tick values between the major ticks, before the first and after the
/// last one, produced lazily.
#[derive(Debug, Clone)]
struct MinorTicks<T> {
    /// The major ticks after `next_tick`
    majors: MajorTicks<T>,
    /// The major tick the minor ticks are counted from
    tick: T,
    /// The major tick that ends the current window, `None` after the last one
    next_tick: Option<T>,
    /// The last value produced in the current window, or the major tick that
    /// starts it; `None` before the first minor tick of the axis
    last: Option<T>,
    /// Number of the next minor tick, counted from `tick`: `-ratio..=-1`
    /// before the first major tick, `1..=ratio` after each one
    index: i8,
    ratio: i8,
    /// How many more minor ticks may be produced
    remaining: u16,
    minor_step: f32,
    min: T,
    max: T,
}

impl<T: AxisValue> MinorTicks<T> {
    fn new(mut majors: MajorTicks<T>, min: T, max: T, ratio: i8, limit: u16) -> Option<Self> {
        let (tick, _) = majors.next()?;
        let (second, _) = majors.clone().next()?;
        // The step between the first two major ticks sets the minor step
        let major_step = distance(tick, second);
        Some(Self {
            majors,
            tick,
            next_tick: Some(tick),
            last: None,
            index: -ratio,
            ratio,
            minor_step: major_step / f32::from(ratio + 1),
            min,
            max,
            remaining: limit,
        })
    }

    /// `value` as a `T`, or `None` if it lies outside the axis, which only a
    /// tick at one of the two ends can. A sum that passes a limit only by its
    /// rounding is that limit: 0.8 + 0.1 on an axis that ends at 0.9.
    fn fitted(&self, value: f32) -> Option<T> {
        let limit = if self.last.is_none() {
            self.min
        } else if self.next_tick.is_none() {
            self.max
        } else {
            return Some(T::from_f32(value));
        };
        let outside = if self.last.is_none() {
            limit.to_f32() - value
        } else {
            value - limit.to_f32()
        };
        if outside > self.minor_step * 0.01 {
            None
        } else if outside > 0.0 {
            Some(limit)
        } else {
            Some(T::from_f32(value))
        }
    }
}

impl<T: AxisValue> Iterator for MinorTicks<T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        while self.remaining > 0 {
            if self.index == 0 || self.index > self.ratio {
                // Move to the window after the next major tick
                self.tick = self.next_tick?;
                self.next_tick = self.majors.next().map(|(tick, _)| tick);
                self.last = Some(self.tick);
                self.index = 1;
            }
            let offset = self.minor_step * f32::from(self.index);
            self.index += 1;

            let value = match self.tick.whole_value() {
                Some(whole) => whole
                    .checked_add(floor_f32(offset + 0.5) as i32)
                    .and_then(T::from_whole_value),
                None => self.fitted(self.tick.to_f32() + offset),
            };
            // Only a value of `T` on the axis, before the next major tick and
            // after the last minor tick: rounding to `T` can make a minor
            // tick equal to its neighbour (0.4 and 0.8 on an `i32` axis)
            let Some(value) = value else {
                // After the last major tick, no other minor tick fits either
                self.next_tick?;
                continue;
            };
            let after = self.last.map_or(value >= self.min, |last| value > last);
            let before = self
                .next_tick
                .map_or(value <= self.max, |next| value < next);
            if after && before {
                self.last = Some(value);
                self.remaining -= 1;
                return Some(value);
            }
        }
        None
    }
}

/// Ticks of a [`LinearTickGenerator`] in drawing order: major and minor
/// ticks merged by value, a major tick first when values are equal.
///
/// Both inputs are non-decreasing, so this merge yields the same sequence as
/// appending the minor ticks to the major ticks and stable-sorting by value.
#[derive(Debug, Clone)]
pub(crate) struct LinearTicks<T> {
    majors: core::iter::Take<MajorTicks<T>>,
    minors: Option<MinorTicks<T>>,
    next_major: Option<(T, i32)>,
    next_minor: Option<T>,
    /// Number of the major tick that was returned last
    number: i32,
    /// Digits of the major step, if the ticks are multiples of one
    digits: Option<StepDigits>,
}

impl<T: AxisValue> LinearTicks<T> {
    /// Leave out the minor ticks before the first major one, for others.
    fn skip_first_minors(&mut self) {
        if let (Some((major, _)), Some(minors)) = (self.next_major, &mut self.minors) {
            while self.next_minor.is_some_and(|minor| minor < major) {
                minors.remaining += 1;
                self.next_minor = minors.next();
            }
        }
    }

    /// Label of the major tick `value`, which `next` has just returned.
    pub(crate) fn label(&self, value: T) -> heapless::String<16> {
        match self.digits {
            Some(digits) => digits.tick_label(value, self.number),
            None => value.format(),
        }
    }
}

impl<T: AxisValue> Iterator for LinearTicks<T> {
    /// `(value, is_major)`
    type Item = (T, bool);

    fn next(&mut self) -> Option<(T, bool)> {
        let take_minor = match (self.next_major, self.next_minor) {
            (None, None) => return None,
            (Some(_), None) => false,
            (None, Some(_)) => true,
            (Some((major, _)), Some(minor)) => major > minor,
        };
        if take_minor {
            let value = self.next_minor?;
            self.next_minor = self.minors.as_mut().and_then(|m| m.next());
            Some((value, false))
        } else {
            let (value, number) = self.next_major?;
            self.number = number;
            self.next_major = self.majors.next();
            Some((value, true))
        }
    }
}

impl<T: AxisValue> TickGenerator<T> for LinearTickGenerator {
    fn generate_ticks(&self, min: T, max: T, max_ticks: usize) -> Vec<Tick<T>, 32> {
        let mut all_ticks = Vec::new();
        let mut ticks = self.listed_ticks(min, max, max_ticks);
        while let Some((value, is_major)) = ticks.next() {
            let tick = if is_major {
                Tick::major(value, ticks.label(value).as_str())
            } else {
                Tick::minor(value)
            };
            let _ = all_ticks.push(tick);
        }
        all_ticks
    }

    fn preferred_tick_count(&self) -> usize {
        self.preferred_count
    }

    fn set_preferred_tick_count(&mut self, count: usize) {
        self.preferred_count = count.clamp(2, 20);
    }

    /// Without formatting any label.
    fn __tick_values(&self, min: T, max: T, max_ticks: usize) -> impl Iterator<Item = (T, bool)> {
        self.listed_ticks(min, max, max_ticks)
    }
}

/// Custom tick generator that allows manual specification of tick positions
#[derive(Debug, Clone)]
pub struct CustomTickGenerator<T> {
    /// Manually specified tick positions
    ticks: Vec<Tick<T>, 32>,
}

impl<T: Copy> CustomTickGenerator<T> {
    /// Create a new custom tick generator
    pub fn new() -> Self {
        Self { ticks: Vec::new() }
    }

    /// Add a major tick at the specified value with a label
    ///
    /// The generator holds 32 ticks, major and minor together; further ones are
    /// ignored. A label longer than 16 bytes is dropped, not shortened.
    pub fn add_major_tick(mut self, value: T, label: &str) -> Self {
        if self.ticks.len() < 32 {
            let _ = self.ticks.push(Tick::major(value, label));
        }
        self
    }

    /// Add a minor tick at the specified value
    ///
    /// The generator holds 32 ticks, major and minor together; further ones are
    /// ignored.
    pub fn add_minor_tick(mut self, value: T) -> Self {
        if self.ticks.len() < 32 {
            let _ = self.ticks.push(Tick::minor(value));
        }
        self
    }

    /// Clear all ticks
    pub fn clear(&mut self) {
        self.ticks.clear();
    }
}

impl<T: Copy + PartialOrd> TickGenerator<T> for CustomTickGenerator<T> {
    fn generate_ticks(&self, min: T, max: T, max_ticks: usize) -> Vec<Tick<T>, 32> {
        let mut result = Vec::new();

        for tick in &self.ticks {
            if tick.value >= min && tick.value <= max && result.len() < max_ticks.min(32) {
                let _ = result.push(tick.clone());
            }
        }

        result
    }

    fn preferred_tick_count(&self) -> usize {
        self.ticks.len()
    }

    fn set_preferred_tick_count(&mut self, _count: usize) {
        // Custom tick generator ignores preferred count
    }
}

impl<T: Copy> Default for CustomTickGenerator<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Logarithmic tick generator for logarithmic scales
///
/// The major ticks are the whole powers of the base inside the limits. A limit
/// that misses a power only by a rounding error is that tick. If there are more
/// powers than `max_ticks`, or than 32, only those whose exponent is a multiple
/// of 2, 3, ... are returned, evenly over the whole range. Minor ticks are
/// added only after [`with_minor_ticks`](Self::with_minor_ticks).
///
/// There are no ticks if `min` is not positive and finite, if `max` is below
/// `min` or NaN, or if `max_ticks` is 0, and no major ticks if no power lies
/// inside the limits.
#[derive(Debug, Clone)]
pub struct LogTickGenerator {
    /// Base of the logarithm (typically 10)
    base: f32,
    /// Whether to include minor ticks
    include_minor_ticks: bool,
}

impl LogTickGenerator {
    /// Create a new logarithmic tick generator with base 10
    pub fn new() -> Self {
        Self {
            base: 10.0,
            include_minor_ticks: false,
        }
    }

    /// Create a logarithmic tick generator with a custom base
    ///
    /// A base below 2, or NaN, is replaced by 2. With an infinite base the
    /// only tick is the one at 1.
    pub fn with_base(base: f32) -> Self {
        Self {
            base: base.max(2.0),
            include_minor_ticks: false,
        }
    }

    /// Add unlabelled minor ticks at the whole multiples of each power that
    /// are below the next one: 2, 3, ... 9, 20, 30, ... for base 10. Base 2
    /// has none, and neither have bases above 32.
    ///
    /// The major ticks are the same with and without minor ticks. Minor
    /// ticks get the room the major ticks leave in `max_ticks` and in the
    /// list of 32; if not all fit, those at the upper end are left out. There
    /// are none if not every power in the range is a major tick.
    pub fn with_minor_ticks(mut self) -> Self {
        self.include_minor_ticks = true;
        self
    }
}

impl TickGenerator<f32> for LogTickGenerator {
    fn generate_ticks(&self, min: f32, max: f32, max_ticks: usize) -> Vec<Tick<f32>, 32> {
        let mut ticks = Vec::new();

        // Logarithmic scales need positive values; the comparisons are false
        // for NaN
        if !(min > 0.0 && min.is_finite() && min <= max) || max_ticks == 0 {
            return ticks;
        }

        // The rule of `LogarithmicScale::get_ticks`: the same powers with
        // every maths backend, thinned over the whole range if necessary
        let powers = LogPowers::new(self.base, min, max);
        let limit = max_ticks.min(32);

        // Minor ticks get the room that the major ticks leave, so that no
        // major tick is lost when the list is full
        let mut room = 0;
        let mut minors = None;
        if self.include_minor_ticks {
            room = limit.saturating_sub(powers.thinned(limit).count());
            minors = Some(powers.multiples(limit));
        }
        let mut minors = minors.into_iter().flatten().peekable();
        let mut push_minor = |ticks: &mut Vec<Tick<f32>, 32>, value: f32| {
            // A multiple at a limit can repeat the tick before it
            if room > 0 && ticks.last().is_none_or(|last| last.value < value) {
                room -= 1;
                let _ = ticks.push(Tick::minor(value));
            }
        };

        // `LogPowers` takes an infinite base for 2^128, so it also gives the
        // power 2^-128, which is no tick
        let real = |&value: &f32| value > 0.5 || self.base.is_finite();
        for value in powers.thinned(limit).filter(real) {
            while let Some(minor) = minors.next_if(|&minor| minor <= value) {
                if minor < value {
                    push_minor(&mut ticks, minor);
                }
            }

            let label = if (1000.0..1.0e11).contains(&value) {
                let mut label = ((value / 1000.0) as i32).format();
                let _ = label.push('k');
                label
            } else if (1.0..1000.0).contains(&value) {
                (value as i32).format()
            } else {
                format_short(value)
            };

            let _ = ticks.push(Tick {
                value,
                is_major: true,
                label: Some(label),
            });
        }
        for minor in minors {
            push_minor(&mut ticks, minor);
        }

        ticks
    }

    fn preferred_tick_count(&self) -> usize {
        5
    }

    fn set_preferred_tick_count(&mut self, _count: usize) {
        // Log tick generator doesn't use preferred count in the same way
    }
}

impl Default for LogTickGenerator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{Math, NumericConversion};

    #[test]
    fn test_linear_tick_generator() {
        let generator = LinearTickGenerator::new(5);
        let ticks = generator.generate_ticks(0.0f32, 10.0f32, 10);

        assert!(!ticks.is_empty());
        assert!(ticks.len() <= 10);

        // Check that ticks are in ascending order
        for window in ticks.windows(2) {
            if let [tick1, tick2] = window {
                assert!(tick1.value <= tick2.value);
            }
        }
    }

    #[test]
    fn test_linear_tick_generator_with_minor_ticks() {
        let generator = LinearTickGenerator::new(3).with_minor_ticks(2);
        let ticks = generator.generate_ticks(0.0f32, 10.0f32, 20);

        assert!(!ticks.is_empty());

        let major_count = ticks.iter().filter(|t| t.is_major).count();
        let minor_count = ticks.iter().filter(|t| !t.is_major).count();

        assert!(major_count > 0);
        assert!(minor_count > 0);
    }

    #[test]
    fn test_custom_tick_generator() {
        let generator = CustomTickGenerator::new()
            .add_major_tick(0.0, "Start")
            .add_major_tick(5.0, "Middle")
            .add_major_tick(10.0, "End")
            .add_minor_tick(2.5);

        let ticks = generator.generate_ticks(0.0f32, 10.0f32, 10);
        assert_eq!(ticks.len(), 4);

        let major_count = ticks.iter().filter(|t| t.is_major).count();
        assert_eq!(major_count, 3);
    }

    #[test]
    fn test_log_tick_generator() {
        let generator = LogTickGenerator::new();
        let ticks = generator.generate_ticks(1.0f32, 1000.0f32, 10);

        assert!(!ticks.is_empty());

        // All ticks should be major for log scale
        assert!(ticks.iter().all(|t| t.is_major));

        // Values should be powers of 10
        for tick in &ticks {
            let value_num = tick.value.to_number();
            let log_value = f32::from_number(Math::log10(value_num));
            assert!((log_value.round() - log_value).abs() < 0.001);
        }
    }

    /// Ranges far outside I16F16's ±32768 and steps far below 1 used to
    /// panic with an arithmetic overflow under the fixed-point, integer and
    /// cordic backends.
    #[test]
    fn test_linear_ticks_extreme_ranges_do_not_overflow() {
        let generator = LinearTickGenerator::new(5).with_minor_ticks(4);
        for &(min, max) in &[
            (0.0f32, 10.0f32),
            (0.0, 0.01),
            (-0.5, 0.5),
            (0.0, 100_000.0),
            (-50_000.0, 50_000.0),
            (99_990.0, 100_010.0),
            (-1.0e7, 1.0e7),
        ] {
            let ticks = generator.generate_ticks(min, max, 32);
            assert!(!ticks.is_empty(), "no ticks for {min}..{max}");
            for tick in &ticks {
                assert!(tick.value >= min && tick.value <= max);
            }
        }

        for &(min, max) in &[(0i32, 10i32), (0, 100_000), (-1_000_000, 1_000_000)] {
            let ticks = generator.generate_ticks(min, max, 32);
            assert!(!ticks.is_empty(), "no ticks for {min}..{max}");
            for tick in &ticks {
                assert!(tick.value >= min && tick.value <= max);
            }
        }
    }

    #[test]
    fn test_log_ticks_extreme_ranges_do_not_panic() {
        let generator = LogTickGenerator::new().with_minor_ticks();
        for &(min, max) in &[
            (1.0f32, 1000.0f32),
            (0.001, 1.0e9),
            (1.0e-6, 1.0e-3),
            (1.0e20, 1.0e30),
            (f32::MIN_POSITIVE, f32::MAX),
            (1.0, f32::INFINITY),
        ] {
            let ticks = generator.generate_ticks(min, max, 32);
            for tick in &ticks {
                assert!(tick.value >= min && tick.value <= max);
            }
        }
    }

    // The no-backend fallback gives different nice steps.
    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    #[test]
    fn test_nice_step_decades() {
        // Exact on every backend for ranges the backend can represent.
        // The decade comes from `Math::log10` and `Math::pow`, which the
        // no-backend fallback stubs (`log10` is 0, `pow` handles only
        // exponents 0..=2), so it cannot land the right decade; gate the
        // exact expectations to an active backend.
        #[cfg(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "integer-math",
            feature = "cordic-math"
        ))]
        {
            assert_eq!(f32::nice_step(7.3), 10.0);
            assert_eq!(f32::nice_step(42.0), 50.0);
            assert_eq!(f32::nice_step(150.0), 200.0);
            assert_eq!(i32::nice_step(73), 100);
            assert_eq!(i32::nice_step(1_500), 2_000);
        }
        // Beyond I16F16's range: no overflow, and still a positive step.
        // This also holds on the no-backend fallback.
        assert!(f32::nice_step(1.0e6) > 0.0);
        assert!(i32::nice_step(i32::MIN) > 0);
    }
}
