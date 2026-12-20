//! The in-place re-initialisation paths give exactly the state of the
//! by-value constructors they replace:
//!
//! - `ManagedSlidingWindow::reset` == `ManagedSlidingWindow::new()`
//! - `UnifiedStreamingBuffer::reset_with_config(c)` == `with_config(c)`
//! - `StreamingDataSource::reset_with_config(id, c)` == `with_config(id, c)`
//! - `StreamingDataPipeline::reset_with_config(c)` == `with_config(_, c)`
//!
//! Each test dirties an object (wrapped windows, other configs, errors,
//! paused state, metrics), resets it in place, then drives it and a freshly
//! constructed object with the same inputs and compares every observable:
//! the results, the points in order, the counters and the statistics.

use embedded_charts::memory::ManagedSlidingWindow;

fn same_window<const N: usize>(a: &ManagedSlidingWindow<i32, N>, b: &ManagedSlidingWindow<i32, N>) {
    assert!(a.iter().eq(b.iter()));
    assert_eq!(a.len(), b.len());
    assert_eq!(a.is_empty(), b.is_empty());
    assert_eq!(a.is_full(), b.is_full());
    assert_eq!(a.memory_stats(), b.memory_stats());
}

fn window_case<const N: usize>(dirty: usize, after: usize) {
    let mut reset = ManagedSlidingWindow::<i32, N>::new();
    for i in 0..dirty {
        reset.push(1000 + i as i32);
    }
    reset.reset();
    let mut fresh = ManagedSlidingWindow::<i32, N>::new();
    same_window(&reset, &fresh);
    for i in 0..after {
        reset.push(i as i32 * 3 - 7);
        fresh.push(i as i32 * 3 - 7);
        same_window(&reset, &fresh);
    }
}

#[test]
fn window_reset_equals_new() {
    for dirty in [0, 1, 3, 4, 5, 9] {
        for after in [0, 1, 2, 4, 5, 11] {
            window_case::<4>(dirty, after);
            window_case::<1>(dirty, after);
        }
    }
    window_case::<256>(384, 300);
}

#[test]
fn window_reset_also_resets_peak_unlike_clear() {
    let mut w = ManagedSlidingWindow::<i32, 4>::new();
    for i in 0..4 {
        w.push(i);
    }
    let mut cleared = w.clone();
    cleared.clear();
    w.reset();
    assert_eq!(
        w.memory_stats(),
        ManagedSlidingWindow::<i32, 4>::new().memory_stats()
    );
    assert_eq!(w.memory_stats().peak_usage, 0);
    // `clear` keeps the peak: the two paths differ only there.
    assert_eq!(cleared.memory_stats().peak_usage, 16);
    assert!(w.iter().eq(cleared.iter()));
}

#[test]
fn window_reset_zero_capacity() {
    let mut w = ManagedSlidingWindow::<i32, 0>::new();
    w.reset();
    same_window(&w, &ManagedSlidingWindow::<i32, 0>::new());
}

#[cfg(feature = "animations")]
mod streaming {
    use embedded_charts::data::streaming::*;
    use embedded_charts::data::Point2D;
    use embedded_charts::error::ChartError;

    fn pt(i: usize) -> Point2D {
        Point2D::new(i as f32, (i * 7 % 13) as f32 - 2.5)
    }

    /// Points as bit patterns, so NaN points (accepted when validation is
    /// off) compare equal to themselves.
    fn bits(it: impl Iterator<Item = Point2D>) -> Vec<(u32, u32)> {
        it.map(|p| (p.x.to_bits(), p.y.to_bits())).collect()
    }

    fn metrics_eq(a: &StreamingMetrics, b: &StreamingMetrics) {
        assert_eq!(a.total_points, b.total_points);
        assert_eq!(a.dropped_points, b.dropped_points);
        assert_eq!(a.pruned_points, b.pruned_points);
        assert_eq!(a.avg_latency_us, b.avg_latency_us);
        assert_eq!(a.peak_memory_usage, b.peak_memory_usage);
        assert_eq!(
            a.current_update_rate.to_bits(),
            b.current_update_rate.to_bits()
        );
    }

    fn config_eq(a: &StreamingConfig, b: &StreamingConfig) {
        assert_eq!(a.buffer_capacity, b.buffer_capacity);
        assert_eq!(a.update_interval, b.update_interval);
        assert_eq!(a.auto_prune, b.auto_prune);
        assert_eq!(a.max_data_age, b.max_data_age);
        assert_eq!(a.auto_scale, b.auto_scale);
        assert_eq!(a.memory_threshold.to_bits(), b.memory_threshold.to_bits());
    }

    fn buffer_eq<const N: usize>(a: &UnifiedStreamingBuffer<N>, b: &UnifiedStreamingBuffer<N>) {
        assert_eq!(bits(a.data()), bits(b.data()));
        assert_eq!(a.len(), b.len());
        assert_eq!(a.is_empty(), b.is_empty());
        assert_eq!(a.capacity(), b.capacity());
        assert_eq!(a.memory_stats(), b.memory_stats());
        assert_eq!(a.bounds(), b.bounds());
        metrics_eq(a.metrics(), b.metrics());
        config_eq(a.config(), b.config());
    }

    fn buffer_configs() -> [StreamingConfig; 4] {
        [
            StreamingConfig::default(),
            StreamingConfig::new()
                .with_memory_threshold(101.0)
                .with_update_interval(3),
            StreamingConfig::new()
                .with_auto_scale(false)
                .with_auto_prune(true)
                .with_max_data_age(5),
            StreamingConfig::new()
                .with_buffer_capacity(4)
                .with_memory_threshold(50.0),
        ]
    }

    fn buffer_case<const N: usize>(
        dirty: &StreamingConfig,
        config: &StreamingConfig,
        pushes: usize,
    ) {
        let mut reset = UnifiedStreamingBuffer::<N>::with_config(*dirty);
        for i in 0..(N + N / 2 + 1) {
            let _ = reset.push_with_timestamp(pt(i + 100), i as u32 * 10);
        }
        reset.reset_with_config(*config);
        let mut fresh = UnifiedStreamingBuffer::<N>::with_config(*config);
        buffer_eq(&reset, &fresh);
        for i in 0..pushes {
            let ra = reset.push_with_timestamp(pt(i), i as u32 * 4);
            let rb = fresh.push_with_timestamp(pt(i), i as u32 * 4);
            assert_eq!(ra, rb);
            let ra = reset.push(pt(i + 50));
            let rb = fresh.push(pt(i + 50));
            assert_eq!(ra, rb);
            buffer_eq(&reset, &fresh);
        }
    }

    #[test]
    fn buffer_reset_equals_with_config() {
        for dirty in buffer_configs() {
            for config in buffer_configs() {
                buffer_case::<8>(&dirty, &config, 12);
                buffer_case::<1>(&dirty, &config, 3);
                buffer_case::<256>(&dirty, &config, 300);
            }
        }
    }

    #[test]
    fn buffer_reset_after_clear_equals_with_config() {
        let mut reset = UnifiedStreamingBuffer::<8>::new();
        for i in 0..6 {
            reset.push(pt(i)).unwrap();
        }
        reset.clear();
        reset.reset_with_config(StreamingConfig::default());
        buffer_eq(&reset, &UnifiedStreamingBuffer::<8>::new());
    }

    fn source_configs() -> [SourceConfig; 3] {
        [
            SourceConfig::default(),
            SourceConfig::new()
                .with_update_interval(7)
                .with_priority(9)
                .with_validate_data(false)
                .with_max_errors(1),
            SourceConfig::new()
                .with_validate_data(true)
                .with_priority(0),
        ]
    }

    fn source_eq<const N: usize>(a: &StreamingDataSource<N>, b: &StreamingDataSource<N>) {
        assert_eq!(bits(a.data()), bits(b.data()));
        assert_eq!(a.id(), b.id());
        assert_eq!(a.state(), b.state());
        assert_eq!(a.config().update_interval, b.config().update_interval);
        assert_eq!(a.config().priority, b.config().priority);
        assert_eq!(a.config().validate_data, b.config().validate_data);
        assert_eq!(a.config().max_errors, b.config().max_errors);
        metrics_eq(a.metrics(), b.metrics());
    }

    fn feed<const N: usize>(
        s: &mut StreamingDataSource<N>,
        n: usize,
    ) -> Vec<Result<(), ChartError>> {
        let mut out = Vec::new();
        for i in 0..n {
            out.push(s.update(pt(i)));
            if i % 5 == 2 {
                out.push(s.update(Point2D::new(f32::NAN, i as f32)));
                out.push(s.update(Point2D::new(i as f32, f32::INFINITY)));
            }
        }
        out
    }

    fn source_case<const N: usize>(dirty: SourceConfig, config: SourceConfig, state: SourceState) {
        let mut reset = StreamingDataSource::<N>::with_config(77, dirty);
        let _ = feed(&mut reset, N + 3);
        reset.set_state(state);
        reset.reset_with_config(5, config);
        let mut fresh = StreamingDataSource::<N>::with_config(5, config);
        source_eq(&reset, &fresh);
        assert_eq!(feed(&mut reset, N + N / 2), feed(&mut fresh, N + N / 2));
        source_eq(&reset, &fresh);
    }

    #[test]
    fn source_reset_equals_with_config() {
        let states = [
            SourceState::Active,
            SourceState::Paused,
            SourceState::Error,
            SourceState::Disabled,
        ];
        for dirty in source_configs() {
            for config in source_configs() {
                for state in states {
                    source_case::<16>(dirty, config, state);
                    source_case::<256>(dirty, config, state);
                }
            }
        }
    }

    #[test]
    fn source_reset_equals_new() {
        let mut s = StreamingDataSource::<16>::with_config(3, source_configs()[1]);
        let _ = feed(&mut s, 20);
        s.reset_with_config(4, SourceConfig::default());
        source_eq(&s, &StreamingDataSource::<16>::new(4));
    }

    type P = StreamingDataPipeline<Point2D, 16>;

    /// Reusing a pipeline slot through `source_mut` + `reset_with_config`
    /// leaves the same source as `add_source(with_config(..))`.
    #[test]
    fn pipeline_slot_reuse_equals_add_source() {
        let configs = source_configs();
        let mut old = P::new(30);
        let mut new = P::new(30);
        for (i, c) in configs.iter().enumerate() {
            // Old path: a source built by value and moved in.
            let mut src = StreamingDataSource::<16>::with_config(10 + i as u32, *c);
            let fed_old = feed(&mut src, 9);
            assert_eq!(old.add_source(src), Ok(i));
            // New path: built in place, dirtied, then reset in place.
            assert_eq!(new.add_source_with(99, configs[(i + 1) % 3]), Ok(i));
            let slot = new.source_mut(i).unwrap();
            let _ = feed(slot, 30);
            slot.set_state(SourceState::Paused);
            slot.reset_with_config(10 + i as u32, *c);
            assert_eq!(feed(slot, 9), fed_old);
        }
        assert_eq!(old.source_count(), new.source_count());
        for i in 0..configs.len() {
            source_eq(old.source_mut(i).unwrap(), new.source_mut(i).unwrap());
        }
    }

    fn pipeline_eq(a: &mut P, b: &mut P) {
        assert_eq!(a.source_count(), b.source_count());
        assert_eq!(bits(a.current_data()), bits(b.current_data()));
        let (ma, mb) = (a.metrics(), b.metrics());
        assert_eq!(ma.total_processed, mb.total_processed);
        assert_eq!(ma.sync_events, mb.sync_events);
        assert_eq!(ma.error_count, mb.error_count);
        assert_eq!(ma.avg_pipeline_latency_us, mb.avg_pipeline_latency_us);
        assert_eq!(ma.throughput_pps.to_bits(), mb.throughput_pps.to_bits());
        for i in 0..9 {
            match (a.source_mut(i), b.source_mut(i)) {
                (Some(sa), Some(sb)) => source_eq(sa, sb),
                (None, None) => {}
                _ => panic!("source {i} present in only one pipeline"),
            }
        }
    }

    #[test]
    fn pipeline_reset_equals_with_config() {
        let configs = [
            PipelineConfig::default(),
            PipelineConfig::new()
                .with_max_sources(2)
                .with_sync_mode(SyncMode::Synchronized)
                .with_error_recovery(ErrorRecovery::StopOnError)
                .with_monitoring_enabled(false),
            PipelineConfig::new().with_max_sources(0),
            PipelineConfig::new().with_max_sources(20),
        ];
        for dirty in configs {
            for config in configs {
                let mut reset = P::with_config(30, dirty);
                for id in 0..9 {
                    let _ = reset.add_source_with(id, SourceConfig::default());
                    if let Some(s) = reset.source_mut(id as usize) {
                        let _ = feed(s, 5);
                    }
                }
                for _ in 0..4 {
                    reset.update(33).unwrap();
                }
                reset.reset_with_config(config);
                let mut fresh = P::with_config(60, config);
                pipeline_eq(&mut reset, &mut fresh);
                for id in 0..10u32 {
                    let c = source_configs()[id as usize % 3];
                    assert_eq!(reset.add_source_with(id, c), fresh.add_source_with(id, c));
                    let s = StreamingDataSource::<16>::with_config(id + 100, c);
                    let t = StreamingDataSource::<16>::with_config(id + 100, c);
                    assert_eq!(reset.add_source(s), fresh.add_source(t));
                    if let (Some(a), Some(b)) =
                        (reset.source_mut(id as usize), fresh.source_mut(id as usize))
                    {
                        assert_eq!(feed(a, 6), feed(b, 6));
                    }
                    assert_eq!(reset.update(id), fresh.update(id));
                    pipeline_eq(&mut reset, &mut fresh);
                }
            }
        }
    }
}
