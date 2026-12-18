//! `value_at` must equal `value_into` (and be unlabelled for series) for the
//! large container types, so the by-value path can fill one clone in place.

#![cfg(feature = "animations")]

use embedded_charts::animation::{
    ChartAnimator, EasingFunction, Interpolatable, MultiStateAnimator,
};
use embedded_charts::data::point::Point2D;
use embedded_charts::data::series::StaticDataSeries;

type Series = StaticDataSeries<Point2D, 256>;
type FVec = heapless::Vec<f32, 8>;

fn series(n: usize, base: f32, label: Option<&str>) -> Series {
    let mut s = match label {
        Some(l) => Series::with_label(l),
        None => Series::new(),
    };
    for i in 0..n {
        s.push(Point2D::new(i as f32 + base, 2.0 * i as f32 + base))
            .unwrap();
    }
    s
}

fn fvec(n: usize, base: f32) -> FVec {
    let mut v = FVec::new();
    for i in 0..n {
        v.push(i as f32 * 4.0 + base).unwrap();
    }
    v
}

fn same_series(a: &Series, b: &Series) -> bool {
    a.as_slice() == b.as_slice() && a.label() == b.label()
}

#[test]
fn series_value_at_equals_value_into() {
    for (nf, nt) in [(5, 5), (5, 3), (3, 5), (0, 4), (4, 0), (256, 256)] {
        let a = ChartAnimator::new(
            series(nf, 0.0, Some("from")),
            series(nt, 10.0, Some("to")),
            EasingFunction::Linear,
        );
        for p in [0, 50, 100] {
            // Start from a labelled, non-empty output: it must be reset.
            let mut out = series(7, 99.0, Some("old"));
            assert!(a.value_into(p, &mut out));
            let v = a.value_at(p).unwrap();
            assert!(same_series(&v, &out), "nf={nf} nt={nt} p={p}");
            assert_eq!(v.as_slice().len(), nf.min(nt));
            assert_eq!(v.label(), None);
        }
    }
}

#[test]
fn series_interpolate_matches_interpolate_into() {
    let f = series(4, 0.0, Some("x"));
    let t = series(6, 3.0, Some("y"));
    let mut out = series(2, 1.0, Some("z"));
    assert!(f.interpolate_into(&t, 0.5, &mut out));
    let v = f.clone().interpolate(t.clone(), 0.5).unwrap();
    assert!(same_series(&v, &out));
}

#[test]
fn vec_value_at_equals_value_into() {
    for (nf, nt) in [(5, 5), (5, 3), (3, 5), (0, 4), (8, 8)] {
        let a = ChartAnimator::new(fvec(nf, 0.0), fvec(nt, 1.0), EasingFunction::Linear);
        for p in [0, 50, 100] {
            let mut out = fvec(6, -1.0);
            assert!(a.value_into(p, &mut out));
            let v = a.value_at(p).unwrap();
            assert_eq!(v, out, "nf={nf} nt={nt} p={p}");
            assert_eq!(v.as_slice().len(), nf.min(nt));
        }
    }
}

#[test]
fn multistate_series_cases() {
    // No keyframes.
    let m = MultiStateAnimator::<Series, 3>::new();
    let mut out = series(2, 5.0, Some("keep"));
    assert!(m.value_at(50).is_none());
    assert!(!m.value_into(50, &mut out));

    // One keyframe: returned as is, label included.
    let mut m = MultiStateAnimator::<Series, 3>::new();
    m.add_keyframe(0, series(4, 0.0, Some("k0")), EasingFunction::Linear)
        .unwrap();
    for p in [0, 50, 100] {
        let mut out = Series::new();
        assert!(m.value_into(p, &mut out));
        let v = m.value_at(p).unwrap();
        assert!(same_series(&v, &out));
        assert_eq!(v.label(), Some("k0"));
    }

    // Several keyframes, mismatched lengths, and past the last one.
    m.add_keyframe(50, series(6, 10.0, Some("k1")), EasingFunction::Linear)
        .unwrap();
    m.add_keyframe(80, series(3, 20.0, Some("k2")), EasingFunction::Linear)
        .unwrap();
    for p in [0, 25, 50, 65, 80, 90, 100] {
        let mut out = series(9, 1.0, Some("old"));
        assert!(m.value_into(p, &mut out));
        let v = m.value_at(p).unwrap();
        assert!(same_series(&v, &out), "p={p}");
    }
    // Between keyframes the result is unlabelled; past the last it is the last state.
    assert_eq!(m.value_at(25).unwrap().label(), None);
    let last = m.value_at(100).unwrap();
    assert_eq!(last.label(), Some("k2"));
    assert_eq!(last.as_slice(), series(3, 20.0, None).as_slice());
}

#[test]
fn multistate_vec_cases() {
    let mut m = MultiStateAnimator::<FVec, 3>::new();
    assert!(m.value_at(10).is_none());
    m.add_keyframe(0, fvec(4, 0.0), EasingFunction::Linear)
        .unwrap();
    assert_eq!(m.value_at(70).unwrap(), fvec(4, 0.0));
    m.add_keyframe(100, fvec(2, 8.0), EasingFunction::Linear)
        .unwrap();
    for p in [0, 50, 100] {
        let mut out = fvec(8, 3.0);
        assert!(m.value_into(p, &mut out));
        assert_eq!(m.value_at(p).unwrap(), out, "p={p}");
    }
    assert_eq!(m.value_at(50).unwrap().len(), 2);
}
