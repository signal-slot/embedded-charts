//! Regression tests for stacked charts: a failed `add_layer` must leave the
//! stack as it was.

#![cfg(feature = "stacked-charts")]

use embedded_charts::{
    chart::StackedData,
    data::{point::Point2D, series::StaticDataSeries, DataSeries},
    error::ChartError,
};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

fn series<const N: usize>(points: usize) -> StaticDataSeries<Point2D, N> {
    let mut series = StaticDataSeries::new();
    for x in 0..points {
        series.push(Point2D::new(x as f32, 10.0)).unwrap();
    }
    series
}

/// 33 bytes, one more than a layer label holds.
const LONG_LABEL: &str = "123456789012345678901234567890123";

#[test]
fn add_layer_with_too_long_label_changes_nothing() {
    let mut data = StackedData::<Point2D, 4>::new();
    data.add_layer(series(2), "first", Rgb565::RED).unwrap();

    let failed = data.add_layer(series(3), LONG_LABEL, Rgb565::GREEN);
    assert!(matches!(failed, Err(ChartError::MemoryFull)));
    assert_eq!(data.layer_count(), 1);
    assert!(data.layer(1).is_none());
    assert_eq!(data.label(0), Some("first"));
    assert_eq!(data.color(0), Some(Rgb565::RED));
    assert_eq!(data.label(1), None);
    assert_eq!(data.color(1), None);

    data.add_layer(series(2), "second", Rgb565::BLUE).unwrap();
    assert_eq!(data.layer_count(), 2);
    assert_eq!(data.label(1), Some("second"));
    assert_eq!(data.color(1), Some(Rgb565::BLUE));
}

#[test]
fn add_layer_accepts_a_32_byte_label() {
    let mut data = StackedData::<Point2D, 4>::new();
    let label = &LONG_LABEL[..32];
    data.add_layer(series(1), label, Rgb565::RED).unwrap();
    assert_eq!(data.label(0), Some(label));
}

#[test]
fn add_layer_to_a_full_stack_changes_nothing() {
    let mut data = StackedData::<Point2D, 4>::new();
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    for name in names {
        data.add_layer(series(1), name, Rgb565::RED).unwrap();
    }

    for label in ["extra", LONG_LABEL] {
        let failed = data.add_layer(series(2), label, Rgb565::GREEN);
        assert!(matches!(failed, Err(ChartError::MemoryFull)));
    }
    assert_eq!(data.layer_count(), names.len());
    for (index, name) in names.into_iter().enumerate() {
        assert_eq!(data.layer(index).map(|layer| layer.len()), Some(1));
        assert_eq!(data.label(index), Some(name));
        assert_eq!(data.color(index), Some(Rgb565::RED));
    }
    assert_eq!(data.label(names.len()), None);
    assert_eq!(data.color(names.len()), None);
}
