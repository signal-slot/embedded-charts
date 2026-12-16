//! Pixel baseline for one 2x2 dashboard (line and gauge panels) under every
//! math backend.
//!
//! `tests/dashboard_render_baseline.rs` needs the `bar` feature; this file
//! needs only `line` and `gauge`, so it builds with
//!
//! ```text
//! cargo test --no-default-features --features "<backend>,line,gauge" \
//!     --test dashboard_backends_render_baseline
//! ```
//!
//! for each of floating-point, libm-math, fixed-point, cordic-math and
//! integer-math. The dashboard API only computes panel viewports, so every
//! panel draws into its viewport through a clipped target. The frame is
//! 128x96 `Rgb565`, pinned as (FNV-1a over x, y and raw colour, lit pixels).
//! The backend is picked by the precedence of `embedded_charts::math`
//! (floating-point > libm-math > fixed-point > cordic-math > integer-math).
//! To regenerate, run with `PRINT_PINS=1 ... -- --nocapture` and paste the
//! printed value into the matching `mod pins`.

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
        gauge::{GaugeChart, GaugeType, NeedleShape},
        traits::{Chart, ChartBuilder, ChartConfig},
        LineChart,
    },
    dashboard::{DashboardLayout, SimpleDashboard},
    data::{Point2D, StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

const W: usize = 128;
const H: usize = 96;

/// Colour no chart draws; marks pixels left untouched.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);

struct Fb {
    px: [Rgb565; W * H],
}

impl Fb {
    /// (FNV-1a over x, y and raw colour of every pixel, lit pixel count).
    fn digest(&self) -> (u64, u32) {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut lit = 0;
        let mut eat = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for y in 0..H {
            for x in 0..W {
                let c = self.px[y * W + x];
                let raw = RawU16::from(c).into_inner();
                eat(x as u8);
                eat(y as u8);
                eat(raw as u8);
                eat((raw >> 8) as u8);
                if c != UNTOUCHED {
                    lit += 1;
                }
            }
        }
        (h, lit)
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.px[p.y as usize * W + p.x as usize] = c;
            }
        }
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

fn draw_line(n: u32, fill: bool, viewport: Rectangle, fb: &mut Fb) {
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

fn draw_gauge(gauge_type: GaugeType, value: f32, viewport: Rectangle, fb: &mut Fb) {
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

fn render() -> (u64, u32) {
    let total = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));
    let panels: heapless::Vec<Rectangle, 16> = SimpleDashboard::new(2, 2, 2)
        .get_all_viewports(total, 4)
        .unwrap();
    assert_eq!(panels.len(), 4);
    let mut fb = Fb {
        px: [UNTOUCHED; W * H],
    };
    draw_line(0, true, panels[0], &mut fb);
    draw_gauge(GaugeType::Semicircle, 35.0, panels[1], &mut fb);
    draw_gauge(GaugeType::ThreeQuarter, 80.0, panels[2], &mut fb);
    draw_line(3, false, panels[3], &mut fb);
    fb.digest()
}

#[test]
fn dashboard_2x2_line_gauge_is_pinned() {
    let got = render();
    if std::env::var_os("PRINT_PINS").is_some() {
        println!(
            "pub const FRAME: (u64, u32) = ({:#018x}, {});",
            got.0, got.1
        );
        return;
    }
    assert_eq!(got, pins::FRAME);
}

// Keep `DashboardLayout` in use so a rename of the layout API is noticed here.
#[test]
fn dashboard_layout_has_four_panels() {
    let total = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));
    let v = DashboardLayout::Grid(embedded_charts::dashboard::GridLayout::new(2, 2))
        .calculate_viewports(total, 4, 2)
        .unwrap();
    assert_eq!(v.len(), 4);
}

// ---- Pinned values, one per math backend ----

#[cfg(feature = "floating-point")]
mod pins {
    pub const FRAME: (u64, u32) = (0x1a713c2c4f23780c, 11844);
}

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
mod pins {
    pub const FRAME: (u64, u32) = (0x1a713c2c4f23780c, 11844);
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
mod pins {
    pub const FRAME: (u64, u32) = (0x3fe13acb7f022800, 11844);
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
mod pins {
    pub const FRAME: (u64, u32) = (0x058755ac6e8954a0, 11844);
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
mod pins {
    pub const FRAME: (u64, u32) = (0x1a713c2c4f23780c, 11844);
}
