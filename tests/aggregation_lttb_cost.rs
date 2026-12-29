//! LTTB reads every point a bounded number of times, also when points are NaN
//! or infinite: its time grows with the number of points, not with its square.
//!
//! Counts the reads of coordinates through a point type of its own, so the
//! result does not depend on the speed of the machine.

use embedded_charts::data::{
    aggregation::DownsamplingConfig, DataPoint, Point2D, StaticDataSeries,
};
use std::cell::Cell;

thread_local! {
    static READS: Cell<usize> = const { Cell::new(0) };
}

/// A point that counts how often its coordinates are read.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Counted(Point2D);

fn count(value: f32) -> f32 {
    READS.with(|reads| reads.set(reads.get() + 1));
    value
}

impl DataPoint for Counted {
    type X = f32;
    type Y = f32;

    fn new(x: f32, y: f32) -> Self {
        Self(Point2D::new(x, y))
    }

    fn x(&self) -> f32 {
        count(self.0.x)
    }

    fn y(&self) -> f32 {
        count(self.0.y)
    }
}

/// Coordinate reads per point when LTTB keeps a tenth of `LEN` points with the
/// y values `y(i, LEN)`.
fn reads_per_point<const LEN: usize>(y: fn(usize, usize) -> f32) -> f64 {
    let mut series: StaticDataSeries<Counted, LEN> = StaticDataSeries::new();
    for i in 0..LEN {
        series.push(Counted::new(i as f32, y(i, LEN))).unwrap();
    }
    let config = DownsamplingConfig::new().with_max_points(LEN / 10);
    let mut out: StaticDataSeries<Counted, 800> = StaticDataSeries::new();
    READS.with(|reads| reads.set(0));
    series.downsample_lttb_into(&config, &mut out).unwrap();
    let reads = READS.with(Cell::get);
    assert_eq!(out.as_slice().len(), LEN / 10);
    reads as f64 / LEN as f64
}

/// Ordinary data: takes the values 0 to 100 in no order.
fn ordinary(i: usize) -> f32 {
    (i * 37 % 101) as f32
}

/// Eight times the points must not take more reads for each of them.
#[track_caller]
fn assert_linear(name: &str, y: fn(usize, usize) -> f32) {
    let (small, large) = (reads_per_point::<1000>(y), reads_per_point::<8000>(y));
    println!("{name}: {small:.2} reads per point of 1000, {large:.2} of 8000");
    assert!(
        large < small * 1.25,
        "{name}: {small:.2} reads per point of 1000 points, but {large:.2} of 8000"
    );
    // Each bucket is visited as the next one and as the current one, in the
    // plain calculation and in the one for points that are not finite
    assert!(large < 20.0, "{name}: {large:.2} reads per point");
}

#[test]
fn ordinary_data() {
    assert_linear("ordinary", |i, _| ordinary(i));
}

#[test]
fn all_nan() {
    assert_linear("all NaN", |_, _| f32::NAN);
}

#[test]
fn all_infinite() {
    assert_linear("all infinite", |_, _| f32::INFINITY);
    assert_linear("both infinities", |i, _| {
        [f32::INFINITY, f32::NEG_INFINITY][i % 2]
    });
}

/// The sensor fails after a while, delivers nothing until late, or both.
#[test]
fn one_long_nan_run() {
    assert_linear("NaN in the middle", |i, len| {
        if (len / 10..len / 10 * 9).contains(&i) {
            f32::NAN
        } else {
            ordinary(i)
        }
    });
    assert_linear("NaN up to the last point", |i, len| {
        if i > 0 && i < len - 1 {
            f32::NAN
        } else {
            ordinary(i)
        }
    });
    assert_linear("NaN from the second point on", |i, _| {
        if i > 0 {
            f32::NAN
        } else {
            ordinary(i)
        }
    });
}

/// All values the same, so that no triangle has an area.
#[test]
fn flat_data() {
    assert_linear("flat", |_, _| 0.0);
}

/// Four runs of a fifth of the data, with ordinary data between them.
#[test]
fn several_long_nan_runs() {
    assert_linear("four NaN runs", |i, len| {
        if i % (len / 4) < len / 5 {
            f32::NAN
        } else {
            ordinary(i)
        }
    });
}

/// Single finite points, with several buckets of NaN between them.
#[test]
fn isolated_finite_points() {
    assert_linear("every 45th point finite", |i, _| {
        if i % 45 == 0 {
            ordinary(i)
        } else {
            f32::NAN
        }
    });
}
