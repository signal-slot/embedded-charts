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

// The series helpers below use only `embedded_charts::data`, which is always
// available, so they are not tied to the `line` chart feature.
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

// ---------------------------------------------------------------------------
// In-place path: `Interpolatable::interpolate_into` and the animators'
// `value_into` must give exactly what the by-value path gives, whatever `out`
// held before.
// ---------------------------------------------------------------------------

mod in_place {
    use super::*;
    use embedded_charts::animation::Interpolatable;

    /// A user type implementing only `interpolate`: the provided
    /// `interpolate_into` keeps it compiling and working.
    #[derive(Clone, Debug, PartialEq)]
    struct Pair(i32, i32);

    impl Interpolatable for Pair {
        fn interpolate(self, other: Self, progress: f32) -> Option<Self> {
            if progress > 1.0 {
                return None;
            }
            Some(Pair(
                self.0.interpolate(other.0, progress)?,
                self.1.interpolate(other.1, progress)?,
            ))
        }
    }

    #[test]
    fn default_method_matches_interpolate() {
        let mut out = Pair(-1, -1);
        assert!(Pair(0, 10).interpolate_into(&Pair(10, 30), 0.5, &mut out));
        assert_eq!(out, Pair(5, 20));
        assert!(!Pair(0, 10).interpolate_into(&Pair(10, 30), 2.0, &mut out));

        let mut f = 0.0f32;
        assert!(2.0f32.interpolate_into(&4.0, 0.25, &mut f));
        assert_eq!(f, 2.5);

        let animator = ChartAnimator::new(Pair(0, 0), Pair(100, 200), EasingFunction::EaseOut);
        let mut out = Pair(7, 7);
        for p in 0..=100 {
            assert!(animator.value_into(p, &mut out));
            assert_eq!(Some(out.clone()), animator.value_at(p));
        }
    }

    #[test]
    fn vec_value_into_matches_value_at() {
        let long = fvec::<8>(&[0.0, 10.0, 20.0, 30.0, 40.0]);
        let short = fvec::<8>(&[100.0, 30.0, -3.0]);
        for (from, to) in [(long.clone(), short.clone()), (short, long.clone())] {
            for easing in [
                EasingFunction::Linear,
                EasingFunction::EaseIn,
                EasingFunction::EaseOut,
                EasingFunction::EaseInOut,
            ] {
                let animator = ChartAnimator::new(from.clone(), to.clone(), easing);
                // Start from a longer, unrelated vector: it must be replaced.
                let mut out = fvec::<8>(&[9.0; 8]);
                for p in 0..=100 {
                    assert!(animator.value_into(p, &mut out));
                    assert_bits_eq(&out, &animator.value_at(p).unwrap());
                }
            }
        }

        let mut out = fvec::<8>(&[1.0]);
        assert!(long.interpolate_into(&fvec(&[]), 0.5, &mut out));
        assert!(out.is_empty());
    }

    #[test]
    fn vec_value_into_pinned() {
        let animator = ChartAnimator::new(
            fvec::<8>(&[0.0, 10.0, 20.0, 30.0]),
            fvec::<8>(&[100.0, 30.0, -20.0, 31.0]),
            EasingFunction::Linear,
        );
        let mut out = FVec::<8>::new();
        assert!(animator.value_into(50, &mut out));
        assert_bits_eq(&out, &[50.0, 20.0, 0.0, 30.5]);
        assert!(animator.value_into(100, &mut out));
        assert_bits_eq(&out, &[100.0, 30.0, -20.0, 31.0]);
    }

    #[test]
    fn multi_state_vec_value_into() {
        let mut animator: MultiStateAnimator<FVec<8>, 4> = MultiStateAnimator::new();
        let mut out = fvec::<8>(&[5.0]);
        // No keyframes: false, `out` untouched.
        assert!(!animator.value_into(50, &mut out));
        assert_bits_eq(&out, &[5.0]);

        animator
            .add_keyframe(0, fvec(&[0.0, 0.0, 0.0]), EasingFunction::Linear)
            .unwrap();
        assert!(animator.value_into(70, &mut out));
        assert_bits_eq(&out, &[0.0, 0.0, 0.0]);

        animator
            .add_keyframe(50, fvec(&[40.0, 80.0, 120.0]), EasingFunction::Linear)
            .unwrap();
        animator
            .add_keyframe(100, fvec(&[0.0, 8.0]), EasingFunction::EaseIn)
            .unwrap();
        for (p, expected) in [
            (0u8, &[0.0f32, 0.0, 0.0][..]),
            (25, &[20.0, 40.0, 60.0]),
            (50, &[40.0, 80.0]),
            (75, &[30.0, 62.0]),
            (100, &[0.0, 8.0]),
        ] {
            assert!(animator.value_into(p, &mut out));
            assert_bits_eq(&out, expected);
        }
        for p in 0..=100 {
            assert!(animator.value_into(p, &mut out));
            assert_bits_eq(&out, &animator.value_at(p).unwrap());
        }
    }

    #[cfg(feature = "line")]
    mod series {
        use super::super::series::{assert_series, series, Series};
        use super::*;
        use embedded_charts::chart::AnimatedLineChart;
        use embedded_charts::data::DataSeries;
        use embedded_graphics::pixelcolor::Rgb565;

        fn assert_same(a: &Series, b: &Series) {
            assert_eq!(a.label(), b.label());
            assert_eq!(a.len(), b.len());
            for (p, q) in a.as_slice().iter().zip(b.as_slice()) {
                assert_eq!(p.x.to_bits(), q.x.to_bits());
                assert_eq!(p.y.to_bits(), q.y.to_bits());
            }
        }

        #[test]
        fn series_value_into_matches_value_at() {
            let from = series(&[(0.0, 10.0), (1.0, 20.0), (2.0, 30.0)], Some("from"));
            let to = series(&[(0.0, 30.0), (3.0, 0.0)], Some("to"));
            let animator = ChartAnimator::new(from, to, EasingFunction::EaseInOut);
            // A labelled, longer `out` must come back unlabelled and replaced.
            let mut out = series(&[(9.0, 9.0); 5], Some("stale"));
            for p in 0..=100 {
                assert!(animator.value_into(p, &mut out));
                assert_same(&out, &animator.value_at(p).unwrap());
            }
            assert_eq!(out.label(), None);
        }

        #[test]
        fn series_value_into_pinned() {
            let animator = ChartAnimator::new(
                series(&[(0.0, 10.0), (1.0, 20.0), (2.0, 30.0)], None),
                series(&[(0.0, 30.0), (3.0, 0.0), (2.0, 31.0)], None),
                EasingFunction::Linear,
            );
            let mut out = Series::new();
            assert!(animator.value_into(50, &mut out));
            assert_series(&out, &[(0.0, 20.0), (2.0, 10.0), (2.0, 30.5)]);
        }

        #[test]
        fn multi_state_series_value_into() {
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
            let mut out = series(&[(5.0, 5.0)], Some("stale"));
            for p in 0..=100 {
                assert!(animator.value_into(p, &mut out));
                assert_same(&out, &animator.value_at(p).unwrap());
            }
            // The last keyframe is copied as is, label included.
            assert_eq!(out.label(), Some("end"));
        }

        #[test]
        fn line_chart_interpolate_with_animator() {
            let from = series(&[(0.0, 10.0), (1.0, 20.0)], Some("from"));
            let to = series(&[(0.0, 30.0), (1.0, 0.0)], None);
            let animator = ChartAnimator::new(from, to, EasingFunction::Linear);
            for p in [0u8, 33, 50, 100] {
                let via_chart =
                    AnimatedLineChart::<Rgb565>::interpolate_with_animator(&animator, p).unwrap();
                assert_same(&via_chart, &animator.value_at(p).unwrap());
            }
            let mid =
                AnimatedLineChart::<Rgb565>::interpolate_with_animator(&animator, 50).unwrap();
            assert_series(&mid, &[(0.0, 20.0), (1.0, 10.0)]);
        }
    }

    #[cfg(feature = "stacked-charts")]
    mod stacked {
        use super::super::series::series;
        use super::super::stacked::{stacked, Stacked};
        use super::*;
        use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

        fn assert_same(a: &Stacked, b: &Stacked) {
            assert_eq!(a.layer_count(), b.layer_count());
            for i in 0..a.layer_count() {
                assert_eq!(a.label(i), b.label(i));
                assert_eq!(a.color(i), b.color(i));
                let (la, lb) = (a.layer(i).unwrap(), b.layer(i).unwrap());
                assert_eq!(la.label(), lb.label());
                assert_eq!(la.as_slice().len(), lb.as_slice().len());
                for (p, q) in la.as_slice().iter().zip(lb.as_slice()) {
                    assert_eq!(p.x.to_bits(), q.x.to_bits());
                    assert_eq!(p.y.to_bits(), q.y.to_bits());
                }
            }
        }

        #[test]
        fn stacked_value_into_matches_value_at() {
            let from = stacked(&[
                (&[(0.0, 0.0), (1.0, 10.0)], "a", Rgb565::RED),
                (&[(0.0, 4.0), (1.0, 6.0), (2.0, 8.0)], "b", Rgb565::GREEN),
                (&[(0.0, 1.0)], "c", Rgb565::BLUE),
            ]);
            let to = stacked(&[
                (&[(0.0, 20.0), (1.0, 30.0)], "x", Rgb565::BLACK),
                (&[(0.0, 8.0), (1.0, 2.0)], "y", Rgb565::WHITE),
            ]);
            let animator = ChartAnimator::new(from.clone(), to.clone(), EasingFunction::EaseIn);

            // `out` starts with more layers, labelled layer series and other
            // metadata: all of it must be replaced.
            let mut out = stacked(&[
                (&[(9.0, 9.0); 4], "p", Rgb565::YELLOW),
                (&[(9.0, 9.0)], "q", Rgb565::CYAN),
                (&[], "r", Rgb565::MAGENTA),
                (&[(1.0, 1.0)], "s", Rgb565::BLACK),
            ]);
            let mut labelled = Stacked::new();
            labelled
                .add_layer(series(&[(1.0, 1.0)], Some("stale")), "z", Rgb565::RED)
                .unwrap();
            for p in 0..=100 {
                assert!(animator.value_into(p, &mut out));
                assert_same(&out, &animator.value_at(p).unwrap());
                assert!(animator.value_into(p, &mut labelled));
                assert_same(&labelled, &animator.value_at(p).unwrap());
            }

            // Growing from an empty `out` (more layers than it holds).
            let reverse = ChartAnimator::new(to, from, EasingFunction::Linear);
            let mut out = Stacked::new();
            assert!(reverse.value_into(50, &mut out));
            assert_same(&out, &reverse.value_at(50).unwrap());
            assert_eq!(out.layer_count(), 2);
            assert_eq!(out.label(0), Some("x"));
        }
    }
}
