//! Robustness property tests for `BarChart` (see docs/ROBUSTNESS.md, bar table).
#![cfg(feature = "bar")]

mod robustness_support;

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
#[allow(unused_imports)]
use proptest::prelude::*;
use robustness_support::*;

fn series(pts: &[Point2D]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for p in pts {
        let _ = data.push(*p);
    }
    data
}

fn orientation() -> impl Strategy<Value = BarOrientation> {
    prop_oneof![
        Just(BarOrientation::Vertical),
        Just(BarOrientation::Horizontal)
    ]
}

fn bar_width() -> impl Strategy<Value = BarWidth> {
    prop_oneof![
        Just(BarWidth::Auto),
        Just(BarWidth::Fixed(0)),
        Just(BarWidth::Fixed(1)),
        Just(BarWidth::Fixed(u32::MAX)),
        (0u32..500).prop_map(BarWidth::Fixed),
        adversarial_f32().prop_map(BarWidth::Percentage),
    ]
}

fn spacing() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(u32::MAX),
        Just(u32::MAX / 2),
        0u32..100,
        any::<u32>()
    ]
}

fn margins() -> impl Strategy<Value = Margins> {
    prop_oneof![
        Just(Margins::all(10)),
        Just(Margins::all(0)),
        Just(Margins::all(u32::MAX)),
        (any::<u32>(), any::<u32>(), any::<u32>(), any::<u32>()).prop_map(|(t, r, b, l)| {
            Margins {
                top: t,
                right: r,
                bottom: b,
                left: l,
            }
        }),
    ]
}

fn build(
    o: BarOrientation,
    w: BarWidth,
    sp: u32,
    colors: &[Rgb565],
    stacked: bool,
) -> BarChart<Rgb565> {
    BarChart::builder()
        .orientation(o)
        .bar_width(w)
        .spacing(sp)
        .colors(colors)
        .stacked(stacked)
        .build()
        .unwrap()
}

fn draw_it(
    chart: &BarChart<Rgb565>,
    data: &StaticDataSeries<Point2D, 256>,
    margins: Margins,
    viewport: Rectangle,
) {
    let mut config = chart.config().clone();
    config.margins = margins;
    config.background_color = Some(Rgb565::BLACK);
    // Clip to a small window so that huge viewports do not make the test
    // iterate over billions of pixels; the chart still computes everything.
    let mut rec = RecordingTarget::<Rgb565>::new();
    let mut t = rec.clipped(&Rectangle::new(Point::zero(), Size::new(64, 64)));
    let _ = chart.draw(data, &config, viewport, &mut t);
}

/// Regression: `Margins::apply_to` (shared, src/chart/traits.rs) added the margin
/// to an `i32` top-left without saturating, so a viewport at `i32::MAX`
/// overflowed.
#[test]
fn regression_margins_apply_to_extreme_top_left() {
    // Zero-width bars isolate the margin arithmetic from bar placement.
    let chart = build(
        BarOrientation::Vertical,
        BarWidth::Fixed(0),
        0,
        &[Rgb565::RED],
        false,
    );
    let data = series(&[Point2D::new(0.0, 1.0)]);
    for (x, y) in [(i32::MAX, i32::MAX), (i32::MIN, i32::MAX), (i32::MAX, 0)] {
        let vp = Rectangle::new(Point::new(x, y), Size::new(0, 0));
        draw_it(&chart, &data, Margins::all(10), vp);
        draw_it(&chart, &data, Margins::all(u32::MAX), vp);
    }
}
