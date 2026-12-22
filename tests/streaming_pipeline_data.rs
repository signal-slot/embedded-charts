//! `StreamingDataPipeline` does not pass the points of its sources on:
//! `current_data()` stays empty and the points are read from the sources.
//!
//! This pins what the rustdoc says. A change that wires the sources to the
//! animator has to change these tests and that text together.

#![cfg(feature = "animations")]

use embedded_charts::data::streaming::*;
use embedded_charts::data::{IntPoint, Point2D};

fn points<const N: usize>(source: &StreamingDataSource<N>) -> Vec<Point2D> {
    source.data().collect()
}

#[test]
fn points_of_an_added_source_are_not_passed_on() {
    let mut source: StreamingDataSource<8> = StreamingDataSource::new(1);
    source.update(Point2D::new(1.0, 2.0)).unwrap();

    let mut pipeline: StreamingDataPipeline<Point2D, 8> = StreamingDataPipeline::new(30);
    assert_eq!(pipeline.add_source(source), Ok(0));
    assert_eq!(pipeline.current_data().count(), 0);
    assert_eq!(pipeline.update(100), Ok(false));
    assert_eq!(pipeline.current_data().count(), 0);

    let source = pipeline.source_mut(0).unwrap();
    assert_eq!(points(source), [Point2D::new(1.0, 2.0)]);
}

#[test]
fn points_fed_later_are_read_from_the_sources() {
    let mut pipeline: StreamingDataPipeline<Point2D, 8> = StreamingDataPipeline::new(30);
    pipeline
        .add_source_with(1, SourceConfig::default())
        .unwrap();
    pipeline
        .add_source_with(2, SourceConfig::default())
        .unwrap();

    for (i, x) in [1.0, 2.0, 3.0].into_iter().enumerate() {
        for index in 0..pipeline.source_count() {
            let source = pipeline.source_mut(index).unwrap();
            source.update(Point2D::new(x, index as f32)).unwrap();
        }
        assert_eq!(pipeline.update(100), Ok(false), "update {i}");
        assert_eq!(pipeline.current_data().count(), 0, "update {i}");
    }

    for index in 0..pipeline.source_count() {
        let y = index as f32;
        let source = pipeline.source_mut(index).unwrap();
        assert_eq!(points(source), [1.0, 2.0, 3.0].map(|x| Point2D::new(x, y)));
    }
}

#[test]
fn current_data_is_empty_for_another_point_type() {
    let mut pipeline: StreamingDataPipeline<IntPoint, 8> = StreamingDataPipeline::new(30);
    pipeline
        .add_source_with(1, SourceConfig::default())
        .unwrap();
    let source = pipeline.source_mut(0).unwrap();
    source.update(Point2D::new(1.0, 2.0)).unwrap();

    assert_eq!(pipeline.update(100), Ok(false));
    assert_eq!(pipeline.current_data().count(), 0);
    assert_eq!(pipeline.source_mut(0).unwrap().data().count(), 1);
}
