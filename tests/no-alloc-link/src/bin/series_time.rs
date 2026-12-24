//! No-alloc link guard (issue #50): data series and their iterators, point
//! types, data bounds, chart layout and the `no_std` time providers. Nothing is
//! drawn; every result is folded into a checksum that is kept alive.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{H, W};
use core::cell::Cell;
use core::hint::black_box;
use embedded_charts::chart::traits::Margins;
use embedded_charts::data::{
    bounds::{calculate_bounds, calculate_multi_series_bounds, FloatBounds, IntBounds},
    point::{validate_point, IntPoint, Interpolatable, Point2D, TimestampedPoint},
    series::{DataSeries, MultiSeries, SlidingWindowSeries, StaticDataSeries},
};
use embedded_charts::layout::{ChartLayout, ComponentPositioning, LegendPosition, Viewport};
use embedded_charts::time::{ManualTimeProvider, MonotonicTimeProvider, TimeProvider};
use embedded_graphics::{
    geometry::{Point, Size},
    primitives::Rectangle,
};

struct Sum(u32);

impl Sum {
    fn add(&mut self, value: u32) {
        self.0 = self.0.rotate_left(5).wrapping_add(value);
    }

    fn float(&mut self, value: f32) {
        self.add(value.to_bits());
    }

    fn long(&mut self, value: u64) {
        self.add(value as u32);
        self.add((value >> 32) as u32);
    }

    fn text(&mut self, text: Option<&str>) {
        for byte in text.unwrap_or("").bytes() {
            self.add(u32::from(byte));
        }
    }

    fn pixel(&mut self, point: Point) {
        self.add(point.x as u32);
        self.add(point.y as u32);
    }

    fn area(&mut self, area: Rectangle) {
        self.pixel(area.top_left);
        self.add(area.size.width);
        self.add(area.size.height);
    }

    fn float_bounds(&mut self, b: FloatBounds) {
        for v in [b.min_x, b.max_x, b.min_y, b.max_y, b.width(), b.height()] {
            self.float(v);
        }
    }

    fn int_bounds(&mut self, b: IntBounds) {
        for v in [b.min_x, b.max_x, b.min_y, b.max_y, b.width(), b.height()] {
            self.add(v as u32);
        }
    }
}

/// `StaticDataSeries`: building, sorting (both algorithms) and iterating.
fn static_series(sum: &mut Sum) {
    let mut floats: StaticDataSeries<Point2D, 8> = StaticDataSeries::with_label(black_box("load"));
    for i in 0..black_box(10) {
        let point = Point2D::new(i as f32, ((i * 7) % 5) as f32);
        sum.add(u32::from(floats.push(point).is_ok()));
    }
    floats.set_label(black_box("a label longer than the thirty-two bytes kept"));
    sum.text(floats.label());
    for v in [floats.len(), floats.capacity(), floats.remaining_capacity()] {
        sum.add(v as u32);
    }
    sum.add(u32::from(floats.is_full()) | u32::from(floats.is_empty()) << 1);
    sum.add(u32::from(floats.calculate_bounds().is_ok()));
    for point in floats.iter().chain(floats.as_slice().iter().copied()) {
        sum.float(point.y);
    }
    for point in floats.iter_ref().chain(floats.data()) {
        sum.float(point.x);
    }
    let mut owned = DataSeries::iter(&floats);
    sum.add(owned.len() as u32);
    if let Some(point) = owned.next() {
        sum.float(point.y);
    }
    for point in owned {
        sum.float(point.x);
    }
    if let Some(point) = floats.get(black_box(3)) {
        sum.float(point.y);
    }
    if let Ok(bounds) = floats.bounds() {
        sum.float_bounds(bounds);
    }
    floats.clear();
    sum.add(floats.len() as u32);
    sum.add(StaticDataSeries::<Point2D, 2>::default().len() as u32);

    // Up to 16 points are insertion sorted, longer series merge sorted.
    for count in [black_box(9), black_box(24)] {
        let mut ints: StaticDataSeries<IntPoint, 24> = StaticDataSeries::new();
        let points = (0..count).map(|i| IntPoint::new((i * 13) % 11, (i * 5) % 17));
        sum.add(u32::from(ints.extend(points).is_ok()));
        ints.sort_by_x();
        for point in ints.as_slice() {
            sum.add(point.y as u32);
        }
        ints.sort_by_y();
        for point in ints.as_slice() {
            sum.add(point.x as u32);
        }
        if let Ok(bounds) = ints.bounds() {
            sum.int_bounds(bounds);
        }
    }

    let tuples = black_box([(1, 4), (2, -3), (3, 9)]);
    if let Ok(series) = StaticDataSeries::<IntPoint, 4>::from_tuples(&tuples) {
        sum.add(series.len() as u32);
    }
}

/// `SlidingWindowSeries` pushed past its capacity.
fn sliding_window(sum: &mut Sum) {
    let mut window: SlidingWindowSeries<TimestampedPoint, 6> =
        SlidingWindowSeries::with_label(black_box("window"));
    window.set_label(black_box("recent"));
    sum.text(window.label());
    for i in 0..black_box(15) {
        window.push(TimestampedPoint::new(i as f32, (i % 4) as f32));
        for point in window.iter().take(1) {
            sum.float(point.timestamp);
        }
    }
    for v in [window.current_len(), window.len(), window.capacity()] {
        sum.add(v as u32);
    }
    sum.add(u32::from(window.is_full()) | u32::from(window.is_empty()) << 1);
    for point in window.iter_chronological() {
        sum.float(point.value);
    }
    for point in DataSeries::iter(&window) {
        sum.float(point.timestamp);
    }
    if let Some(point) = window.get(black_box(5)) {
        sum.float(point.timestamp);
    }
    if let Ok(bounds) = calculate_bounds(window.iter()) {
        sum.float_bounds(bounds);
    }
    window.clear();
    sum.add(window.current_len() as u32);
    sum.add(SlidingWindowSeries::<Point2D, 2>::default().current_len() as u32);
}

/// `MultiSeries`, combined and multi-series bounds.
fn multi_series(sum: &mut Sum) {
    let mut multi: MultiSeries<Point2D, 3, 4> = MultiSeries::new();
    if let Ok(series) = multi.push_series(black_box("first")) {
        let _ = series.push(Point2D::new(black_box(1.0), 2.0));
        let _ = series.push(Point2D::new(3.0, black_box(-4.0)));
    }
    let mut second = StaticDataSeries::new();
    let _ = second.push(Point2D::new(black_box(8.0), 6.0));
    if let Ok(index) = multi.add_series(second) {
        sum.add(index as u32);
    }
    if let Some(series) = multi.get_series_mut(black_box(1)) {
        let _ = series.push(Point2D::new(black_box(9.0), 1.0));
    }
    if let Some(series) = multi.get_series(black_box(0)) {
        sum.text(series.label());
    }
    sum.add(multi.series_count() as u32);
    sum.add(u32::from(multi.is_empty()));
    for series in multi.iter_series() {
        sum.add(series.len() as u32);
    }
    if let Ok(bounds) = multi.combined_bounds() {
        sum.float_bounds(bounds);
    }
    if let Ok(bounds) = calculate_multi_series_bounds(multi.iter_series().map(|s| s.iter())) {
        sum.float_bounds(bounds);
    }
    multi.clear();
    sum.add(u32::from(multi.combined_bounds().is_err()));
    sum.add(MultiSeries::<IntPoint, 2, 2>::default().series_count() as u32);
}

/// Every point type: constructors, conversions and point methods.
fn points(sum: &mut Sum) {
    let float = Point2D::from(black_box((3.0, 4.0)));
    sum.float(float.distance_to(&Point2D::new(black_box(0.0), 0.0)));
    let (x, y): (f32, f32) = black_box(float).into();
    sum.float(x + y);

    let int = IntPoint::from(black_box((-5, 12)));
    let (x, y): (i32, i32) = black_box(int).into();
    sum.add(x.wrapping_add(y) as u32);
    sum.float(int.to_f32().y);

    let stamped = TimestampedPoint::from(black_box((10.0, 20.0)));
    let later = TimestampedPoint::new(black_box(30.0), 5.0);
    let between = stamped.interpolate(&later, black_box(0.25));
    sum.float(between.timestamp);
    sum.float(between.value);

    sum.add(u32::from(validate_point(&float).is_ok()));
    sum.add(u32::from(validate_point(&int).is_ok()));
}

/// `DataBounds` constructors and methods.
fn bounds(sum: &mut Sum) {
    let new = |min: f32, max: f32| FloatBounds::new(black_box(min), max, min, black_box(max));
    sum.add(u32::from(new(1.0, -1.0).is_err()));
    if let (Ok(mut low), Ok(high)) = (new(0.13, 9.7), new(-250.0, 1234.0)) {
        let point = Point2D::new(black_box(12.0), -3.0);
        sum.add(u32::from(low.contains(&point)));
        low.expand_to_include(&point);
        sum.add(u32::from(low.contains(&point)));
        sum.float_bounds(low.merge(&high));
        sum.float_bounds(low.with_padding(black_box(10.0)));
        sum.float_bounds(low.nice_bounds());
        sum.float_bounds(high.nice_bounds());
    }
    if let Ok(mut ints) = IntBounds::new(black_box(0), 10, -10, black_box(10)) {
        let point = IntPoint::new(black_box(20), -20);
        sum.add(u32::from(ints.contains(&point)));
        ints.expand_to_include(&point);
        sum.int_bounds(ints.merge(&ints));
    }
}

/// `ChartLayout`, `Viewport` and `ComponentPositioning`.
fn layout(sum: &mut Sum) {
    let total = Rectangle::new(Point::zero(), black_box(Size::new(W, H)));
    for position in [
        LegendPosition::Top,
        LegendPosition::Right,
        LegendPosition::Bottom,
        LegendPosition::Left,
    ] {
        let layout = ChartLayout::new(total)
            .with_margins(Margins::all(black_box(2)))
            .with_title(black_box(6))
            .and_then(|l| l.with_legend(black_box(position), black_box(Size::new(10, 8))))
            .and_then(|l| l.with_x_axis(black_box(5)))
            .and_then(|l| l.with_y_axis(black_box(7)));
        if let Ok(layout) = layout {
            sum.add(u32::from(layout.validate().is_ok()));
            sum.area(layout.chart_area());
            sum.area(layout.total_area);
            for area in [
                layout.title_area,
                layout.legend_area,
                layout.x_axis_area,
                layout.y_axis_area,
            ]
            .into_iter()
            .flatten()
            {
                sum.area(area);
            }
        }
    }

    let data = Rectangle::new(Point::new(black_box(-10), 5), Size::new(100, 80));
    let view = Viewport::new(total)
        .with_zoom(black_box(1.5))
        .with_offset(black_box(Point::new(-4, 3)));
    let screen = view.transform_point(black_box(Point::new(20, 30)), data);
    sum.pixel(screen);
    sum.add(u32::from(view.is_point_visible(screen)));
    sum.area(view.visible_data_bounds(data));

    let size = black_box(Size::new(8, 6));
    let margin = black_box(1);
    sum.pixel(ComponentPositioning::center_in_container(size, total));
    sum.pixel(ComponentPositioning::align_top_left(total, margin));
    sum.pixel(ComponentPositioning::align_top_right(size, total, margin));
    sum.pixel(ComponentPositioning::align_bottom_left(size, total, margin));
    sum.pixel(ComponentPositioning::align_bottom_right(
        size, total, margin,
    ));
    let sizes = black_box([size, size, size]);
    for positions in [
        ComponentPositioning::distribute_horizontal(&sizes, total, margin),
        ComponentPositioning::distribute_vertical(&sizes, total, margin),
    ]
    .into_iter()
    .flatten()
    {
        for point in positions {
            sum.pixel(point);
        }
    }
}

/// Reads and marks a provider through the `TimeProvider` methods.
fn read_clock(sum: &mut Sum, clock: &mut impl TimeProvider) {
    sum.add(clock.current_time_ms());
    sum.long(clock.current_time_us());
    sum.add(clock.elapsed_ms());
    sum.long(clock.elapsed_us());
    sum.add(clock.last_time_ms());
    sum.long(clock.last_time_us());
}

/// The time providers available without `std`.
fn time(sum: &mut Sum) {
    // Start 5 ms before the millisecond counter wraps, then step across it.
    let start = black_box((u64::from(u32::MAX) - 5) * 1000);
    let mut manual = ManualTimeProvider::with_start_time(start);
    manual.advance_ms(black_box(10));
    read_clock(sum, &mut manual);
    manual.advance_us(black_box(2_500));
    manual.reset();
    read_clock(sum, &mut manual);
    manual.set_time_ms(black_box(40));
    read_clock(sum, &mut manual);
    manual.set_time_us(black_box(90_000));
    read_clock(sum, &mut manual);
    read_clock(sum, &mut ManualTimeProvider::new());
    read_clock(sum, &mut ManualTimeProvider::default());

    let now = Cell::new(start);
    let mut monotonic = MonotonicTimeProvider::new(|| now.get());
    now.set(now.get() + black_box(10_000));
    read_clock(sum, &mut monotonic);
    monotonic.reset();

    let ticks = Cell::new(black_box(1_000_u64));
    // The closure type given to `Self` is unused by `from_ticks`.
    let mut ticked =
        MonotonicTimeProvider::<fn() -> u64>::from_ticks(|| ticks.get(), black_box(32_768));
    ticks.set(ticks.get() + black_box(65_536));
    read_clock(sum, &mut ticked);
    ticked.reset();
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut sum = Sum(0);
    static_series(&mut sum);
    sliding_window(&mut sum);
    multi_series(&mut sum);
    points(&mut sum);
    bounds(&mut sum);
    layout(&mut sum);
    time(&mut sum);
    black_box(sum.0);
    loop {
        core::hint::spin_loop();
    }
}
