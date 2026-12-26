//! Guard binary: the fluent builders (every preset, every setter and the
//! `fluent::quick` functions) and `Display`/`Debug` formatting of every error
//! type, with black_box inputs and no global allocator.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{NullTarget, H, W};
use core::fmt::Write;
use core::hint::black_box;
// `fluent::Chart` hides the prelude's `Chart` trait, which provides `draw`.
use embedded_charts::chart::traits::Chart as _;
use embedded_charts::error::{ChartError, DataError, LayoutError, RenderError};
use embedded_charts::fluent::{quick, Chart, ChartPreset};
use embedded_charts::prelude::{
    BarChart, LineChart, Point, Point2D, Rgb565, RgbColor, StaticDataSeries,
};
use embedded_graphics::{geometry::Size, primitives::Rectangle};

type Data = StaticDataSeries<Point2D, 256>;

/// Folds the formatted bytes into a checksum.
struct Sink(u32);

impl Write for Sink {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for b in s.bytes() {
            self.0 = self.0.rotate_left(5).wrapping_add(u32::from(b));
        }
        Ok(())
    }
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W, H))
}

fn draw_line(chart: &LineChart<Rgb565>, data: &Data, target: &mut NullTarget) {
    let _ = chart.draw(data, chart.config(), viewport(), black_box(target));
}

fn draw_bar(chart: &BarChart<Rgb565>, data: &Data, target: &mut NullTarget) {
    let _ = chart.draw(data, chart.config(), viewport(), black_box(target));
}

fn fluent_charts(data: &Data, target: &mut NullTarget) {
    let presets = [
        ChartPreset::Professional,
        ChartPreset::Embedded,
        ChartPreset::Vibrant,
        ChartPreset::Pastel,
        ChartPreset::Dark,
    ];
    for preset in black_box(presets) {
        // The preset alone, then every setter on top of it.
        if let Ok(chart) = Chart::line().preset(preset).build() {
            draw_line(&chart, data, target);
        }
        if let Ok(chart) = Chart::line()
            .preset(preset)
            .color(black_box(Rgb565::RED))
            .line_width(black_box(2))
            .with_markers()
            .marker_size(black_box(3))
            .build()
        {
            draw_line(&chart, data, target);
        }
        if let Ok(chart) = Chart::bar().preset(preset).build() {
            draw_bar(&chart, data, target);
        }
        if let Ok(chart) = Chart::bar()
            .preset(preset)
            .color(black_box(Rgb565::GREEN))
            .bar_width(black_box(4))
            .build()
        {
            draw_bar(&chart, data, target);
        }
    }

    // Function pointers through black_box: LTO would otherwise inline all of
    // `fluent` and leave check-coverage.sh no symbol to find.
    let lines = [
        quick::line_chart::<Rgb565> as fn() -> _,
        quick::professional_line_chart::<Rgb565>,
        quick::embedded_line_chart::<Rgb565>,
    ];
    for make in black_box(lines) {
        if let Ok(chart) = make() {
            draw_line(&chart, data, target);
        }
    }
    let bar = quick::bar_chart::<Rgb565> as fn() -> _;
    if let Ok(chart) = black_box(bar)() {
        draw_bar(&chart, data, target);
    }
}

/// `Display`, `Debug` and the `source` chain of one error.
fn format_error(sink: &mut Sink, error: &dyn core::error::Error) {
    let _ = write!(sink, "{error} {error:?} {error:#?}");
    if let Some(source) = error.source() {
        let _ = write!(sink, "{source}");
    }
}

fn format_errors(sink: &mut Sink) {
    let chart = [
        ChartError::InsufficientData,
        ChartError::InvalidRange,
        ChartError::InvalidData,
        ChartError::MemoryFull,
        ChartError::RenderingError,
        ChartError::InvalidConfiguration,
        ChartError::DataError(DataError::BufferFull),
    ];
    for e in black_box(chart) {
        format_error(sink, &e);
    }

    let data = [
        DataError::InvalidDataPoint,
        DataError::BufferFull,
        DataError::InsufficientData,
    ];
    for e in black_box(data) {
        format_error(sink, &e);
        format_error(sink, &ChartError::from(e));
    }

    for e in black_box([LayoutError::InsufficientSpace]) {
        format_error(sink, &e);
        format_error(sink, &ChartError::from(e));
    }

    for e in black_box([RenderError::DrawingFailed, RenderError::TextRenderingFailed]) {
        format_error(sink, &e);
        format_error(sink, &ChartError::from(e));
    }
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut data = Data::new();
    for i in 0..black_box(8u8) {
        let _ = data.push(Point2D::new(f32::from(i), black_box(f32::from(i * 3 % 11))));
    }
    let data = black_box(data);

    let mut target = NullTarget::new();
    fluent_charts(&data, &mut target);
    black_box(target.checksum());

    let mut sink = Sink(0);
    format_errors(&mut sink);
    black_box(sink.0);

    loop {
        core::hint::spin_loop();
    }
}
