//! `StaticDataSeries::clone` gives an equal, independent series.
//!
//! For 01-series-clone-in-place.patch. Cargo does not compile this file here:
//! copy it to `tests/series_clone.rs` together with the patch. It states what
//! must stay the same, so it passes without the patch too; the stack that the
//! patch saves is measured by check.sh.

use embedded_charts::data::{DataPoint, IntPoint, Point2D, StaticDataSeries};

fn filled<const N: usize>(points: usize) -> StaticDataSeries<Point2D, N> {
    let mut series = StaticDataSeries::new();
    for i in 0..points {
        series
            .push(Point2D::new(i as f32, 0.5 - i as f32 * 1.25))
            .unwrap();
    }
    series
}

fn assert_same<T, const N: usize>(a: &StaticDataSeries<T, N>, b: &StaticDataSeries<T, N>)
where
    T: DataPoint + PartialEq + core::fmt::Debug,
{
    assert_eq!(a.as_slice(), b.as_slice());
    assert_eq!(a.label(), b.label());
    assert_eq!(a.is_full(), b.is_full());
    assert_eq!(a.remaining_capacity(), b.remaining_capacity());
}

#[test]
fn every_length_up_to_full() {
    for points in 0..=8 {
        let series = filled::<8>(points);
        let copy = series.clone();
        assert_eq!(copy.as_slice().len(), points);
        assert_same(&series, &copy);
    }
}

#[test]
fn full_series_of_the_chart_capacity() {
    let mut series = filled::<256>(256);
    series.set_label("full");
    let mut copy = series.clone();
    assert_same(&series, &copy);
    assert!(copy.is_full());
    assert!(copy.push(Point2D::new(0.0, 0.0)).is_err());
}

#[test]
fn labels() {
    let longest = "a label of exactly 32 bytes 1234";
    assert_eq!(longest.len(), 32);
    for label in ["", "short", longest, "ラベル"] {
        let mut series = filled::<4>(2);
        series.set_label(label);
        let copy = series.clone();
        assert_eq!(copy.label(), Some(label));
        assert_same(&series, &copy);
    }
    // No label is not the same as an empty one.
    assert_eq!(filled::<4>(2).clone().label(), None);
}

#[test]
fn values_keep_their_bits() {
    let mut series = StaticDataSeries::<Point2D, 4>::new();
    let odd = f32::from_bits(0xffc0_0001);
    series.push(Point2D::new(-0.0, odd)).unwrap();
    series
        .push(Point2D::new(f32::INFINITY, f32::MIN_POSITIVE / 2.0))
        .unwrap();
    let bits = |s: &StaticDataSeries<Point2D, 4>| -> Vec<(u32, u32)> {
        s.as_slice()
            .iter()
            .map(|p| (p.x.to_bits(), p.y.to_bits()))
            .collect()
    };
    assert_eq!(bits(&series.clone()), bits(&series));
}

#[test]
fn copy_is_independent() {
    let mut series = filled::<8>(3);
    series.set_label("original");
    let mut copy = series.clone();
    copy.push(Point2D::new(9.0, 9.0)).unwrap();
    copy.set_label("copy");
    assert_eq!(series.as_slice(), filled::<8>(3).as_slice());
    assert_eq!(series.label(), Some("original"));

    series.clear();
    assert_eq!(copy.as_slice().len(), 4);
    assert_eq!(copy.label(), Some("copy"));
}

#[test]
fn other_point_types() {
    let mut series = StaticDataSeries::<IntPoint, 3>::with_label("integers");
    for i in 0..3 {
        series.push(IntPoint::new(i, i32::MAX - i)).unwrap();
    }
    assert_same(&series, &series.clone());
}
