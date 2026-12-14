//! Guard binary: heapless/memory utilities and the colour/theme API, linked
//! without a global allocator (issue #50).
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{NullTarget, H, W};
use core::hint::black_box;
use embedded_charts::chart::traits::{Chart, ChartBuilder};
use embedded_charts::chart::LineChart;
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::heapless_utils::{
    sizes, string, vec as hvec, CircularBuffer, HeaplessConfig, HeaplessPool,
};
use embedded_charts::memory::pool::MemoryPoolManager;
use embedded_charts::memory::{
    ChartMemoryManager, FixedCapacityCollections, LabelStorage, ManagedSlidingWindow, MemoryStats,
};
use embedded_charts::style::rgb565_palettes;
use embedded_charts::style::{ColorPalette, Theme};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let n = black_box(6u8);
    let mut acc: u32 = 0;

    // --- heapless_utils ---
    let cfg = HeaplessConfig::default();
    acc = acc.wrapping_add(black_box(cfg.max_string_length + cfg.max_data_points) as u32);
    for c in [
        &HeaplessConfig::ULTRA,
        &HeaplessConfig::SMALL,
        &HeaplessConfig::MEDIUM,
        &HeaplessConfig::LARGE,
    ] {
        acc = acc.wrapping_add(black_box(c).max_series_count as u32);
    }

    let mut label = string::from_str_truncate::<16>(black_box("label"));
    let _ = string::push_str_safe(&mut label, black_box("-x"));
    let _ = string::push_char_safe(&mut label, black_box('!'));
    if let Ok(s) = string::try_from_str::<8>(black_box("abc")) {
        acc = acc.wrapping_add(s.len() as u32);
    }
    let num = string::format_number::<16>(black_box(3.14159f32), black_box(2));
    acc = acc.wrapping_add((label.len() + num.len()) as u32);

    let mut v: sizes::SmallVec<u8> = sizes::SmallVec::new();
    for i in 0..n {
        let _ = hvec::push_safe(&mut v, black_box(n - i));
    }
    let _ = hvec::extend_safe(&mut v, black_box([1u8, 2, 3]));
    hvec::insertion_sort(&mut v);
    let _ = hvec::find_index(&v, &black_box(3u8));
    let _ = hvec::remove_item(&mut v, &black_box(2u8));
    if let Ok(c) = hvec::try_from_slice::<u8, 8>(black_box(&[1, 2, 3])) {
        acc = acc.wrapping_add(c.len() as u32);
    }

    let mut pool: HeaplessPool<u32, 4> = HeaplessPool::new();
    if let Some(i) = pool.allocate(black_box(7)) {
        if let Some(x) = pool.get_mut(i) {
            *x += 1;
        }
        acc = acc.wrapping_add(pool.get(i).copied().unwrap_or(0));
        let _ = pool.deallocate(i);
    }
    acc = acc.wrapping_add(
        (pool.allocated_count() + pool.is_full() as usize + pool.is_empty() as usize) as u32,
    );

    let mut ring: CircularBuffer<i32, 8> = CircularBuffer::new();
    for i in 0..n {
        ring.push(black_box(i32::from(i)));
    }
    let _ = ring.pop();
    acc = acc.wrapping_add(ring.iter().sum::<i32>() as u32 + ring.len() as u32);
    if ring.is_full() || ring.is_empty() {
        ring.clear();
    }

    // --- memory ---
    let mut stats = MemoryStats::new(black_box(1024));
    stats.update_usage(black_box(300));
    acc = acc
        .wrapping_add(stats.utilization_percent() as u32 + stats.is_above_threshold(50.0) as u32);

    let mut mgr: ChartMemoryManager<2048> = ChartMemoryManager::new();
    mgr.update_usage(black_box(512));
    acc = acc.wrapping_add((mgr.high_water_mark() + mgr.is_memory_critical(0.5) as usize) as u32);
    mgr.reset_stats();

    let mut win: ManagedSlidingWindow<f32, 8> = ManagedSlidingWindow::new();
    for i in 0..n {
        win.push(black_box(f32::from(i)));
    }
    acc = acc.wrapping_add((win.len() + win.is_full() as usize + win.iter().count()) as u32);
    win.clear();

    let mut labels: LabelStorage<4, 12> = LabelStorage::new();
    let _ = labels.add_label(black_box("alpha"));
    acc = acc.wrapping_add(labels.get_label(0).map_or(0, |s| s.len()) as u32);
    labels.clear();

    let dv = FixedCapacityCollections::data_vec::<Point2D, 4>();
    let cv = FixedCapacityCollections::color_vec::<Rgb565, 4>();
    let sv = FixedCapacityCollections::string_vec::<4, 8>();
    acc = acc.wrapping_add((dv.len() + cv.len() + sv.len()) as u32);

    let mut pools: MemoryPoolManager<2, 2, 2, 1> = MemoryPoolManager::new();
    if let Some(h) = pools.allocate(black_box(40)) {
        let _ = pools.deallocate(h);
    }
    acc = acc.wrapping_add(pools.defragment() as u32 + pools.is_fragmentation_critical() as u32);
    acc = acc.wrapping_add(pools.total_memory_usage().total_allocated as u32);
    pools.reset_all();

    // --- colour / theme ---
    let r = black_box(200u8) >> 3;
    let mut palette: ColorPalette<Rgb565, 8> = ColorPalette::new();
    let _ = palette.add_color(Rgb565::new(r, black_box(20), black_box(5)));
    let _ = palette.add_color(Rgb565::new(black_box(3), black_box(40), r));
    let _ = palette.next_color();
    acc = acc.wrapping_add(palette.len() as u32 + palette.get_color(1).map_or(0, |c| c.r() as u32));
    palette.reset();
    let mk_pro: fn() -> ColorPalette<Rgb565, 8> = black_box(rgb565_palettes::professional_palette);
    let mk_ocean: fn() -> ColorPalette<Rgb565, 8> = black_box(rgb565_palettes::ocean_palette);
    let (pro, ocean) = (mk_pro(), mk_ocean());
    let pick = if black_box(n) > 3 { pro } else { ocean };
    let line_color = pick.get_color(black_box(0)).unwrap_or(Rgb565::BLACK);

    let mk_theme: fn() -> Theme<Rgb565> = black_box(match black_box(n) % 4 {
        0 => Theme::light,
        1 => Theme::dark,
        2 => Theme::vibrant,
        _ => Theme::cyberpunk,
    });
    let theme = mk_theme();

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..n {
        let _ = data.push(Point2D::new(f32::from(i), f32::from(i * i)));
    }

    let mut target = NullTarget::new();
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));
    if let Ok(chart) = LineChart::builder()
        .line_color(if black_box(n) > 2 {
            theme.primary
        } else {
            line_color
        })
        .background_color(theme.background)
        .build()
    {
        let _ = chart.draw(
            black_box(&data),
            chart.config(),
            viewport,
            black_box(&mut target),
        );
    }

    acc = acc.wrapping_add(target.checksum());
    black_box(acc);
    loop {
        core::hint::spin_loop();
    }
}
