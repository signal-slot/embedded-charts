//! In-place series reset and `MultiSeries::push_series` pins.
use embedded_charts::data::point::Point2D;
use embedded_charts::data::series::{DataSeries, MultiSeries, StaticDataSeries};
use embedded_charts::error::DataError;

#[cfg(feature = "animations")]
mod sliding {
    use super::*;
    use embedded_charts::data::series::SlidingWindowSeries;

    fn chrono(w: &SlidingWindowSeries<Point2D, 4>) -> Vec<f32> {
        w.iter_chronological().map(|p| p.x).collect()
    }

    #[test]
    fn clear_resets_everything() {
        let mut w: SlidingWindowSeries<Point2D, 4> = SlidingWindowSeries::new();
        for i in 0..6 {
            w.push(Point2D::new(i as f32, 0.0));
        }
        assert!(w.is_full());
        w.clear();
        assert_eq!(w.current_len(), 0);
        assert!(!w.is_full());
        assert_eq!(w.iter_chronological().count(), 0);
        assert_eq!(DataSeries::iter(&w).count(), 0);
        assert_eq!(w.get(0), None);
    }

    #[test]
    fn push_order_after_clear_and_wrap() {
        let mut w: SlidingWindowSeries<Point2D, 4> = SlidingWindowSeries::new();
        for i in 0..7 {
            w.push(Point2D::new(i as f32, 0.0));
        }
        w.clear();
        for i in 10..13 {
            w.push(Point2D::new(i as f32, 0.0));
        }
        assert_eq!(chrono(&w), vec![10.0, 11.0, 12.0]);
        for i in 13..16 {
            w.push(Point2D::new(i as f32, 0.0));
        }
        assert!(w.is_full());
        assert_eq!(chrono(&w), vec![12.0, 13.0, 14.0, 15.0]);
        assert_eq!(w.get(0).unwrap().x, 12.0);
    }
}

fn filled(n: usize) -> StaticDataSeries<Point2D, 8> {
    let mut s = StaticDataSeries::new();
    for i in 0..n {
        s.push(Point2D::new(i as f32, (i * 3) as f32)).unwrap();
    }
    s
}

#[test]
fn push_series_matches_add_series() {
    let mut a: MultiSeries<Point2D, 3, 8> = MultiSeries::new();
    let mut b: MultiSeries<Point2D, 3, 8> = MultiSeries::new();
    for i in 0..3 {
        assert_eq!(a.add_series(StaticDataSeries::new()).unwrap(), i);
        b.push_series("").unwrap();
        assert_eq!(b.series_count(), i + 1);
    }
    assert_eq!(a.series_count(), b.series_count());
    for i in 0..3 {
        let (x, y) = (a.get_series(i).unwrap(), b.get_series(i).unwrap());
        assert_eq!(x.len(), y.len());
        assert_eq!(x.label(), y.label());
    }
    assert_eq!(
        a.add_series(StaticDataSeries::new()).unwrap_err(),
        DataError::BufferFull
    );
    assert_eq!(b.push_series("x").err(), Some(DataError::BufferFull));
    assert_eq!(b.series_count(), 3);
}

#[test]
fn push_series_returns_usable_series_and_label() {
    let mut m: MultiSeries<Point2D, 2, 8> = MultiSeries::new();
    {
        let s = m.push_series("temp").unwrap();
        assert_eq!(s.label(), Some("temp"));
        s.push(Point2D::new(1.0, 2.0)).unwrap();
    }
    assert_eq!(m.get_series(0).unwrap().len(), 1);
    assert_eq!(m.get_series(0).unwrap().label(), Some("temp"));
}

#[test]
fn combined_bounds_unchanged() {
    let mut a: MultiSeries<Point2D, 2, 8> = MultiSeries::new();
    a.add_series(filled(5)).unwrap();
    a.add_series(filled(3)).unwrap();
    let mut b: MultiSeries<Point2D, 2, 8> = MultiSeries::new();
    for n in [5usize, 3] {
        let s = b.push_series("").unwrap();
        for i in 0..n {
            s.push(Point2D::new(i as f32, (i * 3) as f32)).unwrap();
        }
    }
    let (x, y) = (a.combined_bounds().unwrap(), b.combined_bounds().unwrap());
    assert_eq!(x.min_x, y.min_x);
    assert_eq!(x.max_x, y.max_x);
    assert_eq!(x.min_y, y.min_y);
    assert_eq!(x.max_y, y.max_y);
    assert_eq!(x.max_x, 4.0);
    assert_eq!(x.max_y, 12.0);
}
