//! Simplified animation system with external timeline control.
//!
//! This module provides a streamlined animation system based on a 0-100 progress model
//! where applications control the timeline externally. The design eliminates complex
//! internal state management in favor of stateless, on-demand interpolation.

use crate::error::ChartResult;
use crate::time::{Milliseconds, TimeProvider};

/// Animation progress value (0-100).
///
/// This represents the completion percentage of an animation, where:
/// - 0 = animation start
/// - 100 = animation complete
/// - Values in between represent partial completion
pub type Progress = u8;

/// Animation easing functions for smooth transitions.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EasingFunction {
    /// Linear interpolation (no easing).
    Linear,
    /// Ease in (slow start).
    EaseIn,
    /// Ease out (slow end).
    EaseOut,
    /// Ease in-out (slow start and end).
    EaseInOut,
}

impl EasingFunction {
    /// Apply the easing function to a linear progress value (0.0 to 1.0).
    pub fn apply(self, t: f32) -> f32 {
        match self {
            EasingFunction::Linear => t,
            EasingFunction::EaseIn => t * t,
            EasingFunction::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            EasingFunction::EaseInOut => {
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    1.0 - 2.0 * (1.0 - t) * (1.0 - t)
                }
            }
        }
    }
}

/// Trait for types that can be interpolated between two values.
///
/// # Data sets of different length
///
/// The implementations for data series and `heapless::Vec` pair the elements
/// of the two inputs by index and **keep only the shorter length**. The extra
/// elements of the longer input are dropped at every progress value, including
/// 0.0 and 1.0 (progress 0 and 100 of an animator), so the end of an animation
/// is not necessarily equal to the target. An interpolated series has no label,
/// even if both inputs have one.
///
/// # End values and non-finite values
///
/// The implementations in this module give exactly the target at progress 1.0.
/// Their `f32` values (including point coordinates, series and `heapless::Vec`
/// elements) are also exactly `self` at progress 0.0, and finite ends give no
/// NaN between them, however far apart they are.
///
/// A NaN or infinite `f32` end is still returned as is at 0.0 (`self`) and 1.0
/// (`other`). Strictly between, the result is NaN if either end is NaN, if
/// `self` is infinite or if both ends are; with a finite `self` and an infinite
/// `other` it is that infinity.
pub trait Interpolatable: Clone {
    /// Interpolate between two values with the given progress (0.0 to 1.0).
    fn interpolate(self, other: Self, progress: f32) -> Option<Self>;

    /// Interpolate between `self` and `other` into `out`, borrowing both inputs.
    ///
    /// Writes the same value [`interpolate`](Self::interpolate) would return
    /// into `out` and returns `true`, or returns `false` where `interpolate`
    /// returns `None` (`out` is then left in an unspecified but valid state).
    ///
    /// The default implementation clones both inputs and calls `interpolate`.
    /// Large containers (series, `heapless::Vec`) override it to write the
    /// result element by element into `out`, so animating them does not put
    /// whole-series copies on the stack.
    fn interpolate_into(&self, other: &Self, progress: f32, out: &mut Self) -> bool {
        match self.clone().interpolate(other.clone(), progress) {
            Some(value) => {
                *out = value;
                true
            }
            None => false,
        }
    }
}

/// `from + (to - from) * progress`, exact at both ends.
///
/// Progress 0.0 gives `from` and 1.0 gives `to`, which the formula does not
/// always do in `f32`. Where the difference of two finite ends overflows, the
/// two ends are weighted instead.
fn lerp_f32(from: f32, to: f32, progress: f32) -> f32 {
    if progress == 0.0 {
        return from;
    }
    if progress == 1.0 {
        return to;
    }
    let delta = to - from;
    if delta.is_infinite() && from.is_finite() && to.is_finite() {
        return from * (1.0 - progress) + to * progress;
    }
    from + delta * progress
}

impl Interpolatable for f32 {
    fn interpolate(self, other: Self, progress: f32) -> Option<Self> {
        Some(lerp_f32(self, other, progress))
    }
}

/// `from + (to - from) * progress`, saturating at the `i32` limits.
///
/// The difference and the sum are computed in `i64`, so no range overflows. The
/// product is computed in `f32` and truncated towards zero, so a difference
/// above 2^24 is rounded, except at progress 1.0, which gives exactly `to`.
fn lerp_i32(from: i32, to: i32, progress: f32) -> i32 {
    if progress == 1.0 {
        return to;
    }
    let delta = (i64::from(to) - i64::from(from)) as f32;
    i64::from(from)
        .saturating_add((delta * progress) as i64)
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Results outside the `i32` range saturate at its limits.
impl Interpolatable for i32 {
    fn interpolate(self, other: Self, progress: f32) -> Option<Self> {
        Some(lerp_i32(self, other, progress))
    }
}

impl Interpolatable for crate::data::point::Point2D {
    fn interpolate(self, other: Self, progress: f32) -> Option<Self> {
        Some(crate::data::point::Point2D::new(
            lerp_f32(self.x, other.x, progress),
            lerp_f32(self.y, other.y, progress),
        ))
    }
}

/// Each coordinate saturates at the `i32` limits.
impl Interpolatable for crate::data::point::IntPoint {
    fn interpolate(self, other: Self, progress: f32) -> Option<Self> {
        Some(crate::data::point::IntPoint::new(
            lerp_i32(self.x, other.x, progress),
            lerp_i32(self.y, other.y, progress),
        ))
    }
}

/// Points are paired by index and the result has the **shorter** of the two
/// lengths, also at progress 0.0 and 1.0. The result has no label.
impl Interpolatable for crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256> {
    fn interpolate(self, other: Self, progress: f32) -> Option<Self> {
        let mut result = crate::data::series::StaticDataSeries::new();
        if self.interpolate_into(&other, progress, &mut result) {
            Some(result)
        } else {
            None
        }
    }

    fn interpolate_into(&self, other: &Self, progress: f32, out: &mut Self) -> bool {
        // The result is a fresh, unlabelled series, as `interpolate` returns.
        out.reset();

        // Handle different data sizes by taking the minimum
        for (from_point, to_point) in self.as_slice().iter().zip(other.as_slice()) {
            if let Some(interpolated_point) = from_point.interpolate(*to_point, progress) {
                if out.push(interpolated_point).is_err() {
                    return false; // Buffer full
                }
            }
        }

        true
    }
}

/// Values are paired by index and the result has the **shorter** of the two
/// lengths, also at progress 0.0 and 1.0.
impl<const N: usize> Interpolatable for heapless::Vec<f32, N> {
    fn interpolate(self, other: Self, progress: f32) -> Option<Self> {
        let mut result = heapless::Vec::new();
        if self.interpolate_into(&other, progress, &mut result) {
            Some(result)
        } else {
            None
        }
    }

    fn interpolate_into(&self, other: &Self, progress: f32, out: &mut Self) -> bool {
        out.clear();

        // Handle different vector sizes by taking the minimum
        for (from_val, to_val) in self.iter().zip(other.iter()) {
            let interpolated = lerp_f32(*from_val, *to_val, progress);
            if out.push(interpolated).is_err() {
                return false; // Buffer full
            }
        }

        true
    }
}

/// Simple two-state animator for basic chart transitions.
///
/// This animator handles transitions between two states (from and to) using
/// external progress control. It's stateless and performs interpolation on-demand.
#[derive(Debug, Clone)]
pub struct ChartAnimator<T: Interpolatable> {
    /// Starting state.
    from_state: T,
    /// Target state.
    to_state: T,
    /// Easing function to apply.
    easing: EasingFunction,
}

impl<T: Interpolatable> ChartAnimator<T> {
    /// Create a new chart animator.
    ///
    /// # Arguments
    /// * `from` - Starting state
    /// * `to` - Target state
    /// * `easing` - Easing function to apply
    pub fn new(from: T, to: T, easing: EasingFunction) -> Self {
        Self {
            from_state: from,
            to_state: to,
            easing,
        }
    }

    /// Get the interpolated value at the given progress.
    ///
    /// # Arguments
    /// * `progress` - Animation progress (0-100); larger values count as 100
    ///
    /// # Returns
    /// The interpolated value, or None if interpolation fails
    pub fn value_at(&self, progress: Progress) -> Option<T> {
        let linear_progress = (progress.min(100) as f32) / 100.0;
        let eased_progress = self.easing.apply(linear_progress);
        // One clone of `from_state` as the output; the values are then
        // written in place, so the two whole-state copies and the by-value
        // hop of `interpolate` are avoided.
        let mut out = self.from_state.clone();
        if self
            .from_state
            .interpolate_into(&self.to_state, eased_progress, &mut out)
        {
            Some(out)
        } else {
            None
        }
    }

    /// Write the interpolated value at the given progress into `out`.
    ///
    /// The in-place form of [`value_at`](Self::value_at): it borrows the two
    /// states instead of cloning them, so for series types (which override
    /// [`Interpolatable::interpolate_into`]) no whole-series copies are put on
    /// the stack. `out` can be reused from frame to frame.
    ///
    /// # Arguments
    /// * `progress` - Animation progress (0-100); larger values count as 100
    /// * `out` - Receives the interpolated value
    ///
    /// # Returns
    /// `true` if `out` holds the value `value_at` would return, `false` where
    /// `value_at` returns `None` (`out` is then unspecified)
    pub fn value_into(&self, progress: Progress, out: &mut T) -> bool {
        let linear_progress = (progress.min(100) as f32) / 100.0;
        let eased_progress = self.easing.apply(linear_progress);
        self.from_state
            .interpolate_into(&self.to_state, eased_progress, out)
    }

    /// Update the target state for a new transition.
    ///
    /// # Arguments
    /// * `new_to` - New target state
    pub fn set_target(&mut self, new_to: T) {
        self.to_state = new_to;
    }

    /// Update both states for a new transition.
    ///
    /// # Arguments
    /// * `new_from` - New starting state
    /// * `new_to` - New target state
    pub fn set_states(&mut self, new_from: T, new_to: T) {
        self.from_state = new_from;
        self.to_state = new_to;
    }

    /// Get the starting state.
    pub fn from_state(&self) -> T {
        self.from_state.clone()
    }

    /// Get the target state.
    pub fn to_state(&self) -> T {
        self.to_state.clone()
    }

    /// Get the easing function.
    pub fn easing(&self) -> EasingFunction {
        self.easing
    }

    /// Set the easing function.
    pub fn set_easing(&mut self, easing: EasingFunction) {
        self.easing = easing;
    }
}

/// Multi-state animator for keyframe-based animations.
///
/// This animator supports multiple keyframes with different easing functions
/// between each pair. It automatically determines which keyframe pair to
/// interpolate between based on the current progress.
///
/// Unlike [`ChartAnimator`], it does not clamp: keyframe times and the progress
/// passed to [`value_at`](Self::value_at) may be above 100.
#[derive(Debug, Clone)]
pub struct MultiStateAnimator<T: Interpolatable, const N: usize> {
    /// Keyframe states and their progress positions.
    keyframes: heapless::Vec<(Progress, T), N>,
    /// Easing functions between keyframes.
    easing_functions: heapless::Vec<EasingFunction, N>,
}

impl<T: Interpolatable, const N: usize> MultiStateAnimator<T, N> {
    /// Create a new multi-state animator.
    pub fn new() -> Self {
        Self {
            keyframes: heapless::Vec::new(),
            easing_functions: heapless::Vec::new(),
        }
    }

    /// Add a keyframe at the specified progress.
    ///
    /// Keyframes are kept sorted by progress; those with the same progress stay
    /// in the order they were added.
    ///
    /// # Arguments
    /// * `progress` - Progress position, normally 0-100; larger values are kept
    ///   as given
    /// * `state` - State at this keyframe
    /// * `easing` - Easing function to use when transitioning TO this keyframe
    ///
    /// # Returns
    /// Ok(()) on success, Err if the animator is full
    pub fn add_keyframe(
        &mut self,
        progress: Progress,
        state: T,
        easing: EasingFunction,
    ) -> ChartResult<()> {
        // Both vectors have capacity `N` and always the same length, so the
        // second push cannot fail once the first has succeeded.
        self.keyframes.push((progress, state)).map_err(|_| {
            crate::error::ChartError::DataError(crate::error::DataError::BufferFull)
        })?;

        self.easing_functions.push(easing).map_err(|_| {
            crate::error::ChartError::DataError(crate::error::DataError::BufferFull)
        })?;

        // Sort keyframes by progress, moving each easing function with its
        // keyframe. A stable insertion sort keeps keyframes
        // with equal progress in insertion order without needing `alloc`
        // (`slice::sort_by_key` is only available with the `alloc` crate).
        for i in 1..self.keyframes.len() {
            let mut j = i;
            while j > 0 && self.keyframes[j - 1].0 > self.keyframes[j].0 {
                self.keyframes.swap(j - 1, j);
                self.easing_functions.swap(j - 1, j);
                j -= 1;
            }
        }

        Ok(())
    }

    /// Get the interpolated value at the given progress.
    ///
    /// # Arguments
    /// * `progress` - Animation progress, normally 0-100; not clamped
    ///
    /// # Returns
    /// The interpolated value, or None if no keyframes are set
    pub fn value_at(&self, progress: Progress) -> Option<T> {
        match self.segment_at(progress)? {
            Segment::State(state) => Some(state.clone()),
            Segment::Between(from_state, to_state, eased_progress) => {
                let mut out = from_state.clone();
                if from_state.interpolate_into(to_state, eased_progress, &mut out) {
                    Some(out)
                } else {
                    None
                }
            }
        }
    }

    /// Write the interpolated value at the given progress into `out`.
    ///
    /// The in-place form of [`value_at`](Self::value_at): it borrows the
    /// keyframe states instead of cloning them, so for series types (which
    /// override [`Interpolatable::interpolate_into`]) no whole-series copies
    /// are put on the stack.
    ///
    /// # Arguments
    /// * `progress` - Animation progress, normally 0-100; not clamped
    /// * `out` - Receives the interpolated value
    ///
    /// # Returns
    /// `true` if `out` holds the value `value_at` would return, `false` where
    /// `value_at` returns `None` (`out` is then unchanged if no keyframes are
    /// set, unspecified otherwise)
    pub fn value_into(&self, progress: Progress, out: &mut T) -> bool {
        match self.segment_at(progress) {
            None => false,
            Some(Segment::State(state)) => {
                out.clone_from(state);
                true
            }
            Some(Segment::Between(from_state, to_state, eased_progress)) => {
                from_state.interpolate_into(to_state, eased_progress, out)
            }
        }
    }

    /// Find the keyframe state or keyframe pair (with eased local progress)
    /// for the given progress, or `None` if no keyframes are set.
    fn segment_at(&self, progress: Progress) -> Option<Segment<'_, T>> {
        if self.keyframes.is_empty() {
            return None;
        }

        if self.keyframes.len() == 1 {
            return Some(Segment::State(&self.keyframes[0].1));
        }

        // Find the keyframe pair to interpolate between
        let mut from_idx = 0;
        let mut to_idx = 0;

        for (i, (keyframe_progress, _)) in self.keyframes.iter().enumerate() {
            if *keyframe_progress <= progress {
                from_idx = i;
            } else {
                to_idx = i;
                break;
            }
        }

        // If we're past the last keyframe, return the last state
        if from_idx == self.keyframes.len() - 1 {
            return Some(Segment::State(&self.keyframes[from_idx].1));
        }

        // If we haven't found a 'to' keyframe, use the last one
        if to_idx == 0 && from_idx > 0 {
            to_idx = self.keyframes.len() - 1;
        }

        let (from_progress, from_state) = &self.keyframes[from_idx];
        let (to_progress, to_state) = &self.keyframes[to_idx];

        // Calculate local progress between the two keyframes
        let progress_range = to_progress.saturating_sub(*from_progress);
        if progress_range == 0 {
            return Some(Segment::State(from_state));
        }

        let local_progress =
            (progress.saturating_sub(*from_progress) as f32) / (progress_range as f32);
        let easing = self
            .easing_functions
            .get(to_idx)
            .copied()
            .unwrap_or(EasingFunction::Linear);
        let eased_progress = easing.apply(local_progress);

        Some(Segment::Between(from_state, to_state, eased_progress))
    }

    /// Get the number of keyframes.
    pub fn keyframe_count(&self) -> usize {
        self.keyframes.len()
    }

    /// Clear all keyframes.
    pub fn clear(&mut self) {
        self.keyframes.clear();
        self.easing_functions.clear();
    }
}

/// What [`MultiStateAnimator`] yields at a given progress.
enum Segment<'a, T> {
    /// A keyframe state, returned as is.
    State(&'a T),
    /// A keyframe pair and the eased progress between them.
    Between(&'a T, &'a T, f32),
}

impl<T: Interpolatable, const N: usize> Default for MultiStateAnimator<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// Streaming animator for continuous data updates.
///
/// This animator manages a sliding window of data points and provides
/// smooth interpolation for real-time data visualization. It's designed
/// for scenarios where new data arrives continuously.
#[derive(Debug)]
pub struct StreamingAnimator<T: Copy + Clone> {
    /// Sliding window buffer for data points.
    buffer: crate::memory::ManagedSlidingWindow<T, 100>,
    /// Interpolation progress for smooth transitions.
    interpolation_progress: Progress,
    /// Whether to enable smooth interpolation between updates.
    smooth_interpolation: bool,
}

impl<T: Copy + Clone> StreamingAnimator<T> {
    /// Create a new streaming animator.
    pub fn new() -> Self {
        Self {
            buffer: crate::memory::ManagedSlidingWindow::new(),
            interpolation_progress: 0,
            smooth_interpolation: true,
        }
    }

    /// Add a new data point to the stream.
    ///
    /// # Arguments
    /// * `point` - The new data point to add
    pub fn push_data(&mut self, point: T) {
        self.buffer.push(point);
        // Reset interpolation progress when new data arrives
        self.interpolation_progress = 0;
    }

    /// Get the current data window.
    pub fn current_data(&self) -> impl Iterator<Item = T> + '_ {
        self.buffer.iter()
    }

    /// Set the interpolation progress for smooth transitions.
    ///
    /// # Arguments
    /// * `progress` - Interpolation progress (0-100)
    pub fn set_interpolation_progress(&mut self, progress: Progress) {
        self.interpolation_progress = progress;
    }

    /// Get the current interpolation progress.
    pub fn interpolation_progress(&self) -> Progress {
        self.interpolation_progress
    }

    /// Enable or disable smooth interpolation.
    ///
    /// # Arguments
    /// * `enabled` - Whether to enable smooth interpolation
    pub fn set_smooth_interpolation(&mut self, enabled: bool) {
        self.smooth_interpolation = enabled;
    }

    /// Check if smooth interpolation is enabled.
    pub fn is_smooth_interpolation_enabled(&self) -> bool {
        self.smooth_interpolation
    }

    /// Get the buffer capacity.
    pub fn capacity(&self) -> usize {
        100 // Fixed capacity for the sliding window
    }

    /// Get the current buffer size.
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Check if the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Clear all data from the buffer.
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.interpolation_progress = 0;
    }

    /// Update animation with delta time (compatibility method).
    ///
    /// # Arguments
    /// * `_delta_time` - Time elapsed since last update (currently unused)
    ///
    /// # Returns
    /// Always returns Ok(false) as streaming animations don't have completion state
    pub fn update_with_delta(
        &mut self,
        _delta_time: Milliseconds,
    ) -> crate::error::ChartResult<bool> {
        // For streaming animations, we don't need to track time-based updates
        // The animation state is controlled externally via set_interpolation_progress
        Ok(false)
    }
}

impl<T: Copy + Clone> Default for StreamingAnimator<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// Time-based progress calculator for converting time to progress values.
///
/// This helper struct provides utilities for calculating progress based on
/// elapsed time, making it easier to integrate with time-based animations
/// while maintaining the external timeline control design.
///
/// # Clock wrap
///
/// [`Milliseconds`] wraps after about 49.7 days. As in
/// [`TimeProvider::elapsed_ms`], the time since the start is the wrapping
/// difference `now - start` when that is at most `u32::MAX / 2` (2^31 - 1 ms,
/// about 24.8 days), and 0 otherwise, so a step across the wrap is counted and
/// a clock set back before the start gives 0.
///
/// [`progress_from_time`](Self::progress_from_time) remembers that the duration
/// has been reached, and it moves the start of a looping animation forward by
/// whole cycles. So polled animations keep working for any length of time.
/// The limits that are left:
///
/// - `progress_from_time` must be called at least once between the moment the
///   duration is reached and 2^31 ms after the start. Otherwise (also if only
///   [`is_complete`](Self::is_complete) is called) a finished animation reads as
///   not finished again for part of each 49.7 day clock period.
/// - A looping animation with a duration of up to `u32::MAX / 4` (about 12
///   days) keeps its phase if polled at least every 12 days. A longer looping
///   duration needs polls no more than `u32::MAX / 2 - duration` ms apart.
/// - A duration above `u32::MAX / 2` is never reached by
///   `progress_from_time` or `is_complete`, and a looping animation with such a
///   duration does not complete a cycle. Use
///   [`progress_from_elapsed`](Self::progress_from_elapsed) with your own time
///   source for those.
/// - Once the duration has been reached, a clock set backwards does not make a
///   non-looping animation unfinished; [`reset`](Self::reset) does.
#[derive(Debug, Clone)]
pub struct TimeBasedProgress {
    /// Animation duration in milliseconds.
    duration_ms: Milliseconds,
    /// Start time in milliseconds.
    start_time_ms: Option<Milliseconds>,
    /// Whether the animation should loop.
    looping: bool,
    /// Set by `progress_from_time` once the duration has passed since the
    /// start, so that it stays known after the clock has moved too far to tell.
    reached_end: bool,
}

impl TimeBasedProgress {
    /// Create a new time-based progress calculator.
    ///
    /// # Arguments
    /// * `duration_ms` - Animation duration in milliseconds
    pub fn new(duration_ms: Milliseconds) -> Self {
        Self {
            duration_ms,
            start_time_ms: None,
            looping: false,
            reached_end: false,
        }
    }

    /// Create a new looping time-based progress calculator.
    ///
    /// A duration of 0 has no cycle to repeat: the progress is then 100, as for
    /// a non-looping animation ([`progress_from_time`](Self::progress_from_time)
    /// still returns 0 on the call that starts it).
    ///
    /// # Arguments
    /// * `duration_ms` - Animation duration in milliseconds
    pub fn new_looping(duration_ms: Milliseconds) -> Self {
        Self {
            duration_ms,
            start_time_ms: None,
            looping: true,
            reached_end: false,
        }
    }

    /// Calculate progress based on the current time from a time provider.
    ///
    /// # Arguments
    /// * `time_provider` - Time provider to get current time
    ///
    /// # Returns
    /// 0 on the call that starts the animation, then the current progress
    /// (0-100), the percentage of the duration rounded down: 100 if the
    /// animation is complete (non-looping) or the duration is 0
    pub fn progress_from_time<T: TimeProvider>(&mut self, time_provider: &T) -> Progress {
        let current_time = time_provider.current_time_ms();

        // Initialize start time on first call
        if self.start_time_ms.is_none() {
            self.start_time_ms = Some(current_time);
            return 0;
        }

        let start_time = self.start_time_ms.unwrap();
        let elapsed = elapsed_since(start_time, current_time);
        self.reached_end |= elapsed >= self.duration_ms;

        if self.looping && self.duration_ms != 0 {
            // Move the start forward by whole cycles long before `elapsed`
            // gets too large to be told apart from a clock set backwards. The
            // phase does not change.
            if elapsed > Milliseconds::MAX / 4 {
                let whole_cycles = elapsed - elapsed % self.duration_ms;
                self.start_time_ms = Some(start_time.wrapping_add(whole_cycles));
            }
            // For looping animations, wrap around
            let cycle_progress = elapsed % self.duration_ms;
            percentage(cycle_progress, self.duration_ms)
        } else {
            // For non-looping animations (and a zero duration), clamp to 100
            if self.reached_end {
                100
            } else {
                percentage(elapsed, self.duration_ms)
            }
        }
    }

    /// Calculate progress based on elapsed time.
    ///
    /// # Arguments
    /// * `elapsed_ms` - Elapsed time in milliseconds
    ///
    /// # Returns
    /// Current progress (0-100), the percentage of the duration rounded down;
    /// 100 if the duration is 0, looping or not
    pub fn progress_from_elapsed(&self, elapsed_ms: Milliseconds) -> Progress {
        if self.looping && self.duration_ms != 0 {
            let cycle_progress = elapsed_ms % self.duration_ms;
            percentage(cycle_progress, self.duration_ms)
        } else if elapsed_ms >= self.duration_ms {
            100
        } else {
            percentage(elapsed_ms, self.duration_ms)
        }
    }

    /// Reset the animation to start from the current time.
    pub fn reset(&mut self) {
        self.start_time_ms = None;
        self.reached_end = false;
    }

    /// Check if the animation is complete (non-looping only).
    ///
    /// # Arguments
    /// * `time_provider` - Time provider to get current time
    pub fn is_complete<T: TimeProvider>(&self, time_provider: &T) -> bool {
        if self.looping {
            return false; // Looping animations never complete
        }

        if let Some(start_time) = self.start_time_ms {
            let current_time = time_provider.current_time_ms();
            self.reached_end || elapsed_since(start_time, current_time) >= self.duration_ms
        } else {
            false // Not started yet
        }
    }

    /// Get the animation duration.
    pub fn duration_ms(&self) -> Milliseconds {
        self.duration_ms
    }

    /// Set the animation duration.
    pub fn set_duration_ms(&mut self, duration_ms: Milliseconds) {
        // A longer duration may not have been reached yet.
        if duration_ms > self.duration_ms {
            self.reached_end = false;
        }
        self.duration_ms = duration_ms;
    }

    /// Check if the animation is set to loop.
    pub fn is_looping(&self) -> bool {
        self.looping
    }

    /// Set whether the animation should loop.
    pub fn set_looping(&mut self, looping: bool) {
        self.looping = looping;
    }
}

/// `part` as a percentage of `duration`, rounded down. `part` must be below
/// `duration`, which is therefore not 0.
fn percentage(part: Milliseconds, duration: Milliseconds) -> Progress {
    (u64::from(part) * 100 / u64::from(duration)) as Progress
}

/// Time from `start` to `now` on a wrapping millisecond clock, by the rule of
/// [`TimeProvider::elapsed_ms`].
fn elapsed_since(start: Milliseconds, now: Milliseconds) -> Milliseconds {
    let delta = now.wrapping_sub(start);
    if delta <= Milliseconds::MAX / 2 {
        delta
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::ManualTimeProvider;

    #[test]
    fn test_easing_functions() {
        assert_eq!(EasingFunction::Linear.apply(0.5), 0.5);
        assert_eq!(EasingFunction::EaseIn.apply(0.5), 0.25);
        assert_eq!(EasingFunction::EaseOut.apply(0.5), 0.75);
        assert_eq!(EasingFunction::EaseInOut.apply(0.5), 0.5);
    }

    #[test]
    fn test_interpolatable_f32() {
        let result = 10.0f32.interpolate(20.0, 0.5);
        assert_eq!(result, Some(15.0));
    }

    #[test]
    fn test_interpolatable_i32() {
        let result = 10i32.interpolate(20, 0.5);
        assert_eq!(result, Some(15));
    }

    #[test]
    fn test_chart_animator() {
        let animator = ChartAnimator::new(0.0f32, 100.0, EasingFunction::Linear);

        assert_eq!(animator.value_at(0), Some(0.0));
        assert_eq!(animator.value_at(50), Some(50.0));
        assert_eq!(animator.value_at(100), Some(100.0));
    }

    #[test]
    fn test_chart_animator_easing() {
        let animator = ChartAnimator::new(0.0f32, 100.0, EasingFunction::EaseIn);

        let value_at_50 = animator.value_at(50).unwrap();
        assert!(value_at_50 < 50.0); // EaseIn should be slower at the start
    }

    #[test]
    fn test_multi_state_animator() {
        let mut animator: MultiStateAnimator<f32, 4> = MultiStateAnimator::new();

        animator
            .add_keyframe(0, 0.0, EasingFunction::Linear)
            .unwrap();
        animator
            .add_keyframe(50, 25.0, EasingFunction::Linear)
            .unwrap();
        animator
            .add_keyframe(100, 100.0, EasingFunction::Linear)
            .unwrap();

        assert_eq!(animator.value_at(0), Some(0.0));
        assert_eq!(animator.value_at(25), Some(12.5));
        assert_eq!(animator.value_at(50), Some(25.0));
        assert_eq!(animator.value_at(75), Some(62.5));
        assert_eq!(animator.value_at(100), Some(100.0));
    }

    #[test]
    fn test_streaming_animator() {
        let mut animator = StreamingAnimator::new();

        assert!(animator.is_empty());

        animator.push_data(1.0f32);
        animator.push_data(2.0f32);

        assert_eq!(animator.len(), 2);
        assert!(!animator.is_empty());

        let data: heapless::Vec<f32, 100> = animator.current_data().collect();
        let expected: heapless::Vec<f32, 100> = heapless::Vec::from_slice(&[1.0, 2.0]).unwrap();
        assert_eq!(data, expected);
    }

    #[test]
    fn test_time_based_progress() {
        let mut progress_calc = TimeBasedProgress::new(1000); // 1 second
        let mut time_provider = ManualTimeProvider::new();

        // First call should return 0 and initialize start time
        assert_eq!(progress_calc.progress_from_time(&time_provider), 0);

        // Advance time by 500ms (50% of duration)
        time_provider.advance_ms(500);
        assert_eq!(progress_calc.progress_from_time(&time_provider), 50);

        // Advance to completion
        time_provider.advance_ms(500);
        assert_eq!(progress_calc.progress_from_time(&time_provider), 100);

        // Beyond completion should still return 100
        time_provider.advance_ms(500);
        assert_eq!(progress_calc.progress_from_time(&time_provider), 100);
    }

    #[test]
    fn test_time_based_progress_looping() {
        let mut progress_calc = TimeBasedProgress::new_looping(1000); // 1 second loop
        let mut time_provider = ManualTimeProvider::new();

        // First call should return 0
        assert_eq!(progress_calc.progress_from_time(&time_provider), 0);

        // Complete one cycle
        time_provider.advance_ms(1000);
        assert_eq!(progress_calc.progress_from_time(&time_provider), 0);

        // Half way through second cycle
        time_provider.advance_ms(500);
        assert_eq!(progress_calc.progress_from_time(&time_provider), 50);
    }

    #[test]
    fn test_progress_from_elapsed() {
        let progress_calc = TimeBasedProgress::new(2000); // 2 seconds

        assert_eq!(progress_calc.progress_from_elapsed(0), 0);
        assert_eq!(progress_calc.progress_from_elapsed(1000), 50);
        assert_eq!(progress_calc.progress_from_elapsed(2000), 100);
        assert_eq!(progress_calc.progress_from_elapsed(3000), 100); // Clamped
    }
}
