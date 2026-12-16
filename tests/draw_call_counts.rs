//! Draw-call counts of the line, bar and pie charts.
//!
//! On a panel without a frame buffer every draw call costs a window set-up,
//! so the number of calls matters as much as the number of pixels. This test
//! records the counts (printed with `--nocapture`) so renderer changes show
//! up as fewer and larger calls. The pie is filled as horizontal spans
//! (one `fill_solid` per run of one colour in a row), which is asserted.

#![cfg(all(feature = "line", feature = "bar", feature = "pie"))]

use embedded_charts::{
    chart::{
        bar::BarWidth,
        line::LineChart,
        pie::PieChart,
        traits::{Chart, ChartBuilder, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// Counts calls; draws nothing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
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
        self.counts.draw_iter_calls += 1;
        self.counts.draw_iter_pixels += pixels.into_iter().count();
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
        "{name}: total_calls={} draw_iter(calls={}, pixels={}) fill_contiguous(calls={}, pixels={}) fill_solid(calls={}, pixels={})",
        c.total_calls(),
        c.draw_iter_calls,
        c.draw_iter_pixels,
        c.fill_contiguous_calls,
        c.fill_contiguous_pixels,
        c.fill_solid_calls,
        c.fill_solid_pixels,
    );
}

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (i, v) in values.iter().enumerate() {
        s.push(Point2D::new(i as f32, *v)).unwrap();
    }
    s
}

fn pie_r28() -> Counts {
    let colors = [
        BinaryColor::On,
        BinaryColor::Off,
        BinaryColor::On,
        BinaryColor::Off,
        BinaryColor::On,
    ];
    let chart = PieChart::builder()
        .radius(28)
        .colors(&colors)
        .build()
        .unwrap();
    let data = series(&[30.0, 25.0, 20.0, 15.0, 10.0]);
    let mut t = CountingTarget::<BinaryColor>::new(128, 64);
    chart
        .draw(
            &data,
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(128, 64)),
            &mut t,
        )
        .unwrap();
    t.counts
}

fn pie_r50() -> Counts {
    let colors = [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::CYAN,
    ];
    let chart = PieChart::builder()
        .radius(50)
        .colors(&colors)
        .build()
        .unwrap();
    let data = series(&[30.0, 25.0, 20.0, 15.0, 10.0]);
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart
        .draw(
            &data,
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(320, 240)),
            &mut t,
        )
        .unwrap();
    t.counts
}

fn line_32() -> Counts {
    let values: Vec<f32> = (0..32)
        .map(|i| 20.0 + (i as f32 * 0.4).sin() * 15.0)
        .collect();
    let chart = LineChart::builder()
        .line_color(BinaryColor::On)
        .build()
        .unwrap();
    let mut t = CountingTarget::<BinaryColor>::new(128, 64);
    chart
        .draw(
            &series(&values),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(128, 64)),
            &mut t,
        )
        .unwrap();
    t.counts
}

fn bar_6() -> Counts {
    use embedded_charts::chart::bar::BarChart;
    let chart = BarChart::builder()
        .bar_width(BarWidth::Fixed(12))
        .colors(&[BinaryColor::On])
        .build()
        .unwrap();
    let mut t = CountingTarget::<BinaryColor>::new(128, 64);
    chart
        .draw(
            &series(&[10.0, 25.0, 15.0, 30.0, 20.0, 5.0]),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(128, 64)),
            &mut t,
        )
        .unwrap();
    t.counts
}

#[test]
fn draw_call_counts_are_reported() {
    let pie28 = pie_r28();
    let pie50 = pie_r50();
    let line = line_32();
    let bar = bar_6();
    report("pie r28 128x64 BinaryColor", &pie28);
    report("pie r50 320x240 Rgb565", &pie50);
    report("line 32 points 128x64 BinaryColor", &line);
    report("bar 6 bars Fixed(12) 128x64 BinaryColor", &bar);

    // Only what is true today: every scenario draws something.
    for c in [&pie28, &pie50, &line, &bar] {
        assert!(c.total_calls() > 0);
        assert!(c.draw_iter_pixels + c.fill_contiguous_pixels + c.fill_solid_pixels > 0);
    }
}

/// Pixels with `1 <= dx² + dy² <= r² + r` (within `r + 0.5` of the centre,
/// the centre itself left out): the pixels of a plain pie of radius `r`.
fn disc_pixels(r: i64) -> usize {
    let mut n = 0;
    for dy in -r..=r {
        for dx in -r..=r {
            let d2 = dx * dx + dy * dy;
            if d2 >= 1 && d2 <= r * r + r {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn pie_is_filled_with_few_spans() {
    // Board scenario: 5 slices, radius 28, 128x64 BinaryColor. With one
    // draw call per pixel this used to take 2548 calls.
    let pie28 = pie_r28();
    report("pie r28 128x64 BinaryColor", &pie28);
    assert_eq!(pie28.draw_iter_calls, 0, "no per-pixel draw_iter");
    // At most a few spans per row: 57 rows, 5 slices.
    assert!(pie28.total_calls() <= 200, "{pie28:?}");
    // Every pixel of the disc exactly once (no overdraw between slices).
    assert_eq!(pie28.fill_solid_pixels, disc_pixels(28));

    // ESP32 scenario: radius 50 on 320x240 Rgb565 (used to be 7480 calls).
    let pie50 = pie_r50();
    report("pie r50 320x240 Rgb565", &pie50);
    assert_eq!(pie50.draw_iter_calls, 0, "no per-pixel draw_iter");
    assert!(pie50.total_calls() <= 350, "{pie50:?}");
    assert_eq!(pie50.fill_solid_pixels, disc_pixels(50));
}

/// Anti-aliased pie: 5 slices, radius 50, 320x240 Rgb565, blended over black.
#[cfg(feature = "anti-aliasing")]
fn pie_r50_aa(donut: bool) -> Counts {
    let colors = [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::CYAN,
    ];
    let mut builder = PieChart::builder()
        .radius(50)
        .colors(&colors)
        .anti_alias(Rgb565::BLACK);
    if donut {
        builder = builder.donut(20);
    }
    let chart = builder.build().unwrap();
    let data = series(&[30.0, 25.0, 20.0, 15.0, 10.0]);
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart
        .draw(
            &data,
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(320, 240)),
            &mut t,
        )
        .unwrap();
    t.counts
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_pie_fills_interior_spans() {
    // Radius 50 on 320x240 Rgb565, plain and as a donut. Drawn as rings
    // and seam sectors through a per-pixel atan2 filter this took 2211
    // draw_iter calls (8432 pixels, with overdraw) for the pie and 4587
    // calls (8260 pixels) for the donut; then 573 and 615 calls as solid
    // runs and blended stretches; now one fill_contiguous per row (101).
    let disc = disc_pixels(50) + 1; // the centre pixel is drawn too
    for (name, donut) in [("pie r50 aa", false), ("donut r50/20 aa", true)] {
        let c = pie_r50_aa(donut);
        report(name, &c);
        // Each row's drawn pixels (slice, hole and blended edges) are one
        // span; no pixel goes through draw_iter.
        assert!(
            c.fill_solid_pixels + c.fill_contiguous_pixels > 7000,
            "{name}: {c:?}"
        );
        assert!(c.draw_iter_pixels < 800, "{name}: {c:?}");
        assert!(c.total_calls() <= 101, "{name}: {c:?}");
        // Each pixel is written at most once (no overdraw between passes);
        // a few pixels right at r + 0.5 get no coverage.
        let drawn = c.fill_solid_pixels + c.fill_contiguous_pixels + c.draw_iter_pixels;
        assert!(
            drawn <= disc && drawn + 32 >= disc,
            "{name}: {drawn} of {disc}"
        );
    }
}
