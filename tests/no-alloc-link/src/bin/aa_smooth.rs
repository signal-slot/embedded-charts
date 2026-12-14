//! Guard binary: anti-aliased line, pie and scatter charts plus smooth
//! curve charts (every interpolation type), drawn on an Rgb565 null target
//! with black_box inputs and no global allocator (issue #50).
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{NullTarget, H, W};
use core::hint::black_box;
use embedded_charts::chart::traits::{Chart, ChartBuilder};
use embedded_charts::chart::{CurveChart, LineChart, PieChart, ScatterChart};
use embedded_charts::data::point::Point2D;
use embedded_charts::data::series::StaticDataSeries;
use embedded_charts::math::interpolation::{
    CurveInterpolator, InterpolationConfig, InterpolationType,
};
use embedded_charts::render::aa::{
    draw_aa_polyline, draw_aa_ring, fill_aa_circle, fill_aa_sector, AntiAlias,
};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut target = NullTarget::new();
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));
    let bg = black_box(Rgb565::BLACK);

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..8u8 {
        let i = black_box(i);
        let _ = data.push(Point2D::new(f32::from(i), f32::from(i * i % 11)));
    }

    // Anti-aliased line chart.
    if let Ok(chart) = LineChart::builder()
        .line_color(black_box(Rgb565::GREEN))
        .anti_alias(bg)
        .build()
    {
        let _ = chart.draw(
            black_box(&data),
            chart.config(),
            viewport,
            black_box(&mut target),
        );
    }

    // Anti-aliased scatter chart.
    if let Ok(chart) = ScatterChart::builder().anti_alias(bg).build() {
        let _ = chart.draw(
            black_box(&data),
            chart.config(),
            viewport,
            black_box(&mut target),
        );
    }

    // Anti-aliased pie chart.
    if let Ok(chart) = PieChart::builder()
        .center(Point::new(32, 24))
        .radius(black_box(20))
        .anti_alias(bg)
        .build()
    {
        let _ = chart.draw(
            black_box(&data),
            chart.config(),
            viewport,
            black_box(&mut target),
        );
    }

    // Smooth curve charts, every interpolation type.
    for kind in [
        InterpolationType::Linear,
        InterpolationType::CubicSpline,
        InterpolationType::CatmullRom,
        InterpolationType::Bezier,
    ] {
        if let Ok(chart) = CurveChart::builder()
            .interpolation_type(black_box(kind))
            .subdivisions(black_box(6))
            .tension(black_box(0.5))
            .closed(black_box(false))
            .line_color(Rgb565::YELLOW)
            .build()
        {
            let _ = chart.draw(
                black_box(&data),
                chart.config(),
                viewport,
                black_box(&mut target),
            );
        }
        let cfg = InterpolationConfig {
            interpolation_type: black_box(kind),
            subdivisions: black_box(4),
            tension: black_box(0.5),
            closed: black_box(true),
        };
        let pts = [
            Point2D::new(black_box(0.0), 0.0),
            Point2D::new(1.0, black_box(2.0)),
            Point2D::new(2.0, 1.0),
            Point2D::new(3.0, black_box(3.0)),
        ];
        if let Ok(out) = CurveInterpolator::interpolate(black_box(&pts), &cfg) {
            black_box(out.len());
        }
        if let Ok(out) =
            CurveInterpolator::smooth_series(black_box(&pts), black_box(0.5), black_box(2))
        {
            black_box(out.len());
        }
        black_box(CurveInterpolator::smooth_point(black_box(&pts), black_box(1), 0.5).ok());
    }

    // Low-level anti-aliasing primitives.
    let aa = AntiAlias::over(bg);
    let pts = [
        (1.0, 2.0),
        (black_box(20.5), 30.0),
        (40.0, 5.5),
        (60.0, 40.0),
    ];
    let _ = draw_aa_polyline(black_box(&pts), 2.0, Rgb565::WHITE, &aa, &mut target);
    let _ = fill_aa_circle((black_box(32.0), 24.0), 8.0, Rgb565::RED, &aa, &mut target);
    let _ = draw_aa_ring(
        (32.0, black_box(24.0)),
        12.0,
        6.0,
        Rgb565::BLUE,
        &aa,
        &mut target,
    );
    let _ = fill_aa_sector(
        (32.0, 24.0),
        14.0,
        black_box(4.0),
        0.0,
        black_box(2.0),
        Rgb565::CYAN,
        &aa,
        &mut target,
    );

    black_box(target.checksum());
    loop {
        core::hint::spin_loop();
    }
}
