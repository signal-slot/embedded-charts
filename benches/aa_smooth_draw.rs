//! Draw-time benchmark for the anti-aliased and smoothed draw paths.
//!
//! Times one full `draw` into an in-memory frame buffer (no window) for:
//!
//! - `aa_line`: 32-point line chart with `.anti_alias(background)`;
//! - `aa_pie`: 5-slice anti-aliased pie;
//! - `aa_donut`: the same pie with a donut hole;
//! - `aa_scatter`: 32 anti-aliased circle markers;
//! - `smooth_line`: 32-point line chart with `smooth(true)`.
//!
//! Each runs at 128x64 `BinaryColor` (suffix `_bw`) and 320x240 `Rgb565`
//! (suffix `_565`). Host times are only indicative: compare a scenario with
//! itself before and after a change, not across machines.
//!
//! ```bash
//! cargo bench --bench aa_smooth_draw --all-features
//! ```

use criterion::{criterion_group, criterion_main, Criterion};
use embedded_charts::{
    chart::{
        line::LineChart,
        pie::PieChart,
        scatter::{PointShape, ScatterChart},
        traits::{Chart, ChartBuilder, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};
use std::{convert::Infallible, hint::black_box};

type Series = StaticDataSeries<Point2D, 256>;

/// In-memory frame buffer with `draw_iter` and native `fill_solid`.
struct FrameBuffer<C: PixelColor> {
    w: u32,
    h: u32,
    px: Vec<C>,
}

impl<C: PixelColor + Default> FrameBuffer<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            px: vec![C::default(); (w * h) as usize],
        }
    }
}

impl<C: PixelColor> OriginDimensions for FrameBuffer<C> {
    fn size(&self) -> Size {
        Size::new(self.w, self.h)
    }
}

impl<C: PixelColor> DrawTarget for FrameBuffer<C> {
    type Color = C;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < self.w && (p.y as u32) < self.h {
                self.px[(p.y as u32 * self.w + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: C) -> Result<(), Infallible> {
        let area = area.intersection(&Rectangle::new(Point::zero(), self.size()));
        if area.is_zero_sized() {
            return Ok(());
        }
        let x0 = area.top_left.x as usize;
        let x1 = x0 + area.size.width as usize;
        for y in area.rows() {
            let row = y as usize * self.w as usize;
            self.px[row + x0..row + x1].fill(color);
        }
        Ok(())
    }
}

fn series(values: &[f32]) -> Series {
    let mut s = Series::new();
    for (i, v) in values.iter().enumerate() {
        let _ = s.push(Point2D::new(i as f32, *v));
    }
    s
}

fn line_values() -> Vec<f32> {
    (0..32)
        .map(|i| 20.0 + (i as f32 * 0.4).sin() * 15.0)
        .collect()
}

fn scatter_series() -> Series {
    let mut s = Series::new();
    for i in 0..32 {
        let x = i as f32;
        let _ = s.push(Point2D::new(x, (x * 7.0) % 23.0 + x * 0.5));
    }
    s
}

/// Registers the five scenarios for one color type and target size.
macro_rules! scenarios {
    ($fn_name:ident, $c:ty, $w:expr, $h:expr, $sfx:expr,
     $bg:expr, $fg:expr, $colors:expr) => {
        fn $fn_name(c: &mut Criterion) {
            let bg: $c = $bg;
            let fg: $c = $fg;
            let colors: [$c; 5] = $colors;
            let viewport = Rectangle::new(Point::zero(), Size::new($w, $h));
            let config = ChartConfig::<$c>::default();
            let radius: u32 = $h / 2 - 4;
            let mut fb = FrameBuffer::<$c>::new($w, $h);
            let mut group = c.benchmark_group("aa_smooth_draw");

            let chart = LineChart::builder()
                .line_color(fg)
                .anti_alias(bg)
                .build()
                .unwrap();
            let data = series(&line_values());
            group.bench_function(concat!("aa_line", $sfx), |b| {
                b.iter(|| {
                    chart
                        .draw(black_box(&data), &config, viewport, &mut fb)
                        .unwrap()
                })
            });

            let data = series(&[30.0, 25.0, 20.0, 15.0, 10.0]);
            let chart = PieChart::builder()
                .radius(radius)
                .colors(&colors)
                .anti_alias(bg)
                .build()
                .unwrap();
            group.bench_function(concat!("aa_pie", $sfx), |b| {
                b.iter(|| {
                    chart
                        .draw(black_box(&data), &config, viewport, &mut fb)
                        .unwrap()
                })
            });

            let chart = PieChart::builder()
                .radius(radius)
                .donut(radius / 2)
                .colors(&colors)
                .anti_alias(bg)
                .build()
                .unwrap();
            group.bench_function(concat!("aa_donut", $sfx), |b| {
                b.iter(|| {
                    chart
                        .draw(black_box(&data), &config, viewport, &mut fb)
                        .unwrap()
                })
            });

            let chart = ScatterChart::builder()
                .point_shape(PointShape::Circle)
                .point_size(6)
                .point_color(fg)
                .anti_alias(bg)
                .build()
                .unwrap();
            let data = scatter_series();
            group.bench_function(concat!("aa_scatter", $sfx), |b| {
                b.iter(|| {
                    chart
                        .draw(black_box(&data), &config, viewport, &mut fb)
                        .unwrap()
                })
            });

            let chart = LineChart::builder()
                .line_color(fg)
                .smooth(true)
                .build()
                .unwrap();
            let data = series(&line_values());
            group.bench_function(concat!("smooth_line", $sfx), |b| {
                b.iter(|| {
                    chart
                        .draw(black_box(&data), &config, viewport, &mut fb)
                        .unwrap()
                })
            });
            group.finish();
        }
    };
}

scenarios!(
    bw,
    BinaryColor,
    128,
    64,
    "_bw",
    BinaryColor::Off,
    BinaryColor::On,
    [
        BinaryColor::On,
        BinaryColor::Off,
        BinaryColor::On,
        BinaryColor::Off,
        BinaryColor::On
    ]
);

scenarios!(
    rgb565,
    Rgb565,
    320,
    240,
    "_565",
    Rgb565::BLACK,
    Rgb565::GREEN,
    [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::CYAN
    ]
);

criterion_group!(benches, bw, rgb565);
criterion_main!(benches);
