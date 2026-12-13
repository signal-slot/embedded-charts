//! Links embedded-charts for a bare-metal target with NO global allocator.
//! If the library ever references `alloc` again this fails at link time
//! ("no global memory allocator found but one is required"). See issue #50.
#![no_std]
#![no_main]

use core::hint::black_box;
use cortex_m_rt::entry;
use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

const W: u32 = 64;
const H: u32 = 48;

struct FrameBuffer {
    pixels: [BinaryColor; (W * H) as usize],
}

impl OriginDimensions for FrameBuffer {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for FrameBuffer {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < W && (p.y as u32) < H {
                self.pixels[(p.y as u32 * W + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
}

#[entry]
fn main() -> ! {
    let mut fb = FrameBuffer {
        pixels: [BinaryColor::Off; (W * H) as usize],
    };

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..8u8 {
        let _ = data.push(Point2D::new(f32::from(i), f32::from(i * i)));
    }

    if let Ok(chart) = LineChart::builder().line_color(BinaryColor::On).build() {
        let viewport = Rectangle::new(Point::zero(), Size::new(W, H));
        let _ = chart.draw(
            black_box(&data),
            chart.config(),
            viewport,
            black_box(&mut fb),
        );
    }
    black_box(&fb);

    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));

    // Heatmap: 4x3 grid through a 2-stop ramp.
    {
        use embedded_charts::chart::heatmap::{ColorRamp, HeatmapChart, HeatmapData};
        let mut grid: HeatmapData<4, 3> = HeatmapData::new();
        for r in 0..3usize {
            for c in 0..4usize {
                let _ = grid.set(c, r, (c + r) as f32);
            }
        }
        if let Ok(ramp) =
            ColorRamp::<BinaryColor, 2>::from_colors(&[BinaryColor::Off, BinaryColor::On])
        {
            if let Ok(chart) = HeatmapChart::<BinaryColor, 2>::builder().ramp(ramp).build() {
                let _ = chart.draw(black_box(&grid), viewport, black_box(&mut fb));
            }
        }
    }

    // Box plot: 2 categories.
    {
        use embedded_charts::chart::boxplot::{BoxPlotChart, BoxPlotData, BoxPlotStats};
        let mut bp: BoxPlotData<2> = BoxPlotData::new();
        if let Ok(s) = BoxPlotStats::new(1.0, 2.0, 3.0, 4.0, 5.0) {
            let _ = bp.push(s);
        }
        if let Ok(s) = BoxPlotStats::new(2.0, 3.0, 4.5, 6.0, 8.0) {
            let _ = bp.push(s);
        }
        if let Ok(chart) = BoxPlotChart::<BinaryColor>::builder()
            .box_color(BinaryColor::On)
            .median_color(BinaryColor::On)
            .whisker_color(BinaryColor::On)
            .build()
        {
            let _ = chart.draw(black_box(&bp), viewport, black_box(&mut fb));
        }
    }

    // Error bars over a few points.
    {
        use embedded_charts::chart::error_bar::{
            ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue,
        };
        let mut eb: ErrorBarData<4> = ErrorBarData::new();
        for i in 0..3u8 {
            let _ = eb.push(ErrorPoint::new(
                Point2D::new(f32::from(i), f32::from(i) * 2.0),
                ErrorValue::symmetric(0.5),
            ));
        }
        let renderer = ErrorBarRenderer::<BinaryColor>::builder()
            .color(BinaryColor::On)
            .build();
        if let Ok(bounds) = eb.bounds() {
            let _ =
                renderer.draw_with_bounds(black_box(&eb), viewport, &bounds, black_box(&mut fb));
        }
    }

    // Interaction: zoom, pan, nearest-point hit test and highlight.
    {
        use embedded_charts::interaction::{
            draw_highlight, find_nearest_point, DataViewport, HighlightStyle,
        };
        let pts = [
            Point2D::new(1.0, 1.0),
            Point2D::new(5.0, 5.0),
            Point2D::new(9.0, 3.0),
        ];
        if let Ok(full) = embedded_charts::data::bounds::FloatBounds::new(0.0, 10.0, 0.0, 10.0) {
            let mut dv = DataViewport::new(full);
            dv.zoom(2.0, Point2D::new(5.0, 5.0));
            dv.pan(1.0, 0.5);
            let series: [&[Point2D]; 1] = [&pts[..]];
            if let Some(hit) = find_nearest_point(
                black_box(&series),
                &dv,
                viewport,
                black_box(Point::new(32, 24)),
                16,
            ) {
                let _ = draw_highlight(
                    &hit,
                    &HighlightStyle::crosshair(BinaryColor::On, 3),
                    black_box(&mut fb),
                );
            }
        }
    }
    black_box(&fb);

    loop {
        cortex_m::asm::nop();
    }
}
