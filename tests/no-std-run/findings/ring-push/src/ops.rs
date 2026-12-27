//! Random operations, with the whole visible state after each of them.

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use embedded_charts::data::ring_buffer::RingBufferEvent;
use embedded_charts::data::{OverflowMode, Point2D, RingBuffer, RingBufferConfig};

use crate::Rng;

/// Rounds over all configurations, and operations per sequence.
const SEEDS: u32 = 8;
const STEPS: u32 = 1000;

/// What a caller can see after one operation. Numbers are compared by bits.
pub struct Step {
    pub capacity: usize,
    pub mode: OverflowMode,
    pub tracked: bool,
    pub seed: u32,
    pub step: u32,
    pub operation: &'static str,
    pub result: u32,
    pub len: usize,
    pub bounds: Option<[u32; 4]>,
    pub counters: [u64; 4],
    /// Checksums over the events so far, and over the stored points in time
    /// order and in storage order.
    pub events: u32,
    pub time_order: u32,
    pub storage_order: u32,
}

static EVENTS: AtomicU32 = AtomicU32::new(0);

pub fn mix(sum: u32, value: u32) -> u32 {
    (sum.rotate_left(5) ^ value).wrapping_mul(0x0100_0193)
}

fn on_event(event: RingBufferEvent) {
    // Load and store: thumbv6m has no other atomics.
    EVENTS.store(mix(EVENTS.load(Relaxed), event as u32 + 1), Relaxed);
}

fn sum_points<'a>(points: impl Iterator<Item = &'a Point2D>) -> u32 {
    points.fold(0, |sum, p| mix(mix(sum, p.x.to_bits()), p.y.to_bits()))
}

/// How one coordinate goes on.
#[derive(Clone, Copy)]
struct Walk {
    kind: u32,
    at: f32,
}

impl Walk {
    fn new(rng: &mut Rng) -> Self {
        Self {
            kind: rng.below(10),
            at: rng.below(9) as f32 - 4.0,
        }
    }

    fn next(&mut self, rng: &mut Rng) -> f32 {
        const SPECIAL: [f32; 8] = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.0,
            -0.0,
            1.0,
            -1.0,
            f32::MAX,
        ];
        match self.kind {
            // Steps of 0 give repeated values.
            0 => self.at += rng.below(3) as f32 * 0.5,
            1 => self.at -= rng.below(3) as f32 * 0.5,
            2 => {}
            3 => self.at = rng.below(1 << 16) as f32 / 256.0 - 128.0,
            4 => self.at = rng.below(8) as f32 - 3.0,
            5 => return SPECIAL[rng.below(8) as usize],
            6 => return [0.0, -0.0][rng.below(2) as usize],
            // Any bit pattern, NaNs with a payload included.
            7 => return f32::from_bits(rng.bits()),
            // Mostly NaNs whose sign and payload differ.
            8 if rng.below(8) != 0 => {
                return f32::from_bits(0x7fc0_0000 | (rng.bits() & 0x8000_ffff))
            }
            8 => self.at = rng.below(8) as f32 - 3.0,
            // Mostly rising, with a special value now and then.
            _ => {
                self.at += 1.0;
                if rng.below(40) == 0 {
                    return SPECIAL[rng.below(8) as usize];
                }
            }
        }
        self.at
    }
}

/// Runs all sequences and hands every step to `see`.
pub fn run(see: &mut dyn FnMut(&Step)) {
    for seed in 0..SEEDS {
        sequences::<0>(seed, see);
        sequences::<1>(seed, see);
        sequences::<2>(seed, see);
        sequences::<3>(seed, see);
        sequences::<8>(seed, see);
        sequences::<32>(seed, see);
    }
}

fn sequences<const N: usize>(seed: u32, see: &mut dyn FnMut(&Step)) {
    for (m, mode) in [
        OverflowMode::Overwrite,
        OverflowMode::Reject,
        OverflowMode::Callback,
    ]
    .into_iter()
    .enumerate()
    {
        for tracked in [true, false] {
            sequence::<N>(
                seed * 64 + m as u32 * 2 + tracked as u32,
                mode,
                tracked,
                see,
            );
        }
    }
}

fn sequence<const N: usize>(
    seed: u32,
    mode: OverflowMode,
    tracked: bool,
    see: &mut dyn FnMut(&Step),
) {
    let mut rng = Rng::new(seed.wrapping_mul(101).wrapping_add(N as u32));
    let config = RingBufferConfig::new()
        .with_overflow_mode(mode)
        .with_enable_events(true)
        .with_track_bounds(tracked);
    let mut ring = RingBuffer::<Point2D, N>::with_config(config);
    ring.set_event_handler(on_event);
    EVENTS.store(0, Relaxed);

    let (mut x, mut y) = (Walk::new(&mut rng), Walk::new(&mut rng));
    // Whether `push` and `extend` occur, which leave the bounds inexact.
    let mut plain_pushes = false;
    for step in 0..STEPS {
        if step % 100 == 0 {
            (x, y) = (Walk::new(&mut rng), Walk::new(&mut rng));
            plain_pushes = rng.below(3) == 0;
        }
        let choice = rng.below(200);
        let point = Point2D::new(x.next(&mut rng), y.next(&mut rng));
        let (operation, result) = match choice {
            0 => {
                ring.clear();
                ("clear", 0)
            }
            1 => {
                ring.reset_stats();
                ("reset_stats", 0)
            }
            2..=11 => {
                let popped = ring.pop();
                ("pop", sum_points(popped.iter()))
            }
            12..=19 if plain_pushes => {
                let count = rng.below(N as u32 + 3);
                let points = (0..count).map(|_| Point2D::new(x.next(&mut rng), y.next(&mut rng)));
                ("extend", ring.extend(points).map_or(!0, |n| n as u32))
            }
            20..=49 if plain_pushes => ("push", ring.push(point).is_ok() as u32),
            _ => ("push_point", ring.push_point(point).is_ok() as u32),
        };
        let stats = ring.stats();
        see(&Step {
            capacity: N,
            mode,
            tracked,
            seed,
            step,
            operation,
            result,
            len: ring.len(),
            bounds: ring
                .bounds()
                .map(|b| [b.min_x, b.max_x, b.min_y, b.max_y].map(f32::to_bits)),
            counters: [
                stats.total_writes,
                stats.total_reads,
                stats.overflow_count,
                stats.peak_usage as u64,
            ],
            events: EVENTS.load(Relaxed),
            time_order: sum_points(ring.iter_chronological()),
            storage_order: sum_points(ring.iter()),
        });
    }
}

impl Step {
    /// Checksum over everything, for the emulated machine.
    pub fn sum(&self, sum: u32) -> u32 {
        let mut sum = mix(mix(sum, self.result), self.len as u32);
        for bits in self.bounds.unwrap_or([1; 4]) {
            sum = mix(sum, bits);
        }
        sum = mix(sum, self.bounds.is_some() as u32);
        for count in self.counters {
            sum = mix(sum, count as u32);
        }
        mix(
            mix(mix(sum, self.events), self.time_order),
            self.storage_order,
        )
    }
}
