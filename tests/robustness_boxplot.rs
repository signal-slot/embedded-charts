//! Robustness properties for the box plot chart: no panic for any stats,
//! samples, capacity or viewport, and no pixel outside the viewport.
#![cfg(feature = "box-plot")]

mod robustness_support;

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

/// Stats built directly from the public fields: any order, any value.
fn raw_stats() -> impl Strategy<Value = BoxPlotStats> {
    (
        adversarial_f32(),
        adversarial_f32(),
        adversarial_f32(),
        adversarial_f32(),
        adversarial_f32(),
    )
        .prop_map(|(min, q1, median, q3, max)| BoxPlotStats {
            min,
            q1,
            median,
            q3,
            max,
        })
}

fn margins() -> impl Strategy<Value = Margins> {
    prop_oneof![
        Just(Margins::all(0)),
        Just(Margins::all(10)),
        (0u32..100, 0u32..100, 0u32..100, 0u32..100)
            .prop_map(|(a, b, c, d)| Margins::new(a, b, c, d)),
    ]
}

/// Cap widths from none to far wider than any viewport.
fn wide_cap() -> impl Strategy<Value = u32> {
    prop_oneof![0u32..2000, any::<u32>(), Just(u32::MAX)]
}

fn chart_with(
    width: u8,
    cap: u32,
    spacing: u32,
    frac: f32,
    range: Option<(f32, f32)>,
    m: Margins,
) -> Option<BoxPlotChart<Rgb565>> {
    let mut b = BoxPlotChart::<Rgb565>::builder()
        .cap_width(cap)
        .spacing(spacing)
        .margins(m)
        .background_color(Rgb565::WHITE);
    b = if width & 1 == 0 {
        b.box_width_px(width as u32 * 1000)
    } else {
        b.box_width_fraction(frac)
    };
    if let Some((lo, hi)) = range {
        b = b.value_range(lo, hi);
    }
    b.build().ok()
}

fn draw_all<const N: usize>(
    chart: &BoxPlotChart<Rgb565>,
    stats: &[BoxPlotStats],
    viewport: Rectangle,
    check_inside: bool,
) {
    let mut data = BoxPlotData::<N>::new();
    for s in stats {
        if data.push(*s).is_err() {
            break;
        }
    }
    let mut t = RecordingTarget::<Rgb565>::with_allowed(viewport);
    let _ = chart.draw(&data, viewport, &mut t);
    if check_inside {
        t.assert_inside();
    }
}

proptest! {
    #[test]
    fn new_never_panics(a in adversarial_f32(), b in adversarial_f32(), c in adversarial_f32(),
                        d in adversarial_f32(), e in adversarial_f32()) {
        if let Ok(s) = BoxPlotStats::new(a, b, c, d, e) {
            prop_assert!(s.min <= s.q1 && s.q1 <= s.median && s.median <= s.q3 && s.q3 <= s.max);
        }
    }

    #[test]
    fn from_samples_any_len(mut v in proptest::collection::vec(adversarial_f32(), 0..40)) {
        let finite = v.iter().all(|x| x.is_finite());
        let r = BoxPlotStats::from_samples(&mut v);
        if !finite || v.is_empty() {
            prop_assert!(r.is_err());
        }
    }

    #[test]
    fn from_sorted_any_input(v in proptest::collection::vec(adversarial_f32(), 0..40)) {
        let _ = BoxPlotStats::from_sorted(&v);
    }

    #[test]
    fn from_samples_all_equal_and_tiny(x in finite_f32(), n in 0usize..4) {
        let mut v = vec![x; n];
        let r = BoxPlotStats::from_samples(&mut v);
        if n > 0 {
            let s = r.unwrap();
            prop_assert!(s.min == x && s.max == x);
        }
    }

    #[test]
    fn push_past_capacity_is_err(extra in 1usize..4, s in raw_stats()) {
        let mut d = BoxPlotData::<4>::new();
        for _ in 0..4 { d.push(s).unwrap(); }
        for _ in 0..extra { prop_assert!(d.push(s).is_err()); }
        prop_assert_eq!(d.len(), 4);
    }

    #[test]
    fn builder_any_params(lo in adversarial_f32(), hi in adversarial_f32(), f in adversarial_f32(),
                          px in any::<u32>(), cap in any::<u32>(), sp in any::<u32>()) {
        let _ = BoxPlotChart::<Rgb565>::builder()
            .value_range(lo, hi).box_width_fraction(f).box_width_px(px)
            .cap_width(cap).spacing(sp).build();
        let _ = BoxPlotChart::<Rgb565>::builder().box_width_fraction(f).build();
    }

    // Normal viewport: everything must stay inside it (raw, unordered and
    // non-finite stats included). `cap_width` is not limited to the slot, but
    // caps are cut at the plot edges, so any width is allowed here.
    #[test]
    fn draw_normal_viewport_stays_inside(
        stats in proptest::collection::vec(raw_stats(), 0..12),
        vp in normal_viewport(), m in margins(),
        width in any::<u8>(), cap in wide_cap(), spacing in 0u32..40, frac in 0.0f32..=1.0,
        range in proptest::option::of((adversarial_f32(), adversarial_f32())),
    ) {
        if let Some(c) = chart_with(width, cap, spacing, frac, range, m) {
            draw_all::<16>(&c, &stats, vp, true);
        }
    }

    // Wide caps and extreme spacing.
    #[test]
    fn draw_wide_caps(stats in proptest::collection::vec(raw_stats(), 0..12),
                      vp in normal_viewport(), cap in wide_cap(), spacing in any::<u32>()) {
        if let Some(c) = chart_with(1, cap, spacing, 1.0, None, Margins::all(0)) {
            draw_all::<16>(&c, &stats, vp, true);
        }
    }

    // Viewport anywhere in i32 space, any size. Margins are 0 here so that
    // `Margins::apply_to` (shared, not part of this module) is not involved.
    // The recording target visits every pixel, so the viewport sides are
    // limited to 600 px (position stays extreme); huge sides would only make
    // the test run for hours. Pixels outside are not checked: sizes beyond i32 are not representable.
    #[test]
    fn draw_adversarial_viewport(
        stats in proptest::collection::vec(raw_stats(), 0..8),
        vp in adversarial_viewport(),
        cap in 0u32..40, spacing in any::<u32>(), width in any::<u8>(), frac in 0.0f32..=1.0,
    ) {
        let vp = Rectangle::new(vp.top_left, Size::new(vp.size.width % 601, vp.size.height % 601));
        if let Some(c) = chart_with(width, cap, spacing, frac, None, Margins::all(0)) {
            draw_all::<8>(&c, &stats, vp, false);
        }
    }

    // More boxes than pixels, and full capacity.
    #[test]
    fn draw_more_boxes_than_pixels(w in 0u32..30, h in 0u32..30, s in raw_stats()) {
        let vp = Rectangle::new(Point::new(0, 0), Size::new(w, h));
        let c = BoxPlotChart::<Rgb565>::builder().margins(Margins::all(0)).build().unwrap();
        let stats = [s; 64];
        draw_all::<64>(&c, &stats, vp, true);
    }

    #[test]
    fn draw_all_equal(x in adversarial_f32(), n in 1usize..6, vp in normal_viewport()) {
        let s = BoxPlotStats { min: x, q1: x, median: x, q3: x, max: x };
        let c = BoxPlotChart::<Rgb565>::new();
        draw_all::<8>(&c, &vec![s; n], vp, true);
    }
}

// Regression cases ---------------------------------------------------------

fn plain_chart(margins: Margins) -> BoxPlotChart<Rgb565> {
    BoxPlotChart::<Rgb565>::builder()
        .margins(margins)
        .background_color(Rgb565::WHITE)
        .build()
        .unwrap()
}

#[test]
fn regression_unordered_quartiles_do_not_wrap_box_height() {
    // q1 above q3 (stats built from public fields) made the box height wrap to ~u32::MAX.
    let s = BoxPlotStats {
        min: 0.0,
        q1: 3.0,
        median: 2.0,
        q3: 1.0,
        max: 4.0,
    };
    let vp = Rectangle::new(Point::new(0, 0), Size::new(60, 60));
    draw_all::<4>(&plain_chart(Margins::all(0)), &[s], vp, true);
}

#[test]
fn regression_background_fill_reaching_i32_max() {
    // A viewport whose right edge passes i32::MAX overflowed inside embedded-graphics.
    let s = BoxPlotStats {
        min: 0.0,
        q1: 1.0,
        median: 2.0,
        q3: 3.0,
        max: 4.0,
    };
    let vp = Rectangle::new(Point::new(i32::MAX - 3, 0), Size::new(600, 600));
    draw_all::<4>(&plain_chart(Margins::all(0)), &[s], vp, false);
}

#[test]
fn regression_viewport_at_i32_min() {
    // `cx - cap/2`, `bottom - offset` and friends overflowed near i32::MIN.
    let s = BoxPlotStats {
        min: 0.0,
        q1: 1.0,
        median: 2.0,
        q3: 3.0,
        max: 4.0,
    };
    for (x, y) in [
        (i32::MIN, i32::MIN),
        (i32::MAX, i32::MAX),
        (i32::MIN, i32::MAX),
    ] {
        let vp = Rectangle::new(Point::new(x, y), Size::new(1, 1));
        let c = BoxPlotChart::<Rgb565>::builder()
            .margins(Margins::all(0))
            .cap_width(2)
            .build()
            .unwrap();
        draw_all::<4>(&c, &[s; 2], vp, false);
    }
}

#[test]
fn clipping_target_boxplot() {
    let chart = BoxPlotChart::<Rgb565>::builder()
        .background_color(Rgb565::BLACK)
        .build()
        .unwrap();
    let mut data = BoxPlotData::<1>::new();
    data.push(BoxPlotStats::new(0.0, 1.0, 2.0, 3.0, 4.0).unwrap())
        .unwrap();
    assert_draws_clipped(CLIPPING_VIEWPORTS, |viewport, target| {
        let _ = chart.draw(&data, viewport, target);
    });
}

/// Viewports of an ordinary size that reach past `i32::MAX`.
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

#[test]
fn past_limit_boxplot() {
    let mut data = BoxPlotData::<8>::new();
    for i in 0..8 {
        let i = i as f32;
        data.push(BoxPlotStats::new(i, i + 1.0, i + 2.0, i + 3.0, i + 4.0).unwrap())
            .unwrap();
    }
    for background in [None, Some(Rgb565::BLACK)] {
        for margins in [Margins::all(0), Margins::all(10)] {
            // Caps wider than a slot reach to the edges of the plot area.
            for cap in [5, u32::MAX] {
                let mut builder = BoxPlotChart::<Rgb565>::builder()
                    .margins(margins)
                    .cap_width(cap);
                if let Some(color) = background {
                    builder = builder.background_color(color);
                }
                let chart = builder.build().unwrap();
                // The errors below are ignored, so make sure that there is a drawing.
                let mut t = RecordingTarget::<Rgb565>::new();
                let ordinary = Rectangle::new(Point::zero(), Size::new(240, 240));
                chart.draw(&data, ordinary, &mut t).unwrap();
                assert!(t.pixels() > 0);
                assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                    let _ = chart.draw(&data, viewport, target);
                });
            }
        }
    }
}
