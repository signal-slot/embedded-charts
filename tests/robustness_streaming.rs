//! Robustness properties for the ring buffer (`RingBuffer`) and, with the
//! `animations` feature, the streaming types (`UnifiedStreamingBuffer`,
//! `StreamingDataPipeline`, `StreamingDataSource`, `StreamingChartManager`).
//!
//! These types never draw, so there is no viewport assertion: every property
//! asserts "no panic" plus the structural invariants of the buffer.

mod robustness_support;

use embedded_charts::data::{OverflowMode, Point2D, RingBuffer, RingBufferConfig};
use proptest::prelude::*;
use robustness_support::*;

#[derive(Debug, Clone)]
enum Op {
    Push(Point2D),
    PushPoint(Point2D),
    Extend(Vec<Point2D>),
    Pop,
    Clear,
    Iter,
    Recent(usize),
    Moving(usize),
    Down(usize),
    Rate,
    Bounds,
    Stats,
}

fn usize_edge() -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(1),
        Just(2),
        Just(usize::MAX),
        Just(usize::MAX - 1),
        0usize..40,
    ]
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => adversarial_point().prop_map(Op::Push),
        4 => adversarial_point().prop_map(Op::PushPoint),
        1 => proptest::collection::vec(adversarial_point(), 0..12).prop_map(Op::Extend),
        2 => Just(Op::Pop),
        1 => Just(Op::Clear),
        1 => Just(Op::Iter),
        1 => usize_edge().prop_map(Op::Recent),
        1 => usize_edge().prop_map(Op::Moving),
        1 => usize_edge().prop_map(Op::Down),
        1 => Just(Op::Rate),
        1 => Just(Op::Bounds),
        1 => Just(Op::Stats),
    ]
}

fn mode() -> impl Strategy<Value = OverflowMode> {
    prop_oneof![
        Just(OverflowMode::Overwrite),
        Just(OverflowMode::Reject),
        Just(OverflowMode::Callback),
    ]
}

fn run_ops<const N: usize>(mode: OverflowMode, track: bool, ops: &[Op]) {
    let config = RingBufferConfig::new()
        .with_overflow_mode(mode)
        .with_track_bounds(track)
        .with_enable_events(true);
    let mut rb = RingBuffer::<Point2D, N>::with_config(config);
    rb.set_event_handler(|_| {});
    for op in ops {
        match op {
            Op::Push(p) => {
                let full = rb.is_full();
                let r = rb.push(*p);
                if full && mode == OverflowMode::Reject {
                    assert!(r.is_err());
                }
            }
            Op::PushPoint(p) => {
                let _ = rb.push_point(*p);
            }
            Op::Extend(v) => {
                let n = rb.extend(v.iter().copied()).unwrap();
                assert!(n <= v.len());
            }
            Op::Pop => {
                let _ = rb.pop();
            }
            Op::Clear => {
                rb.clear();
                assert!(rb.is_empty());
            }
            Op::Iter => {
                assert_eq!(rb.iter().count(), rb.len());
                assert_eq!(rb.iter_chronological().count(), rb.len());
                rb.for_each(|_| {});
                let _ = rb.find(|p| p.x.is_nan());
            }
            Op::Recent(n) => {
                assert_eq!(rb.recent(*n).count(), (*n).min(rb.len()));
            }
            Op::Moving(w) => {
                let _ = rb.moving_average(*w);
            }
            Op::Down(f) => {
                let d = rb.downsample(*f);
                assert!(d.len() <= N);
            }
            Op::Rate => {
                let _ = rb.rate_of_change();
            }
            Op::Bounds => {
                let _ = rb.bounds();
            }
            Op::Stats => {
                let _ = rb.stats();
                rb.reset_stats();
            }
        }
        assert!(rb.len() <= N);
        assert_eq!(rb.remaining_capacity(), N - rb.len());
        let _ = (rb.peek(), rb.peek_newest());
    }
}

fn run_all(mode: OverflowMode, track: bool, ops: &[Op]) {
    run_ops::<0>(mode, track, ops);
    run_ops::<1>(mode, track, ops);
    run_ops::<2>(mode, track, ops);
    run_ops::<3>(mode, track, ops);
    run_ops::<16>(mode, track, ops);
}

proptest! {
    #[test]
    fn ring_buffer_arbitrary_ops(
        mode in mode(),
        track in any::<bool>(),
        ops in proptest::collection::vec(op(), 0..60),
    ) {
        run_all(mode, track, &ops);
    }

    /// Pushing past capacity returns Err in Reject mode and never panics.
    #[test]
    fn ring_buffer_past_capacity(mode in mode(), pts in proptest::collection::vec(adversarial_point(), 0..64)) {
        let ops: Vec<Op> = pts.into_iter().map(Op::Push).collect();
        run_all(mode, true, &ops);
    }

    #[test]
    fn ring_buffer_wraparound_order(extra in 0usize..40) {
        let mut rb = RingBuffer::<Point2D, 4>::new();
        let total = 4 + extra;
        for i in 0..total {
            rb.push(Point2D::new(i as f32, 0.0)).unwrap();
        }
        let xs: Vec<f32> = rb.iter_chronological().map(|p| p.x).collect();
        let expect: Vec<f32> = (total.saturating_sub(4)..total).map(|i| i as f32).collect();
        prop_assert_eq!(xs, expect);
    }
}

#[test]
fn zero_capacity_push_overwrite_does_not_panic() {
    let mut rb = RingBuffer::<Point2D, 0>::new();
    assert!(rb.push(Point2D::new(1.0, 1.0)).is_err());
    assert_eq!(rb.len(), 0);
}

#[test]
fn downsample_factor_zero_does_not_panic() {
    let mut rb = RingBuffer::<Point2D, 4>::new();
    rb.push(Point2D::new(1.0, 1.0)).unwrap();
    rb.push(Point2D::new(2.0, 2.0)).unwrap();
    assert_eq!(rb.downsample(0).len(), 2);
}

// Field assignment instead of struct update: the config structs become
// `#[non_exhaustive]` (plan #464), which forbids struct-update outside the crate.
#[cfg(feature = "animations")]
#[allow(clippy::field_reassign_with_default)]
mod streaming {
    use super::*;
    use embedded_charts::data::{
        ChartInstanceConfig, ChartType, ManagerConfig, PipelineConfig, SourceConfig, SourceState,
        StreamingChartManager, StreamingConfig, StreamingDataPipeline, StreamingDataSource,
        UnifiedStreamingBuffer,
    };

    fn u32_edge() -> impl Strategy<Value = u32> {
        prop_oneof![
            Just(0u32),
            Just(1),
            Just(u32::MAX),
            Just(u32::MAX - 1),
            any::<u32>()
        ]
    }

    fn streaming_config() -> impl Strategy<Value = StreamingConfig> {
        (
            u32_edge(),
            u32_edge(),
            any::<bool>(),
            any::<bool>(),
            adversarial_f32(),
        )
            .prop_map(|(interval, age, prune, scale, thr)| {
                let mut c = StreamingConfig::default();
                c.update_interval = interval;
                c.max_data_age = age;
                c.auto_prune = prune;
                c.auto_scale = scale;
                c.memory_threshold = thr;
                c
            })
    }

    fn run_unified<const N: usize>(cfg: StreamingConfig, pts: &[(Point2D, u32)]) {
        let mut b = UnifiedStreamingBuffer::<N>::with_config(cfg);
        for (p, t) in pts {
            let _ = b.push_with_timestamp(*p, *t);
            let _ = b.push(*p);
            assert!(b.len() <= N);
            let _ = b.bounds();
            let _ = b.data().count();
        }
        b.update_config(cfg);
        b.clear();
        assert!(b.is_empty());
    }

    proptest! {
        #[test]
        fn unified_buffer(
            cfg in streaming_config(),
            pts in proptest::collection::vec((adversarial_point(), u32_edge()), 0..40),
        ) {
            run_unified::<0>(cfg, &pts);
            run_unified::<1>(cfg, &pts);
            run_unified::<4>(cfg, &pts);
            run_unified::<64>(cfg, &pts);
        }

        #[test]
        fn source_and_pipeline(
            pts in proptest::collection::vec(adversarial_point(), 0..20),
            validate in any::<bool>(),
            max_sources in prop_oneof![Just(0usize), Just(1), Just(8), Just(9), Just(usize::MAX)],
            deltas in proptest::collection::vec(u32_edge(), 0..10),
            interval in u32_edge(),
        ) {
            let mut pc = PipelineConfig::default();
            pc.max_sources = max_sources;
            let mut pipe = StreamingDataPipeline::<Point2D, 4>::with_config(0, pc);
            for i in 0..12u32 {
                let mut sc = SourceConfig::default();
                sc.validate_data = validate;
                sc.update_interval = interval;
                let mut s = StreamingDataSource::<4>::with_config(i, sc);
                for p in &pts {
                    let _ = s.update(*p);
                }
                s.set_state(SourceState::Paused);
                assert!(s.update(Point2D::new(0.0, 0.0)).is_err());
                s.set_state(SourceState::Error);
                assert!(s.update(Point2D::new(0.0, 0.0)).is_err());
                let r = pipe.add_source(s);
                if (i as usize) >= max_sources.min(8) {
                    assert!(r.is_err());
                }
                assert!(pipe.source_count() <= 8);
            }
            for d in deltas {
                let _ = pipe.update(d);
                let _ = pipe.current_data().count();
            }
        }

        #[test]
        fn chart_manager(deltas in proptest::collection::vec(u32_edge(), 0..10), sync in any::<bool>()) {
            fn go<const M: usize>(deltas: &[u32], sync: bool) {
                let mut cfg = ManagerConfig::default();
                cfg.enable_sync = sync;
                let mut m = StreamingChartManager::<M>::with_config(cfg);
                for i in 0..(M + 3) {
                    let r = m.add_chart(ChartType::Line, i as u32, ChartInstanceConfig::default());
                    assert_eq!(r.is_err(), i >= M);
                }
                for d in deltas {
                    let _ = m.update(*d);
                }
                assert!(m.active_chart_count() <= M);
            }
            go::<0>(&deltas, sync);
            go::<1>(&deltas, sync);
            go::<16>(&deltas, sync);
        }
    }

    #[test]
    fn zero_capacity_unified_buffer_does_not_panic() {
        let mut b = UnifiedStreamingBuffer::<0>::new();
        assert!(b.push(Point2D::new(1.0, 1.0)).is_err());
        assert!(b.is_empty());
    }

    /// The placeholder clock multiplies a counter by 1000; it overflowed u32
    /// after ~4.3M updates.
    #[test]
    fn manager_update_counter_overflow_does_not_panic() {
        let mut m = StreamingChartManager::<1>::new();
        for _ in 0..4_300_000u32 {
            m.update(1).unwrap();
        }
    }

    #[test]
    fn unified_buffer_clock_overflow_does_not_panic() {
        let mut b = UnifiedStreamingBuffer::<1>::new();
        for _ in 0..4_300_000u32 {
            let _ = b.push(Point2D::new(1.0, 1.0));
        }
    }
}
