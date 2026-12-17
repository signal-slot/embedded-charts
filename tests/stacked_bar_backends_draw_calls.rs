//! Pins the stacked bar chart's draw-call counts under every math backend.
//!
//! The scenario is the same stacked-bar chart `tests/chart_draw_call_counts.rs`
//! counts: `AnimatedStackedBarChart` with 3 layers of 6 points over a
//! 320x240 `Rgb565` target. The chart draws every segment with `fill_solid`
//! and no `draw_iter`, and that must hold on every math backend: fixed-point
//! and CORDIC rounding may move segment edges by a pixel or two, but they must
//! not push segments onto the per-pixel `draw_iter` path (the cost that made
//! the pie chart slow on the board).
//!
//! The expected counts are chosen by `cfg` with the backend precedence
//! `floating-point > libm-math > fixed-point > cordic-math > integer-math`,
//! so the file compiles and passes under every single backend and under
//! `--all-features` (where `floating-point` wins). Run one backend at a time:
//! `cargo test --no-default-features --features "integer-math,stacked-charts" \
//!    --test stacked_bar_backends_draw_calls -- --nocapture`

#![cfg(feature = "stacked-charts")]

use embedded_charts::{
    chart::{
        stacked::{AnimatedStackedBarChart, StackedData},
        traits::{Chart, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Counts draw calls and pixels; draws nothing.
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
    const fn total_calls(&self) -> usize {
        self.draw_iter_calls + self.fill_contiguous_calls + self.fill_solid_calls
    }

    const fn new(
        draw_iter_calls: usize,
        draw_iter_pixels: usize,
        draw_iter_single_calls: usize,
        fill_contiguous_calls: usize,
        fill_contiguous_pixels: usize,
        fill_solid_calls: usize,
        fill_solid_pixels: usize,
    ) -> Self {
        Self {
            draw_iter_calls,
            draw_iter_pixels,
            draw_iter_single_calls,
            fill_contiguous_calls,
            fill_contiguous_pixels,
            fill_solid_calls,
            fill_solid_pixels,
        }
    }
}

/// Counts calls; draws nothing.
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

fn report(name: &str, c: &Counts) {
    eprintln!(
        "{name}: total_calls={} draw_iter(calls={}, pixels={}, single_px_calls={}) fill_contiguous(calls={}, pixels={}) fill_solid(calls={}, pixels={})",
        c.total_calls(),
        c.draw_iter_calls,
        c.draw_iter_pixels,
        c.draw_iter_single_calls,
        c.fill_contiguous_calls,
        c.fill_contiguous_pixels,
        c.fill_solid_calls,
        c.fill_solid_pixels,
    );
}

/// The stacked-bar scenario from `tests/chart_draw_call_counts.rs`:
/// 3 layers of 6 points, values chosen the same way.
fn stacked_data() -> StackedData<Point2D, 256> {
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

fn stacked_bar_counts() -> Counts {
    let chart = AnimatedStackedBarChart::<Rgb565>::new();
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart
        .draw(
            &stacked_data(),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(320, 240)),
            &mut t,
        )
        .unwrap();
    report("stacked bars 3 layers x 6 320x240 Rgb565", &t.counts);
    t.counts
}

/// The exact counts expected for the backend that wins the precedence chain
/// for the enabled feature set.
const fn expected() -> Counts {
    #[cfg(feature = "floating-point")]
    return Counts::new(0, 0, 0, 0, 0, 18, 51525);
    #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
    return Counts::new(0, 0, 0, 0, 0, 18, 51525);
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    return Counts::new(0, 0, 0, 0, 0, 18, 51525);
    #[cfg(all(
        feature = "cordic-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point"
        ))
    ))]
    return Counts::new(0, 0, 0, 0, 0, 18, 51525);
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    return Counts::new(0, 0, 0, 0, 0, 18, 51525);
    #[cfg(not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )))]
    // No backend feature enabled: the crate falls back to its default
    // floating-point math; the floating-point expectations apply.
    return Counts::new(0, 0, 0, 0, 0, 18, 51525);
}

#[test]
fn stacked_bar_draw_calls_per_backend() {
    let c = stacked_bar_counts();
    let e = expected();
    assert!(c.total_calls() > 0, "nothing drawn");
    assert_eq!(
        c.draw_iter_calls, e.draw_iter_calls,
        "draw_iter calls (no pixel path on any backend)"
    );
    assert_eq!(
        c.draw_iter_pixels, e.draw_iter_pixels,
        "draw_iter pixels (no pixel path on any backend)"
    );
    assert_eq!(
        c.draw_iter_single_calls, e.draw_iter_single_calls,
        "single-pixel draw_iter calls"
    );
    assert_eq!(
        c.fill_contiguous_calls, e.fill_contiguous_calls,
        "fill_contiguous calls"
    );
    assert_eq!(
        c.fill_contiguous_pixels, e.fill_contiguous_pixels,
        "fill_contiguous pixels"
    );
    assert_eq!(
        c.fill_solid_calls, e.fill_solid_calls,
        "fill_solid calls (18 segments: 3 layers x 6 bars)"
    );
    assert_eq!(
        c.fill_solid_pixels, e.fill_solid_pixels,
        "fill_solid pixels"
    );
    // The whole chart is 18 fill_solid calls; nothing goes through the
    // per-pixel draw_iter path on this backend either.
    assert_eq!(c.total_calls(), c.fill_solid_calls, "all draws are fills");
    assert_eq!(c.draw_iter_pixels, 0, "no draw_iter pixels");
}
