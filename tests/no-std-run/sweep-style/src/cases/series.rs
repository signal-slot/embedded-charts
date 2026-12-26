//! The iterators of `StaticDataSeries`, `MultiSeries`, `SlidingWindowSeries`
//! and `RingBuffer`.

use super::{add_point, point};
use crate::{Frame, Rng, Sum};
use embedded_charts::data::{
    DataSeries, MultiSeries, OverflowMode, Point2D, RingBuffer, RingBufferConfig,
    SlidingWindowSeries, StaticDataSeries,
};

/// Takes `skip` items, then reports the size hint and the rest.
fn walk<I>(mut items: I, skip: usize, sum: &mut Sum)
where
    I: Iterator<Item = Point2D>,
{
    for _ in 0..skip {
        match items.next() {
            Some(p) => add_point(sum, p),
            None => sum.bool(false),
        }
    }
    let (low, high) = items.size_hint();
    sum.usize(low);
    sum.usize(high.unwrap_or(usize::MAX - 1).min(1 << 20));
    for p in items {
        add_point(sum, p);
    }
}

fn read_static<const N: usize>(rng: &mut Rng, sum: &mut Sum) {
    let mut series = StaticDataSeries::<Point2D, N>::new();
    // Also more than fit.
    for _ in 0..rng.index(N + 3) {
        sum.bool(series.push(point(rng)).is_ok());
    }
    let skip = rng.index(N + 2);
    walk(series.iter(), skip, sum);
    walk(series.iter_ref().copied(), skip, sum);
    sum.usize(series.iter_ref().len());
    walk(DataSeries::iter(&series), skip, sum);
    sum.usize(DataSeries::iter(&series).len());
    for &p in series.data() {
        add_point(sum, p);
    }
    let get = DataSeries::get(&series, skip);
    sum.bool(get.is_some());
    add_point(sum, get.unwrap_or(Point2D::new(0.0, 0.0)));
}

pub fn fixed(_: u32, rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    match rng.uint(0, 3) {
        0 => read_static::<0>(rng, sum),
        1 => read_static::<1>(rng, sum),
        2 => read_static::<7>(rng, sum),
        _ => read_static::<64>(rng, sum),
    }
    let mut multi = MultiSeries::<Point2D, 3, 8>::new();
    for _ in 0..rng.index(5) {
        let mut series = StaticDataSeries::new();
        for _ in 0..rng.index(9) {
            // At most 8 points.
            let _ = series.push(point(rng));
        }
        sum.bool(multi.add_series(series).is_ok());
    }
    for series in multi.iter_series() {
        sum.usize(series.len());
        walk(series.iter(), 0, sum);
    }
    true
}

fn read_window<const N: usize>(rng: &mut Rng, sum: &mut Sum) {
    let mut window = SlidingWindowSeries::<Point2D, N>::new();
    for _ in 0..4 {
        for _ in 0..rng.index(2 * N + 2) {
            window.push(point(rng));
        }
        let skip = rng.index(N + 2);
        walk(window.iter(), skip, sum);
        walk(window.iter_chronological(), skip, sum);
        walk(DataSeries::iter(&window), skip, sum);
        sum.usize(window.current_len());
        sum.bool(window.is_full());
        let get = DataSeries::get(&window, skip);
        sum.bool(get.is_some());
        add_point(sum, get.unwrap_or(Point2D::new(0.0, 0.0)));
        if rng.one_in(5) {
            window.clear();
        }
    }
}

pub fn window(_: u32, rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    match rng.uint(0, 3) {
        0 => read_window::<0>(rng, sum),
        1 => read_window::<1>(rng, sum),
        2 => read_window::<5>(rng, sum),
        _ => read_window::<32>(rng, sum),
    }
    true
}

fn read_ring<const N: usize>(rng: &mut Rng, sum: &mut Sum) {
    let mode = rng.pick(&[OverflowMode::Overwrite, OverflowMode::Reject]);
    let config = RingBufferConfig::new().with_overflow_mode(mode);
    let mut ring = RingBuffer::<Point2D, N>::with_config(config);
    for _ in 0..48 {
        match rng.uint(0, 9) {
            0 => {
                let popped = ring.pop();
                sum.bool(popped.is_some());
                add_point(sum, popped.unwrap_or(Point2D::new(0.0, 0.0)));
            }
            1 => {
                walk(ring.iter().copied(), 0, sum);
                walk(ring.iter_chronological().copied(), rng.index(N + 1), sum);
                walk(ring.recent(rng.index(N + 3)).copied(), 0, sum);
            }
            _ => sum.bool(ring.push(point(rng)).is_ok()),
        }
    }
    walk(ring.iter_chronological().copied(), 0, sum);
}

pub fn ring(_: u32, rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    match rng.uint(0, 2) {
        0 => read_ring::<1>(rng, sum),
        1 => read_ring::<4>(rng, sum),
        _ => read_ring::<17>(rng, sum),
    }
    true
}
