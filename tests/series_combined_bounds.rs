//! `MultiSeries::combined_bounds` skips series without usable points.

use embedded_charts::data::point::Point2D;
use embedded_charts::data::series::{MultiSeries, StaticDataSeries};
use embedded_charts::error::DataError;

fn multi(series: &[&[(f32, f32)]]) -> MultiSeries<Point2D, 4, 4> {
    let mut m = MultiSeries::new();
    for points in series {
        let mut s = StaticDataSeries::new();
        for &(x, y) in *points {
            s.push(Point2D::new(x, y)).unwrap();
        }
        m.add_series(s).unwrap();
    }
    m
}

fn limits(series: &[&[(f32, f32)]]) -> Result<(f32, f32, f32, f32), DataError> {
    multi(series)
        .combined_bounds()
        .map(|b| (b.min_x, b.max_x, b.min_y, b.max_y))
}

const A: &[(f32, f32)] = &[(1.0, 2.0), (3.0, 4.0)];
const B: &[(f32, f32)] = &[(-1.0, 5.0), (2.0, 9.0)];
const NAN: &[(f32, f32)] = &[(f32::NAN, 100.0), (100.0, f32::NAN)];
const BOTH: Result<(f32, f32, f32, f32), DataError> = Ok((-1.0, 3.0, 2.0, 9.0));

#[test]
fn empty_series_first() {
    assert_eq!(limits(&[&[], A, B]), BOTH);
}

#[test]
fn empty_series_in_the_middle() {
    assert_eq!(limits(&[A, &[], B]), BOTH);
}

#[test]
fn empty_series_last() {
    assert_eq!(limits(&[A, B, &[]]), BOTH);
}

#[test]
fn pushed_series_without_data_yet() {
    let mut m = multi(&[A, B]);
    m.push_series("waiting").unwrap();
    let b = m.combined_bounds().unwrap();
    assert_eq!((b.min_x, b.max_x, b.min_y, b.max_y), (-1.0, 3.0, 2.0, 9.0));
}

#[test]
fn all_series_empty() {
    assert_eq!(limits(&[]), Err(DataError::InsufficientData));
    assert_eq!(limits(&[&[]]), Err(DataError::InsufficientData));
    assert_eq!(limits(&[&[], &[], &[]]), Err(DataError::InsufficientData));
}

#[test]
fn only_nan_points() {
    assert_eq!(limits(&[NAN]), Err(DataError::InsufficientData));
    assert_eq!(limits(&[NAN, &[], NAN]), Err(DataError::InsufficientData));
    assert_eq!(limits(&[NAN, A, B]), BOTH);
    assert_eq!(limits(&[A, NAN, B]), BOTH);
    assert_eq!(limits(&[A, B, NAN]), BOTH);
}
