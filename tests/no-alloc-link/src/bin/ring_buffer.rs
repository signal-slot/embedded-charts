//! No-alloc link guard: `data::ring_buffer` with every overflow mode, events
//! and bounds tracking, driven until the storage wraps.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use core::hint::black_box;
use core::sync::atomic::{AtomicU32, Ordering};
use embedded_charts::data::{
    point::{IntPoint, Point2D},
    ring_buffer::{OverflowMode, PointRingBuffer, RingBuffer, RingBufferConfig, RingBufferEvent},
};

const CAP: usize = 8;

/// Events seen so far. Only loads and stores: thumbv6m has no atomic
/// read-modify-write.
static EVENTS: AtomicU32 = AtomicU32::new(0);

fn on_event(event: RingBufferEvent) {
    let seen = EVENTS.load(Ordering::Relaxed);
    EVENTS.store(mix(seen, event as u32), Ordering::Relaxed);
}

fn mix(sum: u32, value: u32) -> u32 {
    sum.rotate_left(5).wrapping_add(value)
}

fn mix_point(sum: u32, p: Option<Point2D>) -> u32 {
    match p {
        Some(p) => mix(mix(sum, p.x.to_bits()), p.y.to_bits()),
        None => mix(sum, 1),
    }
}

fn point(i: u8) -> Point2D {
    Point2D::new(f32::from(i), f32::from(black_box(i) % 5))
}

/// Everything that reads the buffer without changing it.
fn read(buffer: &PointRingBuffer<CAP>, mut sum: u32) -> u32 {
    sum = mix_point(sum, buffer.peek().copied());
    sum = mix_point(sum, buffer.peek_newest().copied());
    for p in buffer.iter_chronological() {
        sum = mix_point(sum, Some(*p));
    }
    for p in buffer.recent(black_box(3)) {
        sum = mix_point(sum, Some(*p));
    }
    if let Some(b) = buffer.bounds() {
        for v in [b.min_x, b.max_x, b.min_y, b.max_y] {
            sum = mix(sum, v.to_bits());
        }
    }
    let stats = buffer.stats();
    sum = mix(sum, stats.total_writes as u32);
    sum = mix(sum, stats.total_reads as u32);
    sum = mix(sum, stats.overflow_count as u32);
    sum = mix(sum, stats.peak_usage as u32);

    sum = mix_point(sum, buffer.moving_average(black_box(4)));
    sum = mix(
        sum,
        buffer.rate_of_change().map_or(1, |rate| rate.to_bits()),
    );

    let mut out = buffer.downsample(black_box(2));
    for p in &out {
        sum = mix_point(sum, Some(*p));
    }
    // The same vector again: naming its type would need a `heapless` dependency.
    buffer.downsample_into(black_box(3), &mut out);
    for p in &out {
        sum = mix_point(sum, Some(*p));
    }
    for p in buffer.downsample_iter(black_box(0)) {
        sum = mix_point(sum, Some(p));
    }
    sum
}

fn exercise(mode: OverflowMode, mut sum: u32) -> u32 {
    let config = RingBufferConfig::new()
        .with_overflow_mode(mode)
        .with_enable_events(black_box(true))
        .with_track_bounds(black_box(true));
    let mut buffer: PointRingBuffer<CAP> = PointRingBuffer::with_config(config);
    buffer.set_event_handler(black_box(on_event));

    // More pushes than slots: wraps, or is refused in Reject mode.
    for i in 0..black_box(11u8) {
        sum = mix(sum, u32::from(buffer.push_point(point(i)).is_ok()));
    }
    // `push` leaves the bounds as they are.
    sum = mix(sum, u32::from(buffer.push(point(black_box(11))).is_ok()));
    let added = buffer.extend((12..black_box(15u8)).map(point));
    sum = mix(sum, added.map_or(u32::MAX, |n| n as u32));
    sum = read(&buffer, sum);

    // Pop from a wrapped buffer, refill past the end, then drain.
    sum = mix_point(sum, buffer.pop());
    for i in 15..black_box(18u8) {
        sum = mix(sum, u32::from(buffer.push_point(point(i)).is_ok()));
    }
    sum = read(&buffer, sum);
    while let Some(p) = buffer.pop() {
        sum = mix_point(sum, Some(p));
    }

    sum = mix(
        sum,
        u32::from(buffer.push_point(point(black_box(18))).is_ok()),
    );
    buffer.clear();
    read(&buffer, sum)
}

/// `RingBuffer` over a point type other than `Point2D`.
fn exercise_int(mut sum: u32) -> u32 {
    let mut buffer: RingBuffer<IntPoint, CAP> = RingBuffer::new();
    for i in 0..black_box(11i32) {
        sum = mix(sum, u32::from(buffer.push(IntPoint::new(i, -i)).is_ok()));
    }
    for p in buffer.iter_chronological() {
        sum = mix(sum, p.y as u32);
    }
    while let Some(p) = buffer.pop() {
        sum = mix(sum, p.x as u32);
    }
    sum
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut sum = 0;
    for mode in [
        OverflowMode::Overwrite,
        OverflowMode::Reject,
        OverflowMode::Callback,
    ] {
        sum = exercise(black_box(mode), sum);
    }
    sum = exercise_int(sum);

    black_box(mix(sum, EVENTS.load(Ordering::Relaxed)));
    loop {
        core::hint::spin_loop();
    }
}
