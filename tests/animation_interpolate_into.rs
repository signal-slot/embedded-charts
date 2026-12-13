//! Pins the results of `ChartAnimator::value_at` and
//! `MultiStateAnimator::value_at` for the series types the animated charts use
//! (`heapless::Vec<f32, N>`, `StaticDataSeries<Point2D, 256>` and, with the
//! stacked charts, `StackedData<Point2D, 256>`), so the in-place
//! interpolation path can be checked against them.
//!
//! All inputs and expected values are exactly representable in `f32` and the
//! interpolation is plain `a + (b - a) * t` arithmetic, so the comparisons are
//! exact and independent of the math backend.

#![cfg(feature = "animations")]

use embedded_charts::animation::{ChartAnimator, EasingFunction, MultiStateAnimator};

type FVec<const N: usize> = heapless::Vec<f32, N>;

fn fvec<const N: usize>(values: &[f32]) -> FVec<N> {
    let mut v = FVec::<N>::new();
    for &x in values {
        v.push(x).unwrap();
    }
    v
}

/// Compare two float slices bit for bit.
fn assert_bits_eq(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert_eq!(a.to_bits(), e.to_bits(), "{actual:?} vs {expected:?}");
    }
}

#[test]
fn vec_equal_lengths_linear() {
    let from = fvec::<8>(&[0.0, 10.0, 20.0, 30.0]);
    let to = fvec::<8>(&[100.0, 30.0, -20.0, 31.0]);
    let animator = ChartAnimator::new(from, to, EasingFunction::Linear);

    assert_bits_eq(&animator.value_at(0).unwrap(), &[0.0, 10.0, 20.0, 30.0]);
    assert_bits_eq(&animator.value_at(50).unwrap(), &[50.0, 20.0, 0.0, 30.5]);
    assert_bits_eq(
        &animator.value_at(100).unwrap(),
        &[100.0, 30.0, -20.0, 31.0],
    );
}

#[test]
fn vec_eased_progress() {
    let from = fvec::<4>(&[0.0, 16.0]);
    let to = fvec::<4>(&[100.0, 0.0]);
    // EaseIn at 25 % -> t = 0.0625.
    let animator = ChartAnimator::new(from.clone(), to.clone(), EasingFunction::EaseIn);
    assert_bits_eq(&animator.value_at(25).unwrap(), &[6.25, 15.0]);
    // EaseInOut at 50 % -> t = 0.5.
    let animator = ChartAnimator::new(from, to, EasingFunction::EaseInOut);
    assert_bits_eq(&animator.value_at(50).unwrap(), &[50.0, 8.0]);
}

#[test]
fn vec_different_lengths_shorter_wins() {
    let long = fvec::<8>(&[0.0, 10.0, 20.0, 30.0, 40.0]);
    let short = fvec::<8>(&[100.0, 30.0]);

    let animator = ChartAnimator::new(long.clone(), short.clone(), EasingFunction::Linear);
    assert_bits_eq(&animator.value_at(0).unwrap(), &[0.0, 10.0]);
    assert_bits_eq(&animator.value_at(50).unwrap(), &[50.0, 20.0]);
    assert_bits_eq(&animator.value_at(100).unwrap(), &[100.0, 30.0]);

    let animator = ChartAnimator::new(short, long, EasingFunction::Linear);
    assert_bits_eq(&animator.value_at(0).unwrap(), &[100.0, 30.0]);
    assert_bits_eq(&animator.value_at(50).unwrap(), &[50.0, 20.0]);
    assert_bits_eq(&animator.value_at(100).unwrap(), &[0.0, 10.0]);
}

#[test]
fn vec_empty_and_full_capacity() {
    let animator = ChartAnimator::new(fvec::<4>(&[]), fvec::<4>(&[1.0]), EasingFunction::Linear);
    assert_bits_eq(&animator.value_at(50).unwrap(), &[]);

    let animator = ChartAnimator::new(
        fvec::<4>(&[0.0, 2.0, 4.0, 6.0]),
        fvec::<4>(&[2.0, 4.0, 6.0, 8.0]),
        EasingFunction::Linear,
    );
    assert_bits_eq(&animator.value_at(50).unwrap(), &[1.0, 3.0, 5.0, 7.0]);
}

#[test]
fn multi_state_vec() {
    let mut animator: MultiStateAnimator<FVec<8>, 4> = MultiStateAnimator::new();
    assert!(animator.value_at(50).is_none());

    animator
        .add_keyframe(0, fvec(&[0.0, 0.0, 0.0]), EasingFunction::Linear)
        .unwrap();
    // A single keyframe is returned as is at every progress.
    assert_bits_eq(&animator.value_at(70).unwrap(), &[0.0, 0.0, 0.0]);

    animator
        .add_keyframe(50, fvec(&[40.0, 80.0, 120.0]), EasingFunction::Linear)
        .unwrap();
    animator
        .add_keyframe(100, fvec(&[0.0, 8.0]), EasingFunction::EaseIn)
        .unwrap();

    assert_bits_eq(&animator.value_at(0).unwrap(), &[0.0, 0.0, 0.0]);
    // 25 lies halfway between keyframes 0 and 50 (linear).
    assert_bits_eq(&animator.value_at(25).unwrap(), &[20.0, 40.0, 60.0]);
    // At 50 the pair (50, 100) is interpolated at t = 0, so the shorter
    // keyframe at 100 truncates the result.
    assert_bits_eq(&animator.value_at(50).unwrap(), &[40.0, 80.0]);
    // 75 is halfway from 50 to 100 with EaseIn -> t = 0.25.
    assert_bits_eq(&animator.value_at(75).unwrap(), &[30.0, 62.0]);
    // Past the last keyframe its state is returned unchanged.
    assert_bits_eq(&animator.value_at(100).unwrap(), &[0.0, 8.0]);
}

#[cfg(feature = "line")]
mod series {
    use super::*;
    use embedded_charts::data::{DataSeries, Point2D, StaticDataSeries};

    pub type Series = StaticDataSeries<Point2D, 256>;

    pub fn series(points: &[(f32, f32)], label: Option<&str>) -> Series {
        let mut s = match label {
            Some(l) => Series::with_label(l),
            None => Series::new(),
        };
        for &(x, y) in points {
            s.push(Point2D::new(x, y)).unwrap();
        }
        s
    }

    pub fn assert_series(actual: &Series, expected: &[(f32, f32)]) {
        assert_eq!(actual.len(), expected.len());
        for (p, &(x, y)) in actual.as_slice().iter().zip(expected) {
            assert_eq!(p.x.to_bits(), x.to_bits(), "{:?} vs {expected:?}", p);
            assert_eq!(p.y.to_bits(), y.to_bits(), "{:?} vs {expected:?}", p);
        }
    }

    #[test]
    fn series_equal_lengths() {
        let from = series(&[(0.0, 10.0), (1.0, 20.0), (2.0, 30.0)], Some("from"));
        let to = series(&[(0.0, 30.0), (3.0, 0.0), (2.0, 31.0)], Some("to"));
        let animator = ChartAnimator::new(from, to, EasingFunction::Linear);

        let at0 = animator.value_at(0).unwrap();
        assert_series(&at0, &[(0.0, 10.0), (1.0, 20.0), (2.0, 30.0)]);
        // The interpolated series carries no label.
        assert_eq!(at0.label(), None);
        let at50 = animator.value_at(50).unwrap();
        assert_series(&at50, &[(0.0, 20.0), (2.0, 10.0), (2.0, 30.5)]);
        assert_eq!(at50.label(), None);
        assert_series(
            &animator.value_at(100).unwrap(),
            &[(0.0, 30.0), (3.0, 0.0), (2.0, 31.0)],
        );
    }

    #[test]
    fn series_different_lengths_shorter_wins() {
        let from = series(&[(0.0, 0.0), (1.0, 4.0), (2.0, 8.0), (3.0, 12.0)], None);
        let to = series(&[(0.0, 2.0), (1.0, 6.0)], None);
        let animator = ChartAnimator::new(from, to, EasingFunction::Linear);
        assert_series(&animator.value_at(0).unwrap(), &[(0.0, 0.0), (1.0, 4.0)]);
        assert_series(&animator.value_at(50).unwrap(), &[(0.0, 1.0), (1.0, 5.0)]);
        assert_series(&animator.value_at(100).unwrap(), &[(0.0, 2.0), (1.0, 6.0)]);
    }

    #[test]
    fn series_full_capacity() {
        let mut from = Series::new();
        let mut to = Series::new();
        for i in 0..256 {
            from.push(Point2D::new(i as f32, 0.0)).unwrap();
            to.push(Point2D::new(i as f32, 2.0 * i as f32)).unwrap();
        }
        let animator = ChartAnimator::new(from, to, EasingFunction::Linear);
        let mid = animator.value_at(50).unwrap();
        assert_eq!(mid.len(), 256);
        for (i, p) in mid.as_slice().iter().enumerate() {
            assert_eq!(p.x.to_bits(), (i as f32).to_bits());
            assert_eq!(p.y.to_bits(), (i as f32).to_bits());
        }
    }

    #[test]
    fn multi_state_series() {
        let mut animator: MultiStateAnimator<Series, 4> = MultiStateAnimator::new();
        animator
            .add_keyframe(
                0,
                series(&[(0.0, 0.0), (1.0, 0.0)], None),
                EasingFunction::Linear,
            )
            .unwrap();
        animator
            .add_keyframe(
                100,
                series(&[(0.0, 40.0), (1.0, 80.0)], Some("end")),
                EasingFunction::Linear,
            )
            .unwrap();
        assert_series(&animator.value_at(0).unwrap(), &[(0.0, 0.0), (1.0, 0.0)]);
        let mid = animator.value_at(50).unwrap();
        assert_series(&mid, &[(0.0, 20.0), (1.0, 40.0)]);
        assert_eq!(mid.label(), None);
        // The last keyframe is returned as is, label included.
        let end = animator.value_at(100).unwrap();
        assert_series(&end, &[(0.0, 40.0), (1.0, 80.0)]);
        assert_eq!(end.label(), Some("end"));
    }
}

#[cfg(feature = "stacked-charts")]
mod stacked {
    use super::series::{assert_series, series};
    use super::*;
    use embedded_charts::chart::StackedData;
    use embedded_charts::data::Point2D;
    use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

    pub type Stacked = StackedData<Point2D, 256>;

    /// One layer: its points, label and colour.
    pub type Layer<'a> = (&'a [(f32, f32)], &'a str, Rgb565);

    pub fn stacked(layers: &[Layer<'_>]) -> Stacked {
        let mut s = Stacked::new();
        for &(points, label, color) in layers {
            s.add_layer(series(points, None), label, color).unwrap();
        }
        s
    }

    #[test]
    fn stacked_layers() {
        let from = stacked(&[
            (&[(0.0, 0.0), (1.0, 10.0)], "a", Rgb565::RED),
            (&[(0.0, 4.0), (1.0, 6.0), (2.0, 8.0)], "b", Rgb565::GREEN),
            (&[(0.0, 1.0)], "c", Rgb565::BLUE),
        ]);
        let to = stacked(&[
            (&[(0.0, 20.0), (1.0, 30.0)], "x", Rgb565::BLACK),
            (&[(0.0, 8.0), (1.0, 2.0)], "y", Rgb565::WHITE),
        ]);
        let animator = ChartAnimator::new(from, to, EasingFunction::Linear);

        for (progress, l0, l1) in [
            (
                0u8,
                [(0.0f32, 0.0f32), (1.0, 10.0)],
                [(0.0f32, 4.0f32), (1.0, 6.0)],
            ),
            (50, [(0.0, 10.0), (1.0, 20.0)], [(0.0, 6.0), (1.0, 4.0)]),
            (100, [(0.0, 20.0), (1.0, 30.0)], [(0.0, 8.0), (1.0, 2.0)]),
        ] {
            let v = animator.value_at(progress).unwrap();
            // The shorter layer count and the shorter layer win.
            assert_eq!(v.layer_count(), 2);
            assert_series(v.layer(0).unwrap(), &l0);
            assert_series(v.layer(1).unwrap(), &l1);
            // Labels and colours come from the `from` state.
            assert_eq!(v.label(0), Some("a"));
            assert_eq!(v.label(1), Some("b"));
            assert_eq!(v.color(0), Some(Rgb565::RED));
            assert_eq!(v.color(1), Some(Rgb565::GREEN));
            assert_eq!(v.layer(0).unwrap().label(), None);
        }
    }
}
