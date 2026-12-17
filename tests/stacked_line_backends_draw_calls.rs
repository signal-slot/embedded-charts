//! Draw-call counts of the stacked **line** chart, pinned per math backend.
//!
//! Same scenario as `stacked_lines_draw_calls` in
//! `tests/chart_draw_call_counts.rs` (three layers of six points,
//! `AnimatedStackedLineChart`, 320x240, `Rgb565`), but instead of the upper
//! bound that file takes, this one pins the exact `Counts` — calls and pixels
//! of `draw_iter`, `fill_contiguous` and `fill_solid` — under each backend,
//! because the line interpolation and coordinate rounding differ between
//! them. The expected tables are chosen by cfg with the backend precedence
//! `floating-point > libm-math > fixed-point > cordic-math > integer-math`,
//! so `--all-features` checks the floating-point table.
//!
//! Stacked bars are covered by `tests/stacked_bar_backends_draw_calls.rs`;
//! this file does not touch them. Measurement only: `src/chart/stacked.rs`
//! is owned by another plan.
//!
//! Run one backend at a time, e.g.
//! `cargo test --no-default-features --features "fixed-point,stacked-charts,line" --test stacked_line_backends_draw_calls -- --nocapture`.
//! To regenerate a backend's table, run it the same way; the failure message
//! prints the observed counts.

#![cfg(all(feature = "stacked-charts", feature = "line"))]
// With no math backend the test is compiled out, leaving helpers unused.
#![cfg_attr(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )),
    allow(dead_code)
)]

use embedded_charts::{
    chart::traits::{Chart, ChartConfig},
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Counts calls; draws nothing. Same shape as the counters in
/// `tests/chart_draw_call_counts.rs`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    /// `draw_iter` calls that carried exactly one pixel.
    draw_iter_single_calls: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

impl Counts {
    fn total_calls(&self) -> usize {
        self.draw_iter_calls + self.fill_contiguous_calls + self.fill_solid_calls
    }
}

impl core::fmt::Display for Counts {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "Counts {{ draw_iter_calls: {}, draw_iter_pixels: {}, draw_iter_single_calls: {}, fill_contiguous_calls: {}, fill_contiguous_pixels: {}, fill_solid_calls: {}, fill_solid_pixels: {} }}",
            self.draw_iter_calls,
            self.draw_iter_pixels,
            self.draw_iter_single_calls,
            self.fill_contiguous_calls,
            self.fill_contiguous_pixels,
            self.fill_solid_calls,
            self.fill_solid_pixels,
        )
    }
}

struct CountingTarget<C> {
    size: Size,
    counts: Counts,
    _c: core::marker::PhantomData<C>,
}

impl<C> CountingTarget<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            size: Size::new(w, h),
            counts: Counts::default(),
            _c: core::marker::PhantomData,
        }
    }
}

impl<C> OriginDimensions for CountingTarget<C> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<C: PixelColor> DrawTarget for CountingTarget<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        let n = pixels.into_iter().count();
        self.counts.draw_iter_calls += 1;
        self.counts.draw_iter_pixels += n;
        if n == 1 {
            self.counts.draw_iter_single_calls += 1;
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_contiguous_calls += 1;
        self.counts.fill_contiguous_pixels += colors
            .into_iter()
            .count()
            .min((area.size.width * area.size.height) as usize);
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

fn full(w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(w, h))
}

/// Three layers of six points — the data of `stacked_lines_draw_calls` in
/// `tests/chart_draw_call_counts.rs`, built identically (the `sin` here is
/// the host `f32::sin`, the same in every backend run; only the chart's own
/// math changes with the backend).
fn stacked_data() -> embedded_charts::chart::stacked::StackedData<Point2D, 256> {
    use embedded_charts::chart::stacked::StackedData;
    let mut data = StackedData::<Point2D, 256>::new();
    let mk = |f: &dyn Fn(f32) -> f32| {
        let mut s = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..6 {
            s.push(Point2D::new(i as f32, f(i as f32))).unwrap();
        }
        s
    };
    data.add_layer(mk(&|x| 10.0 + x * 2.0), "A", Rgb565::BLUE)
        .unwrap();
    data.add_layer(mk(&|x| 6.0 + (x * 0.9).sin() * 3.0), "B", Rgb565::RED)
        .unwrap();
    data.add_layer(mk(&|x| 4.0 + x), "C", Rgb565::GREEN)
        .unwrap();
    data
}

const NAME: &str = "stacked lines 3 layers x 6 320x240 Rgb565";

fn scenario_counts() -> Counts {
    use embedded_charts::chart::stacked::AnimatedStackedLineChart;
    let chart = AnimatedStackedLineChart::<Rgb565>::new();
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart
        .draw(
            &stacked_data(),
            &ChartConfig::default(),
            full(320, 240),
            &mut t,
        )
        .unwrap();
    t.counts
}

// ---- Pinned values, one table per active math backend ----
//
// All five backends were measured to draw this scenario with the same
// counts: the stacked line path rounds to integer pixel coordinates and
// rasterizes with line/fill_solid spans, so it does not go through the
// backend trig paths (unlike the gauge). The tables are kept per backend so
// that a backend whose cost ever diverges fails its own assertion.

#[cfg(feature = "floating-point")]
const EXPECTED: Counts = Counts {
    draw_iter_calls: 15,
    draw_iter_pixels: 1823,
    draw_iter_single_calls: 0,
    fill_contiguous_calls: 0,
    fill_contiguous_pixels: 0,
    fill_solid_calls: 1922,
    fill_solid_pixels: 58038,
};

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const EXPECTED: Counts = Counts {
    draw_iter_calls: 15,
    draw_iter_pixels: 1823,
    draw_iter_single_calls: 0,
    fill_contiguous_calls: 0,
    fill_contiguous_pixels: 0,
    fill_solid_calls: 1922,
    fill_solid_pixels: 58038,
};

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
const EXPECTED: Counts = Counts {
    draw_iter_calls: 15,
    draw_iter_pixels: 1823,
    draw_iter_single_calls: 0,
    fill_contiguous_calls: 0,
    fill_contiguous_pixels: 0,
    fill_solid_calls: 1922,
    fill_solid_pixels: 58038,
};

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
const EXPECTED: Counts = Counts {
    draw_iter_calls: 15,
    draw_iter_pixels: 1823,
    draw_iter_single_calls: 0,
    fill_contiguous_calls: 0,
    fill_contiguous_pixels: 0,
    fill_solid_calls: 1922,
    fill_solid_pixels: 58038,
};

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
const EXPECTED: Counts = Counts {
    draw_iter_calls: 15,
    draw_iter_pixels: 1823,
    draw_iter_single_calls: 0,
    fill_contiguous_calls: 0,
    fill_contiguous_pixels: 0,
    fill_solid_calls: 1922,
    fill_solid_pixels: 58038,
};

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[test]
fn stacked_line_draw_calls_are_pinned() {
    let got = scenario_counts();
    eprintln!("{}: total_calls={} {}", NAME, got.total_calls(), got);
    assert!(got.total_calls() > 0, "{NAME}: nothing drawn");
    assert_eq!(got, EXPECTED, "observed for this backend:\n    {got}");
}
