//! `StreamingDataPipeline::add_source_with` behaves like `add_source` of a
//! source built with `StreamingDataSource::with_config`.

#![cfg(feature = "animations")]

use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;
use embedded_charts::error::{ChartError, DataError};

const BUFFER_FULL: ChartError = ChartError::DataError(DataError::BufferFull);

type P = StreamingDataPipeline<Point2D, 16>;

fn cfg(i: u32) -> SourceConfig {
    SourceConfig::new()
        .with_update_interval(10 + i)
        .with_priority(i as u8)
        .with_validate_data(i & 1 == 0)
}

fn feed(s: &mut StreamingDataSource<16>, n: usize) -> Vec<Result<(), ChartError>> {
    (0..n)
        .map(|i| s.update(Point2D::new(i as f32, (i * 3) as f32)))
        .collect()
}

#[test]
fn same_state_as_add_source() {
    let mut a = P::new(30);
    let mut b = P::new(30);
    for i in 0..3u32 {
        let mut src = StreamingDataSource::<16>::with_config(i, cfg(i));
        feed(&mut src, 5);
        assert_eq!(a.add_source(src), Ok(i as usize));
        assert_eq!(b.add_source_with(i, cfg(i)), Ok(i as usize));
        feed(b.source_mut(i as usize).unwrap(), 5);
    }
    assert_eq!(a.source_count(), b.source_count());
    for i in 0..3 {
        let (sa, sb) = (a.source_mut(i).unwrap(), b.source_mut(i).unwrap());
        assert_eq!(sa.id(), sb.id());
        assert_eq!(sa.state(), sb.state());
        assert_eq!(sa.config().update_interval, sb.config().update_interval);
        assert_eq!(sa.config().priority, sb.config().priority);
        assert_eq!(sa.config().validate_data, sb.config().validate_data);
        assert!(sa.data().eq(sb.data()));
        assert_eq!(sa.metrics().total_points, sb.metrics().total_points);
    }
    assert!(a.source_mut(3).is_none() && b.source_mut(3).is_none());
}

#[test]
fn fresh_source_equals_with_config() {
    let mut p = P::new(30);
    p.add_source_with(9, cfg(4)).unwrap();
    let mut reference = StreamingDataSource::<16>::with_config(9, cfg(4));
    let s = p.source_mut(0).unwrap();
    assert_eq!(s.data().count(), 0);
    assert_eq!(s.state(), SourceState::Active);
    assert_eq!(s.id(), reference.id());
    assert_eq!(feed(s, 20), feed(&mut reference, 20));
    assert!(s.data().eq(reference.data()));
}

#[test]
fn buffer_full_at_same_point() {
    let mut a = P::new(30);
    let mut b = P::new(30);
    for i in 0..10u32 {
        let ra = a.add_source(StreamingDataSource::with_config(i, cfg(i)));
        let rb = b.add_source_with(i, cfg(i));
        assert_eq!(ra, rb);
        if i >= 8 {
            assert_eq!(rb, Err(BUFFER_FULL));
        }
    }
    assert_eq!(b.source_count(), 8);
}

#[test]
fn respects_max_sources() {
    let c = PipelineConfig::new().with_max_sources(2);
    let mut a = P::with_config(30, c);
    let mut b = P::with_config(30, c);
    for i in 0..3u32 {
        assert_eq!(
            a.add_source(StreamingDataSource::new(i)),
            b.add_source_with(i, SourceConfig::default())
        );
    }
    assert_eq!(b.source_count(), 2);
}
