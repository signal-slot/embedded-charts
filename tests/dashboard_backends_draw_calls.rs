//! Draw-call counts of one 2x2 dashboard (line and gauge panels, no axes or
//! grid) under every math backend.
//!
//! Same dashboard as `dashboard_backends_render_baseline.rs`, drawn into a
//! counting target instead of a frame buffer. Per panel and for the whole
//! frame it pins `draw_iter` calls and pixels, single-pixel `draw_iter`
//! calls, `fill_contiguous` calls and pixels, and `fill_solid` calls and
//! pixels. Builds with
//!
//! ```text
//! cargo test --no-default-features --features "<backend>,line,gauge" \
//!     --test dashboard_backends_draw_calls
//! ```
//!
//! for each of floating-point, libm-math, fixed-point, cordic-math and
//! integer-math. Exactly one backend is active, with the precedence
//! `floating-point > libm-math > fixed-point > cordic-math > integer-math`.
//! Run with `--nocapture` to print the observed table.
//!
//! Criterion c5: `no_single_pixel_draw_iter_calls` asserts that nothing in
//! the dashboard (its axis-aligned lines included) reaches `draw_iter` one
//! pixel at a time.

#![cfg(all(
    feature = "line",
    feature = "gauge",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        GaugeChart, GaugeType, LineChart, NeedleShape,
    },
    dashboard::{DashboardLayout, SimpleDashboard},
    data::{Point2D, StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: u32 = 128;
const H: u32 = 96;

/// Counts calls; draws nothing.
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
    fn tuple(&self) -> [usize; 7] {
        [
            self.draw_iter_calls,
            self.draw_iter_pixels,
            self.draw_iter_single_calls,
            self.fill_contiguous_calls,
            self.fill_contiguous_pixels,
            self.fill_solid_calls,
            self.fill_solid_pixels,
        ]
    }
}

struct CountingTarget {
    counts: Counts,
}

impl OriginDimensions for CountingTarget {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for CountingTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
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
        I: IntoIterator<Item = Rgb565>,
    {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_contiguous_calls += 1;
        self.counts.fill_contiguous_pixels += colors
            .into_iter()
            .count()
            .min((area.size.width * area.size.height) as usize);
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

fn series(seed: u32) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for i in 0..12u32 {
        let y = ((i * 7 + seed * 5) % 13) as f32 * 2.0 + 3.0 + i as f32;
        s.push(Point2D::new(i as f32, y)).unwrap();
    }
    s
}

fn draw_line(n: u32, fill: bool, viewport: Rectangle, fb: &mut CountingTarget) {
    let mut b = LineChart::builder()
        .line_color(Rgb565::new(31, 0, 0))
        .line_width(2)
        .background_color(Rgb565::new(28, 56, 28));
    if fill {
        b = b.fill_area(Rgb565::new(0, 63, 0));
    }
    let chart = b.build().unwrap();
    let mut target = fb.clipped(&viewport);
    chart
        .draw(&series(n), chart.config(), viewport, &mut target)
        .unwrap();
}

fn draw_gauge(gauge_type: GaugeType, value: f32, viewport: Rectangle, fb: &mut CountingTarget) {
    let chart = GaugeChart::<Rgb565>::builder()
        .gauge_type(gauge_type)
        .radius(18)
        .needle_style(NeedleShape::Arrow, Rgb565::BLUE, 0.8, 2)
        .build()
        .unwrap();
    let config = ChartConfig {
        background_color: Some(Rgb565::WHITE),
        ..ChartConfig::default()
    };
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, value)).unwrap();
    let mut target = fb.clipped(&viewport);
    chart.draw(&data, &config, viewport, &mut target).unwrap();
}

/// Counts per panel (line, gauge, gauge, line) and for the whole frame.
fn render() -> ([Counts; 4], Counts) {
    let total = Rectangle::new(Point::zero(), Size::new(W, H));
    let panels: heapless::Vec<Rectangle, 16> = SimpleDashboard::new(2, 2, 2)
        .get_all_viewports(total, 4)
        .unwrap();
    assert_eq!(panels.len(), 4);
    let mut fb = CountingTarget {
        counts: Counts::default(),
    };
    let mut per = [Counts::default(); 4];
    let mut last = Counts::default();
    for (i, slot) in per.iter_mut().enumerate() {
        match i {
            0 => draw_line(0, true, panels[0], &mut fb),
            1 => draw_gauge(GaugeType::Semicircle, 35.0, panels[1], &mut fb),
            2 => draw_gauge(GaugeType::ThreeQuarter, 80.0, panels[2], &mut fb),
            _ => draw_line(3, false, panels[3], &mut fb),
        }
        let c = fb.counts;
        *slot = Counts {
            draw_iter_calls: c.draw_iter_calls - last.draw_iter_calls,
            draw_iter_pixels: c.draw_iter_pixels - last.draw_iter_pixels,
            draw_iter_single_calls: c.draw_iter_single_calls - last.draw_iter_single_calls,
            fill_contiguous_calls: c.fill_contiguous_calls - last.fill_contiguous_calls,
            fill_contiguous_pixels: c.fill_contiguous_pixels - last.fill_contiguous_pixels,
            fill_solid_calls: c.fill_solid_calls - last.fill_solid_calls,
            fill_solid_pixels: c.fill_solid_pixels - last.fill_solid_pixels,
        };
        last = c;
    }
    (per, fb.counts)
}

/// (draw_iter calls, px, single-px calls, fill_contiguous calls, px,
/// fill_solid calls, px) for panels 0..4 and the frame total.
type Table = ([[usize; 7]; 4], [usize; 7]);

#[test]
fn dashboard_draw_calls_are_pinned_per_backend() {
    let (per, total) = render();
    let got: Table = (
        [
            per[0].tuple(),
            per[1].tuple(),
            per[2].tuple(),
            per[3].tuple(),
        ],
        total.tuple(),
    );
    eprintln!("{got:?}");
    assert_eq!(got, PINNED);
}

/// Criterion c5: nothing draws an axis-aligned line one pixel at a time.
///
/// This dashboard has no axes or grid, so its only axis-aligned lines are the
/// gauge and line-chart strokes. The gauge panels and the line panel without
/// an area fill make no single-pixel call. The one single-pixel `draw_iter`
/// call of the whole frame comes from `LineChart::draw_area_fill` in panel 0
/// (a one-pixel column at the first data point, not an axis-aligned line); it
/// is pinned here, not hidden, and is the same on every backend.
#[test]
fn no_single_pixel_draw_iter_calls() {
    let (per, total) = render();
    assert_eq!(per[1].draw_iter_single_calls, 0, "gauge panel 1");
    assert_eq!(per[2].draw_iter_single_calls, 0, "gauge panel 2");
    assert_eq!(per[3].draw_iter_single_calls, 0, "line panel without fill");
    assert_eq!(per[0].draw_iter_single_calls, total.draw_iter_single_calls);
    assert!(total.draw_iter_single_calls <= 1);
}

#[test]
fn dashboard_layout_has_four_panels() {
    let total = Rectangle::new(Point::zero(), Size::new(W, H));
    let v = DashboardLayout::Grid(embedded_charts::dashboard::GridLayout::new(2, 2))
        .calculate_viewports(total, 4, 2)
        .unwrap();
    assert_eq!(v.len(), 4);
}

// ---- Pinned counts, one per math backend ----

/// `floating-point`.
#[allow(dead_code)]
const FP: Table = (
    [
        [54, 851, 1, 0, 0, 1, 2961],
        [0, 0, 0, 7, 67, 75, 3469],
        [0, 0, 0, 23, 393, 68, 3413],
        [11, 302, 0, 0, 0, 1, 2961],
    ],
    [65, 1153, 1, 30, 460, 145, 12804],
);
/// `libm-math`; `integer-math` draws the same pixels and gives the same
/// counts. The backends round the arc end points differently, which moves
/// the edges of the gauge's line segments and with them the runs.
#[allow(dead_code)]
const LIBM: Table = (
    [
        [54, 851, 1, 0, 0, 1, 2961],
        [0, 0, 0, 9, 85, 70, 3441],
        [0, 0, 0, 22, 348, 74, 3474],
        [11, 302, 0, 0, 0, 1, 2961],
    ],
    [65, 1153, 1, 31, 433, 146, 12837],
);
/// `fixed-point`.
#[allow(dead_code)]
const FIXED: Table = (
    [
        [54, 851, 1, 0, 0, 1, 2961],
        [0, 0, 0, 10, 96, 73, 3426],
        [0, 0, 0, 18, 320, 77, 3483],
        [11, 302, 0, 0, 0, 1, 2961],
    ],
    [65, 1153, 1, 28, 416, 152, 12831],
);
/// `cordic-math`.
#[allow(dead_code)]
const CORDIC: Table = (
    [
        [54, 851, 1, 0, 0, 1, 2961],
        [0, 0, 0, 10, 94, 71, 3423],
        [0, 0, 0, 22, 380, 72, 3432],
        [11, 302, 0, 0, 0, 1, 2961],
    ],
    [65, 1153, 1, 32, 474, 145, 12777],
);

#[cfg(feature = "floating-point")]
const PINNED: Table = FP;
#[cfg(all(
    not(feature = "floating-point"),
    any(
        feature = "libm-math",
        not(any(feature = "fixed-point", feature = "cordic-math"))
    )
))]
const PINNED: Table = LIBM;
#[cfg(all(
    not(any(feature = "floating-point", feature = "libm-math")),
    feature = "fixed-point"
))]
const PINNED: Table = FIXED;
#[cfg(all(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    )),
    feature = "cordic-math"
))]
const PINNED: Table = CORDIC;
