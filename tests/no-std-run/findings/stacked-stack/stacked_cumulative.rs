//! `StackedData::calculate_cumulative` returns the running totals of the layers.
//!
//! For 02-cumulative-in-place.patch. Cargo does not compile this file here: copy
//! it to `tests/stacked_cumulative.rs` together with the patch. It states what
//! must stay the same, so it passes without the patch too; the stack that the
//! patch saves is measured by check.sh.
#![cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]

use embedded_charts::chart::StackedData;
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::error::{ChartError, DataError};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

/// One layer per slice of y values.
fn stack<const N: usize>(layers: &[Vec<f32>]) -> StackedData<Point2D, N> {
    let mut data = StackedData::new();
    for ys in layers {
        let mut layer = StaticDataSeries::new();
        for (i, &y) in ys.iter().enumerate() {
            layer.push(Point2D::new(i as f32, y)).unwrap();
        }
        data.add_layer(layer, "layer", Rgb565::RED).unwrap();
    }
    data
}

/// The totals written the plain way: summed bottom-up from 0.0.
fn expected(layers: &[Vec<f32>]) -> Vec<Vec<u32>> {
    (0..layers.len())
        .map(|top| {
            (0..layers[0].len())
                .map(|i| {
                    layers[..=top]
                        .iter()
                        .fold(0.0f32, |sum, ys| sum + ys[i])
                        .to_bits()
                })
                .collect()
        })
        .collect()
}

fn check<const N: usize>(layers: &[Vec<f32>]) {
    let result = stack::<N>(layers).calculate_cumulative().unwrap();
    let bits: Vec<Vec<u32>> = result
        .iter()
        .map(|ys| ys.iter().map(|y| y.to_bits()).collect())
        .collect();
    assert_eq!(bits, expected(layers));
}

fn layers(count: usize, points: usize) -> Vec<Vec<f32>> {
    (0..count)
        .map(|l| {
            (0..points)
                .map(|i| 0.1 + l as f32 * 1.7 + (i % 13) as f32 * 0.3)
                .collect()
        })
        .collect()
}

#[test]
fn literal_values() {
    let data = stack::<4>(&[
        vec![1.0, 2.0, 3.0],
        vec![10.0, -20.0, 30.0],
        vec![0.5, 0.5, 0.5],
    ]);
    let totals = data.calculate_cumulative().unwrap();
    assert_eq!(totals.len(), 3);
    assert_eq!(totals[0].as_slice(), [1.0, 2.0, 3.0]);
    assert_eq!(totals[1].as_slice(), [11.0, -18.0, 33.0]);
    assert_eq!(totals[2].as_slice(), [11.5, -17.5, 33.5]);
}

#[test]
fn every_layer_count() {
    for count in 1..=8 {
        check::<16>(&layers(count, 5));
    }
}

#[test]
fn full_series_in_every_layer() {
    check::<4>(&layers(8, 4));
    check::<256>(&layers(8, 256));
}

#[test]
fn no_layers_and_no_points() {
    assert!(stack::<4>(&[]).calculate_cumulative().unwrap().is_empty());

    let totals = stack::<4>(&layers(3, 0)).calculate_cumulative().unwrap();
    assert_eq!(totals.len(), 3);
    assert!(totals.iter().all(|ys| ys.is_empty()));
}

#[test]
fn errors() {
    let unequal = [vec![1.0, 2.0], vec![1.0]];
    assert_eq!(
        stack::<4>(&unequal).calculate_cumulative().unwrap_err(),
        ChartError::DataError(DataError::BufferFull)
    );
    // Also when the first layers are already in the result.
    for bad in [f32::NAN, f32::INFINITY, f32::MAX] {
        let last = [vec![1.0, f32::MAX], vec![1.0, bad]];
        assert_eq!(
            stack::<4>(&last).calculate_cumulative().unwrap_err(),
            ChartError::DataError(DataError::InvalidDataPoint)
        );
    }
}
