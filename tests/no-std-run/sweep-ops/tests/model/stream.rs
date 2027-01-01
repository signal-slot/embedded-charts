//! The model of `UnifiedStreamingBuffer`, written from its documentation.
//!
//! Not compared: `avg_latency_us` and `current_update_rate`, because the
//! library has no clock to measure them with.

use crate::{check, Known, Pair, Seen};
use embedded_charts::data::streaming::{StreamingConfig, UnifiedStreamingBuffer};
use embedded_charts::data::Point2D;
use std::collections::VecDeque;
use sweep_ops::rng::Rng;
use sweep_ops::types::stream::{buffer_capacity, buffer_config, next_buffer_op, BufferOp};

/// One wrong operation or rule each, to prove that the comparison notices it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Does not count the point
    Push,
    /// Does not count the point
    PushAt,
    /// Resets the peak of the memory statistics too
    Clear,
    /// Drops the bounds
    Configure,
    /// Keeps the bounds when `auto_scale` is switched off
    ScaleOff,
    /// Waits for the next push when `auto_scale` is switched on
    ScaleOn,
    /// Keeps the old config
    Reset,
    /// Replaces the newest point
    Overwrite,
    /// Refuses at the threshold, not only above it
    Threshold,
    /// Keeps the bounds of overwritten points
    Bounds,
    /// Uses the number of a point whose other coordinate is NaN
    Nan,
}

pub const CHANGES: &[Change] = &[
    Change::Push,
    Change::PushAt,
    Change::Clear,
    Change::Configure,
    Change::ScaleOff,
    Change::ScaleOn,
    Change::Reset,
    Change::Overwrite,
    Change::Threshold,
    Change::Bounds,
    Change::Nan,
];

const POINT_SIZE: usize = std::mem::size_of::<Point2D>();

struct Model {
    capacity: usize,
    change: Option<Change>,
    config: StreamingConfig,
    /// Oldest first
    points: VecDeque<Point2D>,
    /// `[min_x, max_x, min_y, max_y]`
    bounds: Option<[f32; 4]>,
    total: u64,
    overwritten: u64,
    refused: u64,
    /// Largest number of bytes since the last clear, in the metrics
    metrics_peak: usize,
    /// The same since the last reset, in the memory statistics
    memory_peak: usize,
}

impl Model {
    fn new(capacity: usize, config: StreamingConfig, change: Option<Change>) -> Self {
        Self {
            capacity,
            change,
            config,
            points: VecDeque::new(),
            bounds: None,
            total: 0,
            overwritten: 0,
            refused: 0,
            metrics_peak: 0,
            memory_peak: 0,
        }
    }

    fn is(&self, change: Change) -> bool {
        self.change == Some(change)
    }

    fn used(&self) -> usize {
        self.points.len() * POINT_SIZE
    }

    fn percent(&self) -> f32 {
        if self.capacity == 0 {
            0.0
        } else {
            self.used() as f32 * 100.0 / (self.capacity * POINT_SIZE) as f32
        }
    }

    /// Bounds of the points without a NaN coordinate
    fn scan(&self) -> Option<[f32; 4]> {
        let skip = |p: &&Point2D| {
            if self.is(Change::Nan) {
                p.x.is_nan() && p.y.is_nan()
            } else {
                p.x.is_nan() || p.y.is_nan()
            }
        };
        let points: Vec<_> = self.points.iter().filter(|p| !skip(p)).collect();
        points.first()?;
        let over = |of: fn(&Point2D) -> f32, pick: fn(f32, f32) -> f32| {
            points.iter().map(|p| of(p)).fold(f32::NAN, pick)
        };
        Some([
            over(|p| p.x, f32::min),
            over(|p| p.x, f32::max),
            over(|p| p.y, f32::min),
            over(|p| p.y, f32::max),
        ])
    }

    fn push(&mut self, p: Point2D, count: bool) -> bool {
        let percent = self.percent();
        let threshold = self.config.memory_threshold;
        let over = percent > threshold || (self.is(Change::Threshold) && percent == threshold);
        if self.capacity == 0 || over {
            self.refused += 1;
            return false;
        }
        if self.points.len() == self.capacity {
            self.overwritten += 1;
            if self.is(Change::Overwrite) {
                self.points.pop_back();
            } else {
                self.points.pop_front();
            }
        }
        self.points.push_back(p);
        self.total += u64::from(count);
        self.metrics_peak = self.metrics_peak.max(self.used());
        self.memory_peak = self.memory_peak.max(self.used());
        // Without auto-scaling there are no bounds, and a push calculates none.
        if self.config.auto_scale {
            let mut fresh = self.scan();
            if let (true, Some(old), Some(new)) = (self.is(Change::Bounds), self.bounds, &mut fresh)
            {
                *new = [
                    old[0].min(new[0]),
                    old[1].max(new[1]),
                    old[2].min(new[2]),
                    old[3].max(new[3]),
                ];
            }
            self.bounds = fresh;
        }
        true
    }

    fn apply(&mut self, op: BufferOp, seen: &mut Seen) {
        match op {
            BufferOp::Push(p) => {
                let accepted = self.push(p, !self.is(Change::Push));
                seen.count("push", accepted);
            }
            BufferOp::PushAt(p, _) => {
                let accepted = self.push(p, !self.is(Change::PushAt));
                seen.count("push_with_timestamp", accepted);
            }
            BufferOp::Clear => {
                let peak = if self.is(Change::Clear) {
                    0
                } else {
                    self.memory_peak
                };
                *self = Self::new(self.capacity, self.config, self.change);
                self.memory_peak = peak;
            }
            BufferOp::Configure(config) => {
                // "When off, `bounds` is `None`: [...] switching this off drops
                // those there were" (`StreamingConfig::auto_scale`). Switching
                // it on gives the bounds of the stored points at once. Until
                // a8759d81 the library kept the last bounds in both cases, as
                // this model did; that was fixed on purpose.
                let was_on = std::mem::replace(&mut self.config, config).auto_scale;
                match (was_on, config.auto_scale) {
                    (true, false) if !self.is(Change::ScaleOff) => self.bounds = None,
                    (false, true) if !self.is(Change::ScaleOn) => self.bounds = self.scan(),
                    _ => {}
                }
                if self.is(Change::Configure) {
                    self.bounds = None;
                }
            }
            BufferOp::Reset(config) => {
                let config = if self.is(Change::Reset) {
                    self.config
                } else {
                    config
                };
                *self = Self::new(self.capacity, config, self.change);
            }
        }
    }

    fn state(&self, seen: &mut Seen) {
        let allocated = self.capacity * POINT_SIZE;
        seen.count("len", self.points.len());
        seen.count("is_empty", self.points.is_empty());
        seen.count("capacity", self.capacity);
        seen.points("data", self.points.iter().copied());
        seen.numbers("bounds", self.bounds.into_iter().flatten());
        seen.count("total_points", self.total);
        seen.count("pruned_points", 0u64);
        seen.count("peak_memory_usage", self.metrics_peak);
        seen.count("total_allocated", allocated);
        seen.count("used", self.used());
        seen.count("available", allocated - self.used());
        seen.count("peak_usage", self.memory_peak);
        seen.numbers("utilization_percent", [self.percent()]);
        config_state(&self.config, seen);
    }
}

fn config_state(config: &StreamingConfig, seen: &mut Seen) {
    seen.count("buffer_capacity", config.buffer_capacity);
    seen.count("update_interval", config.update_interval);
    seen.count("auto_prune", config.auto_prune);
    seen.count("max_data_age", config.max_data_age);
    seen.count("auto_scale", config.auto_scale);
    seen.numbers("memory_threshold", [config.memory_threshold]);
}

struct Buffer<const N: usize> {
    buffer: UnifiedStreamingBuffer<N>,
    model: Model,
}

impl<const N: usize> Pair for Buffer<N> {
    type Op = BufferOp;

    fn step(&mut self, op: BufferOp, known: &mut Known) -> (Seen, Seen) {
        let (mut library, mut model) = (Seen::default(), Seen::default());
        let buffer = &mut self.buffer;
        match op {
            BufferOp::Push(p) => library.count("push", buffer.push(p).is_ok()),
            BufferOp::PushAt(p, time) => {
                let accepted = buffer.push_with_timestamp(p, time).is_ok();
                library.count("push_with_timestamp", accepted);
            }
            BufferOp::Clear => buffer.clear(),
            BufferOp::Configure(config) => buffer.update_config(config),
            BufferOp::Reset(config) => buffer.reset_with_config(config),
        }
        self.model.apply(op, &mut model);

        // "Number of points dropped due to buffer overflow": the documentation
        // leaves open whether refused points count, but not that some do.
        let dropped = buffer.metrics().dropped_points;
        let (overwritten, refused) = (self.model.overwritten, self.model.refused);
        let documented = [overwritten, refused, overwritten + refused].contains(&dropped);
        let never_counted = !documented && dropped == 0;
        if never_counted {
            *known.entry("dropped_points stays 0").or_default() += 1;
        }
        library.count("dropped_points fits", documented || never_counted);
        model.count("dropped_points fits", true);

        library.count("len", buffer.len());
        library.count("is_empty", buffer.is_empty());
        library.count("capacity", buffer.capacity());
        library.points("data", buffer.data());
        let bounds = buffer.bounds();
        let bounds = bounds.map(|b| [b.min_x, b.max_x, b.min_y, b.max_y]);
        library.numbers("bounds", bounds.into_iter().flatten());
        let metrics = buffer.metrics();
        library.count("total_points", metrics.total_points);
        library.count("pruned_points", metrics.pruned_points);
        library.count("peak_memory_usage", metrics.peak_memory_usage);
        let memory = buffer.memory_stats();
        library.count("total_allocated", memory.total_allocated);
        library.count("used", memory.used);
        library.count("available", memory.available);
        library.count("peak_usage", memory.peak_usage);
        library.numbers("utilization_percent", [memory.utilization_percent()]);
        config_state(buffer.config(), &mut library);
        self.model.state(&mut model);
        (library, model)
    }
}

pub fn run(number: u32, change: Option<Change>, known: &mut Known) -> Result<(), String> {
    fn with<const N: usize>(
        number: u32,
        change: Option<Change>,
        rng: &mut Rng,
        known: &mut Known,
    ) -> Result<(), String> {
        let config = buffer_config(rng);
        let new = || Buffer::<N> {
            buffer: UnifiedStreamingBuffer::with_config(config),
            model: Model::new(N, config, change),
        };
        let setup = (N, config);
        check(
            "stream-buffer",
            number,
            &setup,
            new,
            next_buffer_op,
            rng,
            known,
        )
    }
    let mut rng = Rng::new("stream-buffer", number);
    match buffer_capacity(&mut rng) {
        0 => with::<0>(number, change, &mut rng, known),
        1 => with::<1>(number, change, &mut rng, known),
        3 => with::<3>(number, change, &mut rng, known),
        8 => with::<8>(number, change, &mut rng, known),
        24 => with::<24>(number, change, &mut rng, known),
        other => panic!("capacity {other}"),
    }
}
