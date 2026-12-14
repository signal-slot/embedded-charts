//! No-alloc link guard (issue #50): animations.
//!
//! Draws every animated chart (line, bar, stacked bar, stacked line) at
//! black_box progress values and reaches every `Interpolatable` /
//! `interpolate_into` path (series, `heapless::Vec<f32>`, `StackedData`,
//! `ChartAnimator::value_into`, `MultiStateAnimator`) plus the time providers
//! and progress types. Large stacked data lives in statics.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use core::hint::black_box;
use core::ptr::addr_of_mut;

use common::{NullTarget, H, W};
use embedded_charts::animation::{
    ChartAnimator, EasingFunction, Interpolatable, MultiStateAnimator, StreamingAnimator,
    TimeBasedProgress,
};
use embedded_charts::chart::bar::AnimatedBarChart;
use embedded_charts::chart::line::AnimatedLineChart;
use embedded_charts::chart::stacked::{
    AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData,
};
use embedded_charts::chart::traits::AnimatedChart;
use embedded_charts::chart::traits::ChartConfig;
use embedded_charts::data::point::{IntPoint, Point2D};
use embedded_charts::data::series::StaticDataSeries;
use embedded_charts::heapless;
use embedded_charts::time::{ManualTimeProvider, MonotonicTimeProvider, TimeProvider};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::Rgb565,
    primitives::Rectangle,
};

type Series = StaticDataSeries<Point2D, 256>;
type Stacked = StackedData<Point2D, 256>;

// 64 KiB of RAM on the guard targets: the three stacked buffers are 16 KiB
// each, so they cannot sit on the stack.
static mut STACK_FROM: Option<Stacked> = None;
static mut STACK_TO: Option<Stacked> = None;
static mut STACK_OUT: Option<Stacked> = None;

fn series(scale: f32) -> Series {
    let mut s = Series::new();
    for i in 0..6u8 {
        let _ = s.push(Point2D::new(f32::from(i), f32::from(i) * scale));
    }
    s
}

fn fill(stacked: &mut Stacked, scale: f32) {
    *stacked = Stacked::new();
    let _ = stacked.add_layer(series(scale), "A", Rgb565::new(10, 20, 10));
    let _ = stacked.add_layer(series(scale * 0.5), "B", Rgb565::new(30, 5, 5));
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut target = NullTarget::new();
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));
    let progress = black_box(37u8);

    // Time providers and progress tracking.
    let mut manual = ManualTimeProvider::new();
    manual.advance_ms(black_box(120));
    let mono = MonotonicTimeProvider::new(|| black_box(5_000u64));
    let mut ticker = TimeBasedProgress::new(black_box(1000));
    let by_time = ticker.progress_from_time(&manual);
    let by_mono = TimeBasedProgress::new_looping(black_box(500))
        .progress_from_elapsed(mono.current_time_ms());
    let mut loops = TimeBasedProgress::new_looping(black_box(400));
    let by_loop = loops.progress_from_time(&manual);
    black_box((by_time, by_mono, by_loop, ticker.is_complete(&manual)));
    black_box(manual.elapsed_ms());

    // Easing functions.
    for e in [
        EasingFunction::Linear,
        EasingFunction::EaseIn,
        EasingFunction::EaseOut,
        EasingFunction::EaseInOut,
    ] {
        black_box(e.apply(black_box(0.3)));
    }

    // Scalar / point interpolation, interpolate_into default path (f32).
    let mut f_out = 0.0f32;
    black_box(black_box(1.0f32).interpolate_into(&black_box(5.0), 0.5, &mut f_out));
    black_box(f_out);
    black_box(black_box(3i32).interpolate(black_box(9), 0.5));
    black_box(
        black_box(Point2D::new(0.0, 0.0)).interpolate(black_box(Point2D::new(4.0, 4.0)), 0.5),
    );
    black_box(black_box(IntPoint::new(0, 0)).interpolate(black_box(IntPoint::new(8, 8)), 0.25));

    // heapless::Vec<f32, N> interpolate_into.
    let mut va: heapless::Vec<f32, 16> = heapless::Vec::new();
    let mut vb: heapless::Vec<f32, 16> = heapless::Vec::new();
    for i in 0..8u8 {
        let _ = va.push(f32::from(black_box(i)));
        let _ = vb.push(f32::from(black_box(i)) * 2.0);
    }
    let mut vo: heapless::Vec<f32, 16> = heapless::Vec::new();
    black_box(va.interpolate_into(&vb, black_box(0.5), &mut vo));
    black_box(va.clone().interpolate(vb.clone(), black_box(0.25)));
    black_box(&vo);

    // Series animator: value_at, value_into, retargeting.
    let from = series(black_box(1.0));
    let to = series(black_box(3.0));
    black_box(from.interpolate_into(&to, 0.5, &mut Series::new()));
    black_box(from.clone().interpolate(to.clone(), 0.5));
    let mut animator = ChartAnimator::new(from, to, EasingFunction::EaseInOut);
    let mut s_out = Series::new();
    black_box(animator.value_into(progress, &mut s_out));
    black_box(animator.value_at(progress));
    animator.set_easing(black_box(EasingFunction::EaseOut));
    animator.set_target(series(black_box(2.0)));
    black_box(AnimatedLineChart::<Rgb565>::interpolate_with_animator(
        &animator, progress,
    ));
    black_box(animator.easing());

    // Multi-keyframe animator on heapless::Vec<f32, 16>.
    let mut multi: MultiStateAnimator<heapless::Vec<f32, 16>, 4> = MultiStateAnimator::new();
    let _ = multi.add_keyframe(0, va.clone(), EasingFunction::Linear);
    let _ = multi.add_keyframe(100, vb.clone(), EasingFunction::EaseIn);
    black_box(multi.value_at(progress));
    let mut m_out: heapless::Vec<f32, 16> = heapless::Vec::new();
    black_box(multi.value_into(progress, &mut m_out));
    black_box(multi.keyframe_count());

    // Streaming animator.
    let mut stream: StreamingAnimator<Point2D> = StreamingAnimator::new();
    stream.push_data(Point2D::new(black_box(1.0), 2.0));
    stream.set_interpolation_progress(progress);
    black_box(stream.current_data().count());

    // Animated line chart.
    {
        let chart = AnimatedLineChart::<Rgb565>::new();
        let data = series(black_box(2.0));
        let _ = chart.draw_animated(
            black_box(&data),
            chart.config(),
            viewport,
            black_box(&mut target),
            progress,
        );
        let t = chart.create_transition_animator(
            data.clone(),
            series(black_box(4.0)),
            EasingFunction::Linear,
        );
        black_box(t.value_at(progress));
        black_box(chart.extract_animated_data(&data).ok());
    }

    // Animated bar chart.
    {
        let chart = AnimatedBarChart::<Rgb565>::new();
        let data = series(black_box(2.0));
        let _ = chart.draw_animated(
            black_box(&data),
            chart.config(),
            viewport,
            black_box(&mut target),
            progress,
        );
        let t = chart.create_transition_animator(
            data.clone(),
            series(black_box(4.0)),
            EasingFunction::EaseIn,
        );
        black_box(t.value_at(progress));
        black_box(chart.extract_animated_data(&data).ok());
    }

    // Stacked data: interpolate_into through statics, then draw both
    // animated stacked charts.
    {
        // SAFETY: single-threaded entry point; each static is borrowed once.
        let (from, to, out) = unsafe {
            (
                (*addr_of_mut!(STACK_FROM)).insert(Stacked::new()),
                (*addr_of_mut!(STACK_TO)).insert(Stacked::new()),
                (*addr_of_mut!(STACK_OUT)).insert(Stacked::new()),
            )
        };
        fill(from, black_box(1.0));
        fill(to, black_box(3.0));
        *out = Stacked::new();
        black_box(from.interpolate_into(to, f32::from(progress) / 100.0, out));

        let bar_cfg = ChartConfig::<Rgb565>::default();
        let line_cfg = ChartConfig::<Rgb565>::default();
        let bar = AnimatedStackedBarChart::<Rgb565>::new();
        let _ = bar.draw_animated(
            black_box(&*out),
            &bar_cfg,
            viewport,
            black_box(&mut target),
            progress,
        );
        let line = AnimatedStackedLineChart::<Rgb565>::new();
        let _ = line.draw_animated(
            black_box(&*out),
            &line_cfg,
            viewport,
            black_box(&mut target),
            progress,
        );
        black_box(bar.extract_animated_data(out).ok().map(|d| d.layer_count()));
        black_box(
            line.extract_animated_data(out)
                .ok()
                .map(|d| d.layer_count()),
        );
    }

    black_box(target.checksum());
    loop {
        core::hint::spin_loop();
    }
}
