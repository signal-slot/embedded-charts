//! No-alloc link guard (issue #50): custom chart, dashboard and layout APIs.
//!
//! Lays out two line charts in a dashboard grid and draws them on the shared
//! Rgb565 null target. All inputs go through `black_box`.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{NullTarget, H, W};
use core::hint::black_box;
use embedded_charts::chart::custom::CustomChart;
use embedded_charts::chart::line::LineChart;
use embedded_charts::chart::traits::{Chart, ChartBuilder, ChartConfig, Margins};
use embedded_charts::dashboard::{
    DashboardLayout, GridLayout, GridPosition, LayoutPreset, SimpleDashboard,
};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::layout::{ChartLayout, ComponentPositioning, Viewport};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut target = NullTarget::new();
    let total = Rectangle::new(Point::zero(), Size::new(black_box(W), black_box(H)));

    // Custom chart (builder only: the type carries no state).
    if let Ok(custom) = CustomChart::<Rgb565>::builder().build() {
        black_box(&custom);
    }

    // Layout API.
    let layout = ChartLayout::new(black_box(total))
        .with_margins(Margins {
            top: black_box(1),
            right: 1,
            bottom: 1,
            left: 1,
        })
        .with_title(black_box(4))
        .and_then(|l| l.with_x_axis(black_box(4)))
        .and_then(|l| l.with_y_axis(black_box(4)));
    if let Ok(l) = layout {
        let _ = black_box(l.validate());
        black_box(l.chart_area());
    }
    let vp = Viewport::new(black_box(total))
        .with_zoom(black_box(1.5))
        .with_offset(Point::new(black_box(1), 2));
    black_box(vp.transform_point(Point::new(black_box(3), 4), total));
    black_box(vp.is_point_visible(Point::new(black_box(5), 6)));
    black_box(vp.visible_data_bounds(total));
    black_box(ComponentPositioning::center_in_container(
        Size::new(black_box(8), 8),
        total,
    ));
    black_box(ComponentPositioning::align_top_left(total, black_box(2)));

    // Dashboard API: two charts in a 1x2 grid.
    let dash = SimpleDashboard::new(1, 2, black_box(2));
    let preset = black_box(LayoutPreset::SideBySide).to_layout();
    let preset_vps = preset.calculate_viewports(total, black_box(2), 2);
    if let Ok(v) = preset_vps {
        black_box(v.len());
    }
    let _ = black_box(DashboardLayout::Flexible).calculate_viewports(total, 2, 2);
    let grid = GridLayout::new(black_box(1), black_box(2));
    let positions = [GridPosition::new(0, 0), GridPosition::with_span(0, 1, 1, 1)];
    if let Ok(v) = grid.calculate_viewports::<4>(total, black_box(&positions), 2) {
        black_box(v.len());
    }
    let all = dash.get_all_viewports::<4>(total, black_box(2));

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..8u8 {
        let i = black_box(i);
        let _ = data.push(Point2D::new(f32::from(i), f32::from(i * i)));
    }

    if let Ok(chart) = LineChart::<Rgb565>::builder()
        .line_color(black_box(Rgb565::RED))
        .build()
    {
        let config: ChartConfig<Rgb565> = chart.config().clone();
        let mut draw_in = |vp: Rectangle| {
            let _ = chart.draw(black_box(&data), &config, vp, black_box(&mut target));
        };
        draw_in(dash.get_viewport(GridPosition::new(0, 0), total));
        draw_in(dash.get_viewport(GridPosition::new(0, 1), total));
        if let Ok(v) = all {
            for r in v.iter() {
                draw_in(*r);
            }
        }
    }

    black_box(target.checksum());
    loop {
        core::hint::spin_loop();
    }
}
