//! Robustness properties for the heatmap chart: no panic for any grid, ramp,
//! range, style or viewport, and nothing drawn outside the viewport.
#![cfg(feature = "heatmap")]

mod robustness_support;

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_charts::error::ChartError;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    Pixel,
};
use proptest::prelude::*;
use robustness_support::*;

/// Target that discards everything quickly (fill_solid is O(1)), so huge
/// viewports can be drawn without iterating billions of pixels.
struct Sink;

impl OriginDimensions for Sink {
    fn size(&self) -> Size {
        Size::new(u32::MAX / 2, u32::MAX / 2)
    }
}

impl DrawTarget for Sink {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        p: I,
    ) -> Result<(), Self::Error> {
        p.into_iter().take(1).for_each(drop);
        Ok(())
    }
    fn fill_solid(&mut self, _a: &Rectangle, _c: Rgb565) -> Result<(), Self::Error> {
        Ok(())
    }
}

fn ramp() -> ColorRamp<Rgb565, 4> {
    ColorRamp::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED]).unwrap()
}

fn chart(
    range: Option<(f32, f32)>,
    gap: u32,
    margins: Margins,
    border: Option<u32>,
    bg: bool,
) -> Option<HeatmapChart<Rgb565, 4>> {
    let mut b = HeatmapChart::<Rgb565, 4>::builder()
        .ramp(ramp())
        .cell_gap(gap)
        .margins(margins);
    if let Some((lo, hi)) = range {
        b = b.value_range(lo, hi);
    }
    if let Some(w) = border {
        b = b.cell_border(Rgb565::WHITE, w);
    }
    if bg {
        b = b.background(Rgb565::BLACK);
    }
    b.build().ok()
}

fn margins_strategy() -> impl Strategy<Value = Margins> {
    let m = prop_oneof![Just(0u32), 0u32..20, Just(u32::MAX), Just(u32::MAX / 2)];
    (m.clone(), m.clone(), m.clone(), m).prop_map(|(top, right, bottom, left)| Margins {
        top,
        right,
        bottom,
        left,
    })
}

fn gap_strategy() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        0u32..8,
        Just(u32::MAX),
        Just(u32::MAX / 2),
        Just(1u32 << 31)
    ]
}

fn grid<const C: usize, const R: usize>(vals: &[f32]) -> HeatmapData<C, R> {
    let mut d = HeatmapData::<C, R>::new();
    let mut i = 0;
    for r in 0..R {
        for c in 0..C {
            let _ = d.set(c, r, vals[i % vals.len()]);
            i += 1;
        }
    }
    d
}

/// Viewport with an extreme top-left corner and a modest size, so that
/// drawing into a pixel-counting target stays fast.
fn corner_viewport() -> impl Strategy<Value = Rectangle> {
    let c = prop_oneof![
        Just(i32::MIN),
        Just(i32::MAX),
        (0i32..40).prop_map(|d| i32::MIN + d),
        (0i32..40).prop_map(|d| i32::MAX - d),
        -50i32..50,
    ];
    (c.clone(), c, 0u32..80, 0u32..80)
        .prop_map(|(x, y, w, h)| Rectangle::new(Point::new(x, y), Size::new(w, h)))
}

/// Draw one grid shape into `target`; used for several const-generic shapes.
fn draw_all<D: DrawTarget<Color = Rgb565>>(
    ch: &HeatmapChart<Rgb565, 4>,
    vals: &[f32],
    vp: Rectangle,
    t: &mut D,
) {
    let _ = ch.draw(&grid::<0, 0>(vals), vp, t);
    let _ = ch.draw(&grid::<0, 5>(vals), vp, t);
    let _ = ch.draw(&grid::<5, 0>(vals), vp, t);
    let _ = ch.draw(&grid::<1, 1>(vals), vp, t);
    let _ = ch.draw(&grid::<7, 3>(vals), vp, t);
    let _ = ch.draw(&grid::<40, 40>(vals), vp, t);
    let _ = ch.cell_size::<7, 3>(vp);
}

proptest! {
    /// Any values, range, gap, margins, viewport (up to u32::MAX wide).
    #[test]
    fn draw_never_panics_any_viewport(
        vals in proptest::collection::vec(adversarial_f32(), 1..16),
        lo in adversarial_f32(),
        hi in adversarial_f32(),
        use_range in any::<bool>(),
        gap in gap_strategy(),
        margins in margins_strategy(),
        border in proptest::option::of(0u32..4),
        bg in any::<bool>(),
        vp in adversarial_viewport(),
    ) {
        let range = if use_range { Some((lo, hi)) } else { None };
        if let Some(ch) = chart(range, gap, margins, border, bg) {
            draw_all(&ch, &vals, vp, &mut Sink);
        }
    }

    /// Extreme top-left corners with pixel-level accounting; never panics.
    #[test]
    fn draw_never_panics_extreme_corner(
        vals in proptest::collection::vec(adversarial_f32(), 1..16),
        gap in 0u32..4,
        border in proptest::option::of(0u32..3),
        bg in any::<bool>(),
        vp in corner_viewport(),
    ) {
        if let Some(ch) = chart(None, gap, Margins::all(0), border, bg) {
            draw_all(&ch, &vals, vp, &mut RecordingTarget::<Rgb565>::new());
        }
    }

    /// Nothing is drawn outside the viewport (grid lies in the viewport minus
    /// margins; background fills exactly the viewport).
    #[test]
    fn draw_stays_inside_viewport(
        vals in proptest::collection::vec(adversarial_f32(), 1..16),
        lo in adversarial_f32(),
        hi in adversarial_f32(),
        use_range in any::<bool>(),
        gap in 0u32..6,
        m in 0u32..30,
        border in proptest::option::of(0u32..4),
        bg in any::<bool>(),
        vp in normal_viewport(),
    ) {
        let range = if use_range { Some((lo, hi)) } else { None };
        if let Some(ch) = chart(range, gap, Margins::all(m), border, bg) {
            let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
            draw_all(&ch, &vals, vp, &mut t);
            t.assert_inside();
        }
    }

    /// Small viewports (0, 1, below the margins) stay inside too.
    #[test]
    fn tiny_viewports_stay_inside(
        vals in proptest::collection::vec(adversarial_f32(), 1..8),
        w in 0u32..4, h in 0u32..4, m in 0u32..4, gap in 0u32..4,
        x in -10i32..10, y in -10i32..10,
    ) {
        let vp = Rectangle::new(Point::new(x, y), Size::new(w, h));
        let ch = chart(None, gap, Margins::all(m), Some(1), true).unwrap();
        let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
        draw_all(&ch, &vals, vp, &mut t);
        t.assert_inside();
    }

    /// Ramp lookups and normalisation accept any float.
    #[test]
    fn ramp_and_normalize_total(
        v in adversarial_f32(), lo in adversarial_f32(), hi in adversarial_f32(),
        pos in adversarial_f32(),
    ) {
        let n = HeatmapChart::<Rgb565, 4>::normalize(v, lo, hi);
        prop_assert!((0.0..=1.0).contains(&n));
        let mut r = ramp();
        let _ = r.add_stop(pos, Rgb565::WHITE);
        let _ = r.color_at(v);
        let _ = r.color_at_blended(v);
        let _ = r.color_at_blended(pos);
        let _ = ColorRamp::<Rgb565, 4>::new().color_at_blended(v);
    }

    /// Out-of-range cell indices return an error / None; full ramp returns Err.
    #[test]
    fn indices_and_capacity(c in any::<usize>(), r in any::<usize>(), v in adversarial_f32()) {
        let mut d = HeatmapData::<3, 2>::new();
        let inside = c < 3 && r < 2;
        prop_assert_eq!(d.set(c, r, v).is_ok(), inside);
        prop_assert_eq!(d.get(c, r).is_some(), inside);
        let _ = d.min();
        let _ = d.max();
        let mut ramp = ColorRamp::<Rgb565, 2>::new();
        ramp.add_stop(0.0, Rgb565::RED).unwrap();
        ramp.add_stop(1.0, Rgb565::RED).unwrap();
        prop_assert_eq!(ramp.add_stop(v, Rgb565::RED), Err(ChartError::MemoryFull));
        prop_assert!(ColorRamp::<Rgb565, 2>::from_colors(&[Rgb565::RED; 3]).is_err());
    }
}

#[test]
fn builder_rejects_bad_ranges_without_panic() {
    for (lo, hi) in [(f32::NAN, 1.0), (1.0, f32::NAN), (2.0, 1.0)] {
        assert!(chart(Some((lo, hi)), 0, Margins::all(0), None, false).is_none());
    }
    assert!(chart(Some((1.0, 1.0)), 0, Margins::all(0), None, false).is_some());
    assert!(HeatmapChart::<Rgb565, 4>::builder().build().is_err());
}

#[test]
fn zero_sized_grids_draw_nothing() {
    let ch = chart(None, 0, Margins::all(0), None, true).unwrap();
    let vp = Rectangle::new(Point::zero(), Size::new(50, 50));
    let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
    ch.draw(&HeatmapData::<0, 4>::new(), vp, &mut t).unwrap();
    ch.draw(&HeatmapData::<4, 0>::new(), vp, &mut t).unwrap();
    t.assert_inside();
}

#[test]
fn regression_bordered_cell_wider_than_i32_max() {
    // The cell fits the i32 plane, but embedded-graphics casts its width to
    // i32 to place the right border.
    let vp = Rectangle::new(Point::new(-10, 0), Size::new((1 << 31) + 1, 3));
    let ch = chart(None, 0, Margins::all(0), Some(1), false).unwrap();
    ch.draw(&HeatmapData::<1, 1>::from_rows([[1.0]]), vp, &mut Sink)
        .unwrap();
}

#[test]
fn regression_cell_size_overflow_gap_and_margins() {
    // gap * (COLS - 1) and left + right overflowed u32.
    let vp = Rectangle::new(Point::zero(), Size::new(100, 100));
    let ch = chart(None, u32::MAX, Margins::all(u32::MAX), None, false).unwrap();
    assert_eq!(ch.cell_size::<7, 3>(vp), None);
    ch.draw(&HeatmapData::<7, 3>::new(), vp, &mut Sink).unwrap();
}

#[test]
fn regression_cell_position_overflow_at_i32_corner() {
    // origin + Point overflowed i32 for a viewport at i32::MAX.
    let vp = Rectangle::new(Point::new(i32::MAX, i32::MIN), Size::new(3, 1));
    let ch = chart(None, 0, Margins::all(0), None, true).unwrap();
    ch.draw(&HeatmapData::<1, 1>::from_rows([[f32::MAX]]), vp, &mut Sink)
        .unwrap();
}

#[test]
fn clipping_target_heatmap() {
    let data = grid::<2, 2>(&[1.0, 2.0, 3.0, 4.0]);
    for border in [None, Some(1)] {
        let chart = chart(None, 0, Margins::all(0), border, true).unwrap();
        // The errors below are ignored, so make sure that there is a drawing.
        let mut t = RecordingTarget::<Rgb565>::new();
        let ordinary = Rectangle::new(Point::zero(), Size::new(240, 240));
        chart.draw(&data, ordinary, &mut t).unwrap();
        assert!(t.pixels() > 0);
        assert_draws_clipped(CLIPPING_VIEWPORTS, |viewport, target| {
            let _ = chart.draw(&data, viewport, target);
        });
    }
}

/// Viewports of an ordinary size that reach past `i32::MAX`.
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

#[test]
fn past_limit_heatmap() {
    let full = grid::<7, 5>(&[1.0, 2.0, 3.0, 4.0]);
    // A missing cell takes the borders off the lines across the whole grid.
    let holed = grid::<7, 5>(&[1.0, f32::NAN, 3.0, 4.0]);
    for bg in [false, true] {
        for border in [None, Some(1), Some(u32::MAX)] {
            for (gap, margin) in [(0, 0), (2, 0), (0, 10), (2, 10)] {
                let chart = chart(None, gap, Margins::all(margin), border, bg).unwrap();
                // The errors below are ignored, so make sure that there is a drawing.
                let mut t = RecordingTarget::<Rgb565>::new();
                let ordinary = Rectangle::new(Point::zero(), Size::new(240, 240));
                chart.draw(&full, ordinary, &mut t).unwrap();
                assert!(t.pixels() > 0);
                for data in [&full, &holed] {
                    assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                        let _ = chart.draw(data, viewport, target);
                    });
                }
            }
        }
    }
}
