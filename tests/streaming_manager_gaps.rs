//! Behaviour of `StreamingChartManager` that `tests/streaming_pins.rs` and the
//! module's unit tests leave open: rejected adds, adds after updates, shared
//! pipeline ids and updates with several charts or a full manager.
//!
//! The manager does not hand out its charts, so what it still holds is read
//! from its counts and from how many more charts it accepts.
//!
//! The module is gated on the `animations` feature (see `src/data/mod.rs`).

#![cfg(feature = "animations")]

use embedded_charts::data::streaming::*;
use embedded_charts::error::{ChartError, ChartResult, DataError};

const BUFFER_FULL: ChartError = ChartError::DataError(DataError::BufferFull);

fn add<const N: usize>(m: &mut StreamingChartManager<N>, pipeline_id: u32) -> ChartResult<u32> {
    m.add_chart(ChartType::Line, pipeline_id, ChartInstanceConfig::default())
}

fn counts<const N: usize>(m: &StreamingChartManager<N>) -> (usize, u32, u32) {
    (
        m.active_chart_count(),
        m.metrics().active_charts,
        m.metrics().total_charts,
    )
}

#[test]
fn a_full_manager_keeps_rejecting_and_keeps_its_charts() {
    let mut m: StreamingChartManager<3> = StreamingChartManager::new();
    for i in 0..3 {
        assert_eq!(add(&mut m, i), Ok(i));
    }
    for i in 3..10 {
        assert_eq!(add(&mut m, i), Err(BUFFER_FULL), "add {i}");
        assert_eq!(counts(&m), (3, 3, 3), "add {i}");
    }
}

#[test]
fn a_rejected_add_leaves_the_update_count_alone() {
    let mut m: StreamingChartManager<1> = StreamingChartManager::new();
    add(&mut m, 0).unwrap();
    for _ in 0..3 {
        m.update(16).unwrap();
    }
    assert_eq!(add(&mut m, 1), Err(BUFFER_FULL));
    assert_eq!(m.metrics().total_updates, 3);
    assert_eq!(m.update(16), Ok(()));
    assert_eq!(m.metrics().total_updates, 4);
}

#[test]
fn capacity_above_64_is_usable_in_full() {
    let mut m: StreamingChartManager<100> = StreamingChartManager::new();
    for i in 0..100 {
        assert_eq!(add(&mut m, i), Ok(i));
    }
    assert_eq!(add(&mut m, 100), Err(BUFFER_FULL));
    assert_eq!(counts(&m), (100, 100, 100));
}

#[test]
fn chart_ids_stay_consecutive_across_updates() {
    let mut m: StreamingChartManager<4> = StreamingChartManager::new();
    for i in 0..4 {
        for _ in 0..3 {
            m.update(16).unwrap();
        }
        assert_eq!(add(&mut m, i), Ok(i));
    }
}

#[test]
fn charts_may_share_a_pipeline_id() {
    let mut m: StreamingChartManager<3> = StreamingChartManager::new();
    for i in 0..3 {
        assert_eq!(add(&mut m, 7), Ok(i));
    }
    assert_eq!(counts(&m), (3, 3, 3));
}

#[test]
fn each_update_counts_once_for_none_one_and_several_charts() {
    let mut m: StreamingChartManager<8> = StreamingChartManager::new();
    let mut updates = 0;
    for charts in [0u32, 1, 5] {
        while m.metrics().total_charts < charts {
            let id = m.metrics().total_charts;
            add(&mut m, id).unwrap();
        }
        for _ in 0..2 {
            assert_eq!(m.update(16), Ok(()), "{charts} charts");
            updates += 1;
            assert_eq!(m.metrics().total_updates, updates, "{charts} charts");
        }
        let n = charts as usize;
        assert_eq!(counts(&m), (n, charts, charts));
    }
}

#[test]
fn updating_a_full_manager_succeeds() {
    let mut m: StreamingChartManager<3> = StreamingChartManager::new();
    for i in 0..3 {
        add(&mut m, i).unwrap();
    }
    assert_eq!(m.update(16), Ok(()));
    assert_eq!(m.metrics().total_updates, 1);
}

#[test]
fn update_keeps_the_charts() {
    let mut m: StreamingChartManager<2> = StreamingChartManager::new();
    add(&mut m, 0).unwrap();
    add(&mut m, 1).unwrap();
    for _ in 0..3 {
        m.update(16).unwrap();
    }
    assert_eq!(counts(&m), (2, 2, 2));
    // The slots are still taken.
    assert_eq!(add(&mut m, 2), Err(BUFFER_FULL));
}
