//! Interaction and animation scenarios.
//!
//! `interact_*` cover `DataViewport` and `find_nearest_point`, `anim_*` cover
//! the animators, `TimeBasedProgress` and one frame each of the animated line
//! and bar charts. Every `f32` result goes into the checksum by its bits.

use crate::{DataSum, FrameBuffer, Scenario};
use core::hint::black_box;
use embedded_charts::animation::{
    ChartAnimator, EasingFunction, MultiStateAnimator, StreamingAnimator, TimeBasedProgress,
};
use embedded_charts::chart::traits::AnimatedChart;
use embedded_charts::chart::{AnimatedBarChart, AnimatedLineChart};
use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::series::MultiSeries;
use embedded_charts::heapless;
use embedded_charts::interaction::{find_nearest_point, DataViewport, PointSeriesSet};
use embedded_charts::prelude::*;
use embedded_charts::time::ManualTimeProvider;
use embedded_graphics::{
    geometry::{Dimensions, Point, Size},
    pixelcolor::Rgb565,
    primitives::Rectangle,
};

/// The scenarios of this family.
pub static SCENARIOS: &[Scenario] = &[
    Scenario::data("interact_zoom", interact_zoom),
    Scenario::data("interact_zoom_screen", interact_zoom_screen),
    Scenario::data("interact_pan", interact_pan),
    Scenario::data("interact_limits", interact_limits),
    Scenario::data("interact_mapping", interact_mapping),
    Scenario::data("interact_nearest", interact_nearest),
    Scenario::data("anim_value", anim_value),
    Scenario::data("anim_series", anim_series),
    Scenario::data("anim_multi_state", anim_multi_state),
    Scenario::data("anim_streaming", anim_streaming),
    Scenario::data("anim_time", anim_time),
    Scenario::draw("anim_line_frame", anim_line_frame),
    Scenario::draw("anim_bar_frame", anim_bar_frame),
];

/// Progress values for the animators, including one above 100.
const PROGRESS: [u8; 8] = [0, 1, 33, 50, 67, 99, 100, 255];

const EASINGS: [EasingFunction; 4] = [
    EasingFunction::Linear,
    EasingFunction::EaseIn,
    EasingFunction::EaseOut,
    EasingFunction::EaseInOut,
];

/// The plot area of the screen mappings.
fn plot() -> Rectangle {
    black_box(Rectangle::new(Point::new(7, 5), Size::new(113, 51)))
}

/// A viewport over `min_x, max_x, min_y, max_y`.
fn viewport(b: [f32; 4]) -> Option<DataViewport> {
    let [min_x, max_x, min_y, max_y] = black_box(b);
    FloatBounds::new(min_x, max_x, min_y, max_y)
        .ok()
        .map(DataViewport::new)
}

fn add_point(sum: &mut DataSum, p: Point2D) {
    sum.f32(p.x);
    sum.f32(p.y);
}

fn add_pixel(sum: &mut DataSum, p: Point) {
    sum.i32(p.x);
    sum.i32(p.y);
}

/// Adds the window and the zoom level. False if the window is not an ordered,
/// non-empty part of the full bounds, or the level is not within the limits.
fn add_window(sum: &mut DataSum, vp: &DataViewport) -> bool {
    add_window_within(sum, vp, 1.001)
}

/// [`add_window`], allowing a level up to `slack` times the maximum zoom.
fn add_window_within(sum: &mut DataSum, vp: &DataViewport, slack: f32) -> bool {
    let (v, full) = (vp.visible(), vp.full_bounds());
    let level = vp.zoom_level();
    let (_, max_zoom) = vp.zoom_limits();
    sum.f32(v.min_x);
    sum.f32(v.max_x);
    sum.f32(v.min_y);
    sum.f32(v.max_y);
    sum.f32(level);
    v.min_x >= full.min_x
        && v.max_x <= full.max_x
        && v.min_y >= full.min_y
        && v.max_y <= full.max_y
        && v.min_x < v.max_x
        && v.min_y < v.max_y
        // Rounding of the window edges may leave the level just outside.
        && level >= 0.999
        && level <= max_zoom * slack
}

#[inline(never)]
fn interact_zoom(sum: &mut DataSum) -> bool {
    let Some(mut vp) = viewport([-3.0, 17.0, 0.5, 40.5]) else {
        return false;
    };
    let mut ok = true;
    for (factor, x, y) in black_box([
        (2.0, 5.0, 20.0),
        (1.7, 1.3, 33.3),
        (3.3, 6.1, 11.7),
        (0.6, -3.0, 40.5),
        (1000.0, 8.0, 8.0),
        (0.9, 8.0, 8.0),
        (0.001, 0.0, 0.0),
        (1.25, 30.0, -10.0),
    ]) {
        let anchor = Point2D::new(x, y);
        vp.zoom(factor, anchor);
        ok &= add_window(sum, &vp);
        sum.bool(vp.contains(anchor));
    }
    // Documented as ignored.
    let before = vp.visible();
    for factor in black_box([0.0, -2.0, f32::NAN, f32::INFINITY]) {
        vp.zoom(factor, Point2D::new(1.0, 1.0));
    }
    vp.zoom(black_box(2.0), Point2D::new(f32::NAN, 1.0));
    ok &= vp.visible() == before;
    ok && add_window(sum, &vp)
}

#[inline(never)]
fn interact_zoom_screen(sum: &mut DataSum) -> bool {
    let Some(mut vp) = viewport([0.0, 10.0, -5.0, 5.0]) else {
        return false;
    };
    let screen = plot();
    let mut ok = true;
    for (factor, x, y) in black_box([
        (1.5, 30, 20),
        (2.0, 63, 30),
        (3.7, 101, 8),
        (0.7, 8, 54),
        (1.1, 77, 41),
        (1.1, 77, 41),
        (50.0, 7, 5),
        (0.3, 119, 55),
    ]) {
        let at = Point::new(x, y);
        add_point(sum, vp.screen_to_data(at, screen));
        vp.zoom_at_screen(factor, at, screen);
        ok &= add_window(sum, &vp);
        add_point(sum, vp.screen_to_data(at, screen));
    }
    ok
}

#[inline(never)]
fn interact_pan(sum: &mut DataSum) -> bool {
    let Some(mut vp) = viewport([0.0, 100.0, -1.0, 1.0]) else {
        return false;
    };
    let screen = plot();
    vp.zoom(black_box(4.0), Point2D::new(40.0, 0.25));
    let mut ok = add_window(sum, &vp);
    for (dx, dy) in black_box([
        (3.5, 0.1),
        (-12.25, -0.3),
        (1.0e-12, -1.0e-12),
        (1000.0, 1000.0),
        (-1000.0, -1000.0),
        (f32::NAN, 0.5),
    ]) {
        vp.pan(dx, dy);
        ok &= add_window(sum, &vp);
    }
    for (dx, dy) in black_box([(-10, 7), (33, -12), (1, 1), (-100_000, 100_000), (0, 0)]) {
        vp.pan_screen(dx, dy, screen);
        ok &= add_window(sum, &vp);
    }
    vp.reset();
    ok &= vp.visible() == vp.full_bounds();
    ok && add_window(sum, &vp)
}

#[inline(never)]
fn interact_limits(sum: &mut DataSum) -> bool {
    let Some(vp) = viewport([0.0, 64.0, 0.0, 32.0]) else {
        return false;
    };
    let mut vp = vp.with_zoom_limits(black_box(2.0), black_box(8.0));
    let mut ok = vp.zoom_limits() == (2.0, 8.0) && add_window(sum, &vp);
    vp.zoom(black_box(100.0), Point2D::new(50.0, 3.0));
    ok &= add_window(sum, &vp);
    for (min, max) in black_box([
        (0.25, 3.0),
        (f32::NAN, 6.0),
        (4.0, f32::INFINITY),
        (5.0, 1.0),
    ]) {
        vp.set_zoom_limits(min, max);
        let (lo, hi) = vp.zoom_limits();
        sum.f32(lo);
        sum.f32(hi);
        ok &= lo >= 1.0 && hi >= lo && add_window(sum, &vp);
    }
    vp.reset();
    ok &= add_window(sum, &vp);

    // Values where `f32` is coarse: the window stops at a few steps and a tiny
    // pan moves by one step.
    let Some(mut coarse) = viewport([1.0e8, 1.0e8 + 4096.0, -1.0e-3, 1.0e-3]) else {
        return false;
    };
    let screen = plot();
    // `f32` values are 8 apart here, so the edges of a window of 40.96 (100x)
    // round to one of 40: the level reads 102.4, above the maximum.
    for factor in black_box([1000.0, 1000.0, 0.999, 3.0]) {
        coarse.zoom_at_screen(factor, Point::new(40, 33), screen);
        ok &= add_window_within(sum, &coarse, 1.03);
    }
    coarse.pan(black_box(1.0e-9), black_box(-1.0e-12));
    ok &= add_window_within(sum, &coarse, 1.03);
    add_point(sum, coarse.screen_to_data(Point::new(41, 33), screen));
    ok
}

#[inline(never)]
fn interact_mapping(sum: &mut DataSum) -> bool {
    let Some(mut vp) = viewport([-2.5, 7.5, 1.0, 4.0]) else {
        return false;
    };
    vp.zoom(black_box(1.3), Point2D::new(1.0, 2.0));
    let screen = plot();
    let mut ok = true;
    for point in black_box([
        Point2D::new(0.0, 2.0),
        Point2D::new(3.3, 3.9),
        Point2D::new(-2.5, 1.0),
        Point2D::new(7.5, 4.0),
        Point2D::new(-100.0, 100.0),
        Point2D::new(1.0e30, -1.0e30),
    ]) {
        add_pixel(sum, vp.data_to_screen(point, screen));
    }
    // Corners and interior pixels: each maps back to itself.
    for x in black_box([7, 8, 40, 63, 118, 119]) {
        for y in black_box([5, 6, 30, 54, 55]) {
            let at = Point::new(x, y);
            let data = vp.screen_to_data(at, screen);
            add_point(sum, data);
            ok &= vp.data_to_screen(data, screen) == at;
        }
    }
    // Outside the plot area.
    add_point(
        sum,
        vp.screen_to_data(black_box(Point::new(-20, 90)), screen),
    );
    ok
}

/// Queries `series` at fixed positions. False if a hit contradicts the
/// series, the mapping or the radius, or if nothing or everything is hit.
fn query<S: PointSeriesSet + ?Sized>(sum: &mut DataSum, series: &S, vp: &DataViewport) -> bool {
    let screen = plot();
    let mut ok = true;
    let (mut hits, mut misses) = (0u32, 0u32);
    for (x, y, radius) in black_box([
        (30, 40, 200),
        (63, 30, 12),
        (100, 10, 40),
        (7, 55, 0),
        (7, 55, 25),
        (-500, -500, 3),
        (90, 33, u32::MAX),
    ]) {
        let at = Point::new(x, y);
        match find_nearest_point(series, vp, screen, at, radius) {
            Some(hit) => {
                hits += 1;
                sum.usize(hit.series_index);
                sum.usize(hit.point_index);
                add_point(sum, hit.point);
                add_pixel(sum, hit.screen_point);
                sum.u32(hit.distance_sq);
                ok &= series.series_points(hit.series_index).get(hit.point_index)
                    == Some(&hit.point)
                    && vp.data_to_screen(hit.point, screen) == hit.screen_point
                    && u64::from(hit.distance_sq) <= u64::from(radius) * u64::from(radius);
            }
            None => {
                misses += 1;
                sum.bool(false);
            }
        }
    }
    ok && hits > 0 && misses > 0
}

#[inline(never)]
fn interact_nearest(sum: &mut DataSum) -> bool {
    let Some(mut vp) = viewport([0.0, 10.0, 0.0, 10.0]) else {
        return false;
    };
    let a = black_box([
        Point2D::new(0.0, 0.0),
        Point2D::new(2.0, 5.0),
        Point2D::new(5.0, 5.0),
        Point2D::new(9.0, 9.0),
    ]);
    let b = black_box([
        Point2D::new(5.0, 5.0),
        Point2D::new(f32::NAN, 7.0),
        Point2D::new(8.0, 2.0),
    ]);
    let slices: [&[Point2D]; 2] = [&a, &b];

    let mut multi = MultiSeries::<Point2D, 2, 8>::new();
    for points in slices {
        let mut series = StaticDataSeries::<Point2D, 8>::new();
        for p in points {
            if series.push(*p).is_err() {
                return false;
            }
        }
        if multi.add_series(series).is_err() {
            return false;
        }
    }
    let Some(single) = multi.get_series(0) else {
        return false;
    };

    let mut ok = query(sum, &slices, &vp);
    ok &= query(sum, &slices[..], &vp);
    ok &= query(sum, &multi, &vp);
    ok &= query(sum, single, &vp);
    // Zoomed in, points outside the window are ignored.
    vp.zoom(black_box(1.8), Point2D::new(9.0, 8.0));
    ok &= query(sum, &multi, &vp);
    ok
}

#[inline(never)]
fn anim_value(sum: &mut DataSum) -> bool {
    let mut ok = true;
    for easing in black_box(EASINGS) {
        let number = ChartAnimator::new(black_box(-7.0f32), black_box(113.0), easing);
        let integer = ChartAnimator::new(black_box(-1000i32), black_box(3001), easing);
        for progress in black_box(PROGRESS) {
            let (Some(f), Some(i)) = (number.value_at(progress), integer.value_at(progress)) else {
                return false;
            };
            let (mut f_into, mut i_into) = (0.0, 0);
            ok &= number.value_into(progress, &mut f_into)
                && integer.value_into(progress, &mut i_into)
                && f_into.to_bits() == f.to_bits()
                && i_into == i
                && (-7.0..=113.0).contains(&f)
                && (-1000..=3001).contains(&i)
                && (progress != 0 || (f == -7.0 && i == -1000))
                && (progress < 100 || (f == 113.0 && i == 3001));
            sum.f32(f);
            sum.i32(i);
        }
    }
    ok
}

/// `n` points at x = 0, 1, 2, ... with y = `scale` times a fixed shape.
fn series(n: u8, scale: f32) -> Option<StaticDataSeries<Point2D, 256>> {
    const SHAPE: [f32; 8] = [2.0, 6.5, 4.25, 9.0, 3.5, 7.75, 5.0, 8.5];
    let mut out = StaticDataSeries::new();
    let mut x = 0.0;
    for y in SHAPE.iter().take(usize::from(n)) {
        out.push(Point2D::new(x, y * black_box(scale))).ok()?;
        x += 1.0;
    }
    Some(out)
}

#[inline(never)]
fn anim_series(sum: &mut DataSum) -> bool {
    // The library animates series of capacity 256 only. The lengths differ:
    // the result has the shorter one.
    let (Some(from), Some(to)) = (series(black_box(8), 1.0), series(black_box(6), 0.3)) else {
        return false;
    };
    let animator = ChartAnimator::new(from, to, black_box(EasingFunction::EaseInOut));
    let mut into = StaticDataSeries::new();
    let mut ok = true;
    for progress in black_box(PROGRESS) {
        let Some(value) = animator.value_at(progress) else {
            return false;
        };
        ok &= animator.value_into(progress, &mut into)
            && value.len() == 6
            && into.len() == value.len();
        sum.usize(value.len());
        for (a, b) in value.as_slice().iter().zip(into.as_slice()) {
            ok &= a.x.to_bits() == b.x.to_bits() && a.y.to_bits() == b.y.to_bits();
            add_point(sum, *a);
        }
    }
    ok
}

/// Three values, `base` apart.
fn triple(base: f32) -> Option<heapless::Vec<f32, 4>> {
    let base = black_box(base);
    heapless::Vec::from_slice(&[base, base * 2.0, base * -3.0]).ok()
}

#[inline(never)]
fn anim_multi_state(sum: &mut DataSum) -> bool {
    let mut animator = MultiStateAnimator::<heapless::Vec<f32, 4>, 4>::new();
    let mut into = heapless::Vec::new();
    let mut ok = animator.value_at(black_box(50)).is_none() && !animator.value_into(50, &mut into);
    // Added out of order; the fifth does not fit.
    for (progress, base, easing) in black_box([
        (90, 7.5, EasingFunction::EaseOut),
        (10, 1.0, EasingFunction::Linear),
        (60, -4.0, EasingFunction::EaseInOut),
        (30, 12.0, EasingFunction::EaseIn),
    ]) {
        let Some(state) = triple(base) else {
            return false;
        };
        ok &= animator.add_keyframe(progress, state, easing).is_ok();
    }
    let Some(extra) = triple(2.0) else {
        return false;
    };
    ok &= animator
        .add_keyframe(black_box(50), extra, EasingFunction::Linear)
        .is_err()
        && animator.keyframe_count() == 4;
    for progress in black_box([0, 9, 10, 11, 29, 30, 45, 60, 61, 75, 89, 90, 100, 255]) {
        let Some(value) = animator.value_at(progress) else {
            return false;
        };
        ok &= animator.value_into(progress, &mut into) && value.len() == 3 && into == value;
        for v in &value {
            sum.f32(*v);
        }
    }
    animator.clear();
    ok && animator.keyframe_count() == 0 && animator.value_at(0).is_none()
}

#[inline(never)]
fn anim_streaming(sum: &mut DataSum) -> bool {
    let mut stream = StreamingAnimator::<f32>::new();
    let mut ok = stream.is_empty() && stream.capacity() == 100;
    // Four more than the window holds, so the oldest four drop out.
    let mut value = black_box(0.5f32);
    for _ in 0..black_box(104u8) {
        stream.set_interpolation_progress(black_box(40));
        stream.push_data(value);
        ok &= stream.interpolation_progress() == 0;
        value += 1.25;
    }
    ok &= stream.len() == 100 && stream.current_data().next() == Some(5.5);
    for v in stream.current_data() {
        sum.f32(v);
    }
    sum.usize(stream.len());
    stream.set_interpolation_progress(black_box(70));
    sum.u32(u32::from(stream.interpolation_progress()));
    stream.set_smooth_interpolation(black_box(false));
    ok &= !stream.is_smooth_interpolation_enabled();
    ok &= matches!(stream.update_with_delta(black_box(16)), Ok(false));
    stream.clear();
    ok && stream.is_empty() && stream.current_data().next().is_none()
}

/// Polls `timer` after each step and adds the progress. False if it is above
/// 100.
fn poll(
    sum: &mut DataSum,
    timer: &mut TimeBasedProgress,
    clock: &mut ManualTimeProvider,
    steps: &[u32],
) -> bool {
    let mut ok = true;
    for &step in steps {
        clock.advance_ms(step);
        let progress = timer.progress_from_time(clock);
        sum.u32(u32::from(progress));
        sum.bool(timer.is_complete(clock));
        ok &= progress <= 100;
    }
    ok
}

#[inline(never)]
fn anim_time(sum: &mut DataSum) -> bool {
    let mut clock = ManualTimeProvider::new();
    let mut once = TimeBasedProgress::new(black_box(700));
    let mut ok = poll(
        sum,
        &mut once,
        &mut clock,
        black_box(&[0, 1, 232, 117, 349, 1, 5000]),
    );
    ok &= once.is_complete(&clock) && once.progress_from_time(&clock) == 100;
    once.reset();
    ok &= once.progress_from_time(&clock) == 0 && !once.is_complete(&clock);

    let mut looping = TimeBasedProgress::new_looping(black_box(300));
    ok &= poll(
        sum,
        &mut looping,
        &mut clock,
        black_box(&[0, 100, 199, 1, 1234, u32::MAX / 4 + 7, 75]),
    );
    ok &= looping.is_looping() && !looping.is_complete(&clock);

    // Across the wrap of the millisecond clock.
    let start = black_box((u64::from(u32::MAX) - 100) * 1000);
    let mut wrapping = ManualTimeProvider::with_start_time(start);
    let mut timer = TimeBasedProgress::new(black_box(1000));
    ok &= timer.progress_from_time(&wrapping) == 0;
    wrapping.advance_ms(black_box(500));
    ok &= timer.progress_from_time(&wrapping) == 50;

    for elapsed in black_box([0, 1, 333, 699, 700, 701, u32::MAX]) {
        let (a, b) = (
            once.progress_from_elapsed(elapsed),
            looping.progress_from_elapsed(elapsed),
        );
        sum.u32(u32::from(a));
        sum.u32(u32::from(b));
        ok &= a <= 100 && b <= 100;
    }
    ok
}

/// The series 40 % of the way through an ease-out transition.
fn transition<C>(chart: &C) -> Option<StaticDataSeries<Point2D, 256>>
where
    C: AnimatedChart<Rgb565, AnimatedData = StaticDataSeries<Point2D, 256>>,
{
    let animator = chart.create_transition_animator(
        series(8, 1.0)?,
        series(8, 2.5)?,
        black_box(EasingFunction::EaseOut),
    );
    animator.value_at(black_box(40))
}

#[inline(never)]
fn anim_line_frame(fb: &mut FrameBuffer) -> bool {
    let chart = AnimatedLineChart::<Rgb565>::new();
    let Some(data) = transition(&chart) else {
        return false;
    };
    let area = black_box(fb.bounding_box());
    let drawn = chart.draw_animated(&data, chart.config(), area, fb, black_box(40));
    drawn.is_ok() && fb.lit() > 0
}

#[inline(never)]
fn anim_bar_frame(fb: &mut FrameBuffer) -> bool {
    let chart = AnimatedBarChart::<Rgb565>::new();
    let Some(data) = transition(&chart) else {
        return false;
    };
    let area = black_box(fb.bounding_box());
    let drawn = chart.draw_animated(&data, chart.config(), area, fb, black_box(40));
    drawn.is_ok() && fb.lit() > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;

    #[test]
    fn names() {
        let names: Vec<_> = SCENARIOS.iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            [
                "interact_zoom",
                "interact_zoom_screen",
                "interact_pan",
                "interact_limits",
                "interact_mapping",
                "interact_nearest",
                "anim_value",
                "anim_series",
                "anim_multi_state",
                "anim_streaming",
                "anim_time",
                "anim_line_frame",
                "anim_bar_frame",
            ]
        );
    }

    #[test]
    fn every_scenario_is_ok() {
        for s in SCENARIOS {
            match s.body {
                Body::Draw(f) => {
                    let mut fb = FrameBuffer::new();
                    assert!(f(&mut fb), "{}", s.name);
                    assert!(fb.lit() > 0, "{}", s.name);
                }
                Body::Data(f) => {
                    let mut sum = DataSum::new();
                    assert!(f(&mut sum), "{}", s.name);
                    assert!(sum.count() > 0, "{}", s.name);
                }
            }
        }
    }
}
