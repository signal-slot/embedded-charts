//! `data::ring_buffer`.

use crate::input::{Input, MAX_LEN};
use crate::sum::Sum;
use core::sync::atomic::{AtomicU32, Ordering};
use embedded_charts::data::{OverflowMode, PointRingBuffer, RingBufferConfig, RingBufferEvent};
use embedded_charts::error::ChartResult;

/// Order and kind of the events of one case. Load and store only: Cortex-M0
/// has no other atomic operations.
static EVENTS: AtomicU32 = AtomicU32::new(0);

fn on_event(event: RingBufferEvent) {
    let events = EVENTS.load(Ordering::Relaxed);
    let next = events.wrapping_mul(31).wrapping_add(event as u32 + 1);
    EVENTS.store(next, Ordering::Relaxed);
}

pub fn ring(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    match input.below(3) {
        0 => fill::<1>(input, sum),
        1 => fill::<7>(input, sum),
        _ => fill::<32>(input, sum),
    }
}

fn fill<const N: usize>(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    let mode = input.pick(&[
        OverflowMode::Overwrite,
        OverflowMode::Overwrite,
        OverflowMode::Callback,
        OverflowMode::Reject,
    ]);
    let config = RingBufferConfig::new()
        .with_overflow_mode(mode)
        .with_enable_events(true)
        .with_preallocate(input.chance(2))
        .with_track_bounds(!input.chance(4));
    let mut ring = PointRingBuffer::<N>::with_config(config);
    EVENTS.store(0, Ordering::Relaxed);
    ring.set_event_handler(on_event);

    let series = input.series();
    for p in series.iter() {
        // `push` does not extend the bounds, `push_point` does.
        let pushed = if input.chance(8) {
            ring.push(p)
        } else {
            ring.push_point(p)
        };
        sum.result("push", pushed, |_, ()| {});
        if input.chance(5) {
            sum.option_point("pop", ring.pop());
        }
        if input.chance(4) {
            let window = input.index(N + 2);
            sum.option_point("average", ring.moving_average(window));
            sum.option_bounds("bounds", ring.bounds());
            rate(&ring, sum);
        }
    }

    sum.option_bounds("bounds", ring.bounds());
    sum.option_point("average", ring.moving_average(MAX_LEN));
    rate(&ring, sum);
    sum.option_point("oldest", ring.peek().copied());
    sum.option_point("newest", ring.peek_newest().copied());
    sum.points("stored", ring.iter().copied());
    sum.points("in time", ring.iter_chronological().copied());
    let recent = input.index(N + 2);
    sum.points("recent", ring.recent(recent).copied());
    let limit = input.value();
    sum.option_point("find", ring.find(|p| p.y > limit).copied());
    let factor = input.index(6);
    sum.points("downsample", ring.downsample(factor));
    sum.points("downsample_iter", ring.downsample_iter(factor));
    statistics(&ring, sum);

    let more = input.index(N + 4);
    let added = ring.extend(input.points(more))?;
    sum.len("extend", added);
    while let Some(p) = ring.pop() {
        sum.point("drain", p);
        sum.option_bounds("bounds", ring.bounds());
    }
    statistics(&ring, sum);
    ring.reset_stats();
    ring.clear();
    statistics(&ring, sum);
    Ok(())
}

fn rate<const N: usize>(ring: &PointRingBuffer<N>, sum: &mut Sum) {
    let rate = ring.rate_of_change();
    sum.int("rate", u64::from(rate.is_some()));
    sum.f32("rate", rate.unwrap_or(0.0));
}

fn statistics<const N: usize>(ring: &PointRingBuffer<N>, sum: &mut Sum) {
    let stats = ring.stats();
    sum.int("writes", stats.total_writes);
    sum.int("reads", stats.total_reads);
    sum.int("overflows", stats.overflow_count);
    sum.len("peak", stats.peak_usage);
    sum.len("len", ring.len());
    sum.len("free", ring.remaining_capacity());
    sum.int("events", u64::from(EVENTS.load(Ordering::Relaxed)));
}
