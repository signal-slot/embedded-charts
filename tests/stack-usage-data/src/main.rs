//! Stack-usage scenarios for the library's non-drawing paths: the ring
//! buffer, the sliding windows, streaming ingestion, aggregation and
//! downsampling, bounds, animation, interaction (hit testing, zoom/pan) and
//! the memory pools.
//!
//! The harness (stack painting, semihosting output, memory map) is the one of
//! `tests/stack-usage-charts`, copied rather than shared. Each scenario builds
//! its data on its own stack inside an `#[inline(never)]` function, runs the
//! path once and folds the results into an FNV-1a checksum (so LTO cannot
//! drop the work), and prints:
//!
//! ```text
//! <name> ok=<bool> stack=<bytes> check=<hex>
//! ```
//!
//! `scripts/stack_usage_data.sh` builds this, runs it and prints a table.
#![no_std]
#![no_main]
// Configs are built as `default()` plus field assignments on purpose: struct
// literals stop compiling once the config types are `#[non_exhaustive]`.
#![allow(clippy::field_reassign_with_default)]

use core::hint::black_box;
use core::mem::size_of;
use cortex_m_rt::{entry, exception};
use cortex_m_semihosting::{debug, hprintln};
use embedded_charts::animation::{
    ChartAnimator, EasingFunction, MultiStateAnimator, StreamingAnimator, TimeBasedProgress,
};
use embedded_charts::data::aggregation::{
    AggregationConfig, AggregationStrategy, DownsamplingConfig,
};
use embedded_charts::data::bounds::{calculate_bounds, calculate_multi_series_bounds, DataBounds};
use embedded_charts::data::ring_buffer::PointRingBuffer;
use embedded_charts::data::series::{MultiSeries, SlidingWindowSeries};
use embedded_charts::data::streaming::{
    PipelineConfig, SourceConfig, StreamingConfig, StreamingDataPipeline, StreamingDataSource,
    UnifiedStreamingBuffer,
};
use embedded_charts::data::{DataSeries, IntPoint, Point2D, StaticDataSeries};
use embedded_charts::interaction::{find_nearest_point, DataViewport};
use embedded_charts::memory::pool::{MemoryPool, MemoryPoolManager};
use embedded_charts::memory::ManagedSlidingWindow;
use embedded_charts::time::ManualTimeProvider;
use embedded_graphics::{
    geometry::{Point, Size},
    primitives::Rectangle,
};

const PAINT: u32 = 0xA5A5_A5A5;

/// Capacity of every series, window and buffer: 256 is the capacity the
/// library uses and documents for `StaticDataSeries` (`data_points!`, the
/// `Interpolatable` impl for series) and the largest one it names.
const N: usize = 256;
/// Points pushed into the ring buffer and the windows: 1.5 x capacity, so
/// they wrap.
const PUSHES: u32 = (N + N / 2) as u32;
/// Output size of the aggregation and downsampling scenarios.
const TARGET: usize = 64;

type Series = StaticDataSeries<Point2D, N>;
type Pipeline = StreamingDataPipeline<Point2D, N>;
/// Capacity of the streaming-pipeline candidates: at 256 the pipeline is
/// 27 KB by size alone (the `pipeline` row), so these use a small N.
const SN: usize = 16;
type SmallPipeline = StreamingDataPipeline<Point2D, SN>;
type PoolManager = MemoryPoolManager<16, 8, 4, 2>;

#[exception]
unsafe fn HardFault(ef: &cortex_m_rt::ExceptionFrame) -> ! {
    hprintln!("HARDFAULT pc={:08x} lr={:08x}", ef.pc(), ef.lr());
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::nop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    hprintln!("PANIC");
    debug::exit(debug::EXIT_FAILURE);
    loop {
        cortex_m::asm::nop();
    }
}

extern "C" {
    /// End of .data/.bss: the lowest address the stack may grow down to.
    static mut __sheap: u32;
}

/// Fills the free stack below the current stack pointer with a pattern.
#[inline(never)]
fn paint_stack() {
    // No exception may push a frame into the region while it is painted.
    cortex_m::interrupt::free(|_| {
        let low = core::ptr::addr_of_mut!(__sheap);
        // Leave a margin for this function's own frame.
        let high = (cortex_m::register::msp::read() - 128) as *mut u32;
        let mut p = low;
        while p < high {
            // SAFETY: [__sheap, MSP - 128) is unused stack space on this
            // single-stack, heap-less firmware, and interrupts are off.
            unsafe {
                p.write_volatile(PAINT);
                p = p.add(1);
            }
        }
    });
}

/// Bytes of stack used below `top` since the last `paint_stack`.
#[inline(never)]
fn stack_used(top: u32) -> u32 {
    let mut p = core::ptr::addr_of!(__sheap);
    // SAFETY: reads inside the stack region painted by `paint_stack`.
    unsafe {
        while (p as u32) < top && p.read_volatile() == PAINT {
            p = p.add(1);
        }
    }
    top.saturating_sub(p as u32)
}

/// FNV-1a over the words a scenario produces, so its results are used.
struct Check(u32);

impl Check {
    fn u32(&mut self, v: u32) {
        for b in v.to_le_bytes() {
            self.0 = (self.0 ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }

    fn usize(&mut self, v: usize) {
        self.u32(v as u32);
    }

    fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }

    fn point(&mut self, p: Point2D) {
        self.f32(p.x);
        self.f32(p.y);
    }

    fn bounds(&mut self, b: &DataBounds<f32, f32>) {
        self.f32(b.min_x);
        self.f32(b.max_x);
        self.f32(b.min_y);
        self.f32(b.max_y);
    }

    fn screen(&mut self, p: Point) {
        self.u32(p.x as u32);
        self.u32(p.y as u32);
    }
}

fn measure(name: &str, run: impl FnOnce(&mut Check) -> bool) {
    let mut check = Check(0x811C_9DC5);
    paint_stack();
    let top = cortex_m::register::msp::read();
    let ok = run(black_box(&mut check));
    let stack = stack_used(top);
    hprintln!("{} ok={} stack={} check={:08x}", name, ok, stack, check.0);
}

/// Point `i` of a wavy ramp (the data of the chart harness).
fn wave(i: u32) -> Point2D {
    let x = i as f32;
    let y = ((i * 7) % 23) as f32 + x * 0.5;
    Point2D::new(x, y)
}

/// Fills `n` points of the ramp.
fn fill(data: &mut Series, n: u32) -> bool {
    let mut ok = true;
    for i in 0..n {
        ok &= data.push(black_box(wave(i))).is_ok();
    }
    ok
}

// --- Ring buffer ------------------------------------------------------------

#[inline(never)]
fn ring_push(c: &mut Check) -> bool {
    let mut ring = PointRingBuffer::<N>::new();
    let mut ok = true;
    for i in 0..PUSHES {
        ok &= ring.push_point(black_box(wave(i))).is_ok();
    }
    for p in ring.iter_chronological() {
        c.point(*p);
    }
    match ring.bounds() {
        Some(b) => c.bounds(&b),
        None => ok = false,
    }
    match ring.moving_average(black_box(16)) {
        Some(p) => c.point(p),
        None => ok = false,
    }
    match ring.rate_of_change() {
        Some(r) => c.f32(r),
        None => ok = false,
    }
    ok && ring.len() == N
}

#[inline(never)]
fn ring_downsample(c: &mut Check) -> bool {
    let mut ring = PointRingBuffer::<N>::new();
    let mut ok = true;
    for i in 0..PUSHES {
        ok &= ring.push_point(black_box(wave(i))).is_ok();
    }
    let mut down = heapless::Vec::<Point2D, N>::new();
    ring.downsample_into(black_box(4), &mut down);
    for p in down.iter() {
        c.point(*p);
    }
    ok && down.len() == N / 4
}

// --- Sliding windows --------------------------------------------------------

#[inline(never)]
fn sliding_window(c: &mut Check) -> bool {
    let mut window = SlidingWindowSeries::<Point2D, N>::new();
    for i in 0..PUSHES {
        window.push(black_box(wave(i)));
    }
    for p in window.iter_chronological() {
        c.point(p);
    }
    for i in [0, N / 2, N - 1] {
        match DataSeries::get(&window, black_box(i)) {
            Some(p) => c.point(p),
            None => return false,
        }
    }
    window.is_full() && window.current_len() == N
}

/// The `DataSeries::iter` of the sliding window, which collects the window
/// into a `heapless::Vec` (the inherent `iter` borrows instead).
#[inline(never)]
fn sliding_series_iter(c: &mut Check) -> bool {
    let mut window = SlidingWindowSeries::<Point2D, N>::new();
    for i in 0..PUSHES {
        window.push(black_box(wave(i)));
    }
    let mut n = 0;
    for p in DataSeries::iter(&window) {
        c.point(p);
        n += 1;
    }
    n == N
}

#[inline(never)]
fn managed_window(c: &mut Check) -> bool {
    let mut window = ManagedSlidingWindow::<Point2D, N>::new();
    for i in 0..PUSHES {
        window.push(black_box(wave(i)));
    }
    let mut n = 0;
    for p in window.iter() {
        c.point(p);
        n += 1;
    }
    c.usize(window.memory_stats().used);
    n == N && window.is_full()
}

// --- Streaming --------------------------------------------------------------

#[inline(never)]
fn stream_buffer(c: &mut Check) -> bool {
    // The default config refuses points above 80 % fill; let it wrap.
    let mut config = StreamingConfig::default();
    config.buffer_capacity = N;
    config.memory_threshold = 101.0;
    let mut buffer = UnifiedStreamingBuffer::<N>::with_config(config);
    let mut ok = true;
    for i in 0..PUSHES {
        ok &= buffer
            .push_with_timestamp(black_box(wave(i)), i * 10)
            .is_ok();
    }
    for p in buffer.data() {
        c.point(p);
    }
    match buffer.bounds() {
        Some(b) => c.bounds(&b),
        None => ok = false,
    }
    c.u32(buffer.metrics().total_points as u32);
    ok && buffer.len() == N
}

#[inline(never)]
fn stream_source(c: &mut Check) -> bool {
    // Default source config: its buffer stops taking points at 80 % fill
    // (BufferFull), which is part of the path measured.
    let mut source = StreamingDataSource::<N>::new(1);
    let mut accepted = 0u32;
    for i in 0..PUSHES {
        if source.update(black_box(wave(i))).is_ok() {
            accepted += 1;
        }
    }
    // Rejected: not finite.
    let rejected = source.update(Point2D::new(f32::NAN, 0.0)).is_err();
    let mut n = 0;
    for p in source.data() {
        c.point(p);
        n += 1;
    }
    c.u32(accepted);
    c.u32(source.metrics().total_points as u32);
    rejected && accepted > 0 && n == accepted
}

#[inline(never)]
fn pipeline(c: &mut Check) -> bool {
    let mut pipeline = Pipeline::new(black_box(30));
    let mut ok = true;
    // Dirty the pipeline, then re-initialise it in place (no 18 KB temporary).
    ok &= pipeline.add_source_with(9, SourceConfig::default()).is_ok();
    pipeline.reset_with_config(PipelineConfig::default());
    for id in 0..2u32 {
        match pipeline.add_source_with(black_box(99), SourceConfig::default()) {
            Ok(index) => match black_box(&mut pipeline).source_mut(index) {
                Some(source) => {
                    // Reuse the slot: reset it in place to the source wanted.
                    source.reset_with_config(id, SourceConfig::default());
                    for i in 0..64 {
                        ok &= source.update(black_box(wave(i + id))).is_ok();
                    }
                }
                None => ok = false,
            },
            Err(_) => ok = false,
        }
    }
    for _ in 0..4 {
        ok &= pipeline.update(black_box(33)).is_ok();
    }
    for p in pipeline.current_data() {
        c.point(p);
    }
    c.usize(pipeline.source_count());
    c.u32(pipeline.metrics().avg_pipeline_latency_us);
    ok && pipeline.source_count() == 2
}

// --- Aggregation and downsampling ------------------------------------------

/// `aggregate::<N>` of a full 256-point series down to 64 points.
#[inline(never)]
fn aggregate(c: &mut Check, strategy: AggregationStrategy) -> bool {
    let mut data = Series::new();
    let mut ok = fill(&mut data, N as u32);
    let mut config = AggregationConfig::default();
    config.strategy = strategy;
    config.target_points = TARGET;
    let mut out = Series::new();
    match data.aggregate_into::<N>(black_box(&config), &mut out) {
        Ok(()) => {
            for p in out.iter() {
                c.point(p);
            }
            ok &= out.len() > 2 && out.len() <= TARGET + 2;
        }
        Err(_) => ok = false,
    }
    ok
}

#[inline(never)]
fn downsample_lttb(c: &mut Check) -> bool {
    let mut data = Series::new();
    let mut ok = fill(&mut data, N as u32);
    let mut config = DownsamplingConfig::default();
    config.max_points = TARGET;
    let mut out = Series::new();
    match data.downsample_lttb_into::<N>(black_box(&config), &mut out) {
        Ok(()) => {
            for p in out.iter() {
                c.point(p);
            }
            ok &= out.len() == TARGET;
        }
        Err(_) => ok = false,
    }
    ok
}

#[inline(never)]
fn downsample_uniform(c: &mut Check) -> bool {
    let mut data = Series::new();
    let mut ok = fill(&mut data, N as u32);
    let mut config = DownsamplingConfig::default();
    config.max_points = TARGET;
    let mut out = Series::new();
    match data.downsample_uniform_into::<N>(black_box(&config), &mut out) {
        Ok(()) => {
            for p in out.iter() {
                c.point(p);
            }
            ok &= out.len() == TARGET;
        }
        Err(_) => ok = false,
    }
    ok
}

/// `RingBuffer::downsample_iter`: every 4th point, never materialised.
#[inline(never)]
fn downsample_iter(c: &mut Check) -> bool {
    let mut ring = PointRingBuffer::<N>::new();
    let mut ok = true;
    for i in 0..PUSHES {
        ok &= ring.push_point(black_box(wave(i))).is_ok();
    }
    let mut n = 0;
    for p in ring.downsample_iter(black_box(4)) {
        c.point(p);
        n += 1;
    }
    ok && n == N / 4
}

// --- Bounds -----------------------------------------------------------------

#[inline(never)]
fn bounds256(c: &mut Check) -> bool {
    let mut data = Series::new();
    let ok = fill(&mut data, N as u32);
    let all = match calculate_bounds(black_box(&data).iter()) {
        Ok(b) => b,
        Err(_) => return false,
    };
    let own = match data.bounds() {
        Ok(b) => b,
        Err(_) => return false,
    };
    let (low, high) = data.as_slice().split_at(N / 2);
    let multi = match calculate_multi_series_bounds(
        [low.iter().copied(), high.iter().copied()].into_iter(),
    ) {
        Ok(b) => b,
        Err(_) => return false,
    };
    let half = match calculate_bounds(high.iter().copied()) {
        Ok(b) => b,
        Err(_) => return false,
    };
    let merged = half.merge(&own);
    let padded = merged.with_padding(black_box(10.0));
    let nice = padded.nice_bounds();
    let mut grown = half;
    grown.expand_to_include(&Point2D::new(-1.0, -1.0));
    for b in [&all, &own, &multi, &merged, &padded, &nice, &grown] {
        c.bounds(b);
    }
    ok && all == own && multi == all && merged == all && nice.contains(&wave(3))
}

// --- Animation --------------------------------------------------------------

fn ramp_vec(scale: f32) -> heapless::Vec<f32, N> {
    let mut v = heapless::Vec::new();
    for i in 0..N {
        let _ = v.push(black_box(i as f32 * scale));
    }
    v
}

/// `ChartAnimator<heapless::Vec<f32, 256>>::value_at`, which clones both
/// states and returns the result by value.
#[inline(never)]
fn anim_vec(c: &mut Check) -> bool {
    let animator = ChartAnimator::new(ramp_vec(1.0), ramp_vec(3.0), EasingFunction::EaseInOut);
    match animator.value_at(black_box(40)) {
        Some(v) => {
            for x in v.iter() {
                c.f32(*x);
            }
            v.len() == N
        }
        None => false,
    }
}

/// The in-place `value_into` of the same animator.
#[inline(never)]
fn anim_vec_into(c: &mut Check) -> bool {
    let animator = ChartAnimator::new(ramp_vec(1.0), ramp_vec(3.0), EasingFunction::EaseInOut);
    let mut out = heapless::Vec::<f32, N>::new();
    let ok = animator.value_into(black_box(40), &mut out);
    for x in out.iter() {
        c.f32(*x);
    }
    ok && out.len() == N
}

fn ramp_series(scale: f32) -> Series {
    let mut s = Series::new();
    for i in 0..N as u32 {
        let p = wave(i);
        let _ = s.push(black_box(Point2D::new(p.x, p.y * scale)));
    }
    s
}

/// `ChartAnimator<StaticDataSeries<Point2D, 256>>::value_at`.
#[inline(never)]
fn anim_series(c: &mut Check) -> bool {
    let animator = ChartAnimator::new(ramp_series(1.0), ramp_series(2.0), EasingFunction::EaseIn);
    match animator.value_at(black_box(60)) {
        Some(s) => {
            for p in s.iter() {
                c.point(p);
            }
            s.len() == N
        }
        None => false,
    }
}

/// The in-place `value_into` of the same animator.
#[inline(never)]
fn anim_series_into(c: &mut Check) -> bool {
    let animator = ChartAnimator::new(ramp_series(1.0), ramp_series(2.0), EasingFunction::EaseIn);
    let mut out = Series::new();
    let ok = animator.value_into(black_box(60), &mut out);
    for p in out.iter() {
        c.point(p);
    }
    ok && out.len() == N
}

/// The scalar and point `Interpolatable` types through `ChartAnimator`, and
/// `MultiStateAnimator` keyframes of `Point2D`.
#[inline(never)]
fn anim_keyframes(c: &mut Check) -> bool {
    let mut ok = true;
    let f = ChartAnimator::new(0.0f32, 10.0, EasingFunction::Linear);
    let i = ChartAnimator::new(0i32, 100, EasingFunction::EaseOut);
    let p = ChartAnimator::new(
        IntPoint::new(0, 0),
        IntPoint::new(64, 32),
        EasingFunction::EaseInOut,
    );
    for progress in [0u8, 25, 50, 75, 100] {
        let progress = black_box(progress);
        match (
            f.value_at(progress),
            i.value_at(progress),
            p.value_at(progress),
        ) {
            (Some(a), Some(b), Some(q)) => {
                c.f32(a);
                c.u32(b as u32);
                c.u32(q.x as u32);
                c.u32(q.y as u32);
            }
            _ => ok = false,
        }
    }
    let mut keyframes = MultiStateAnimator::<Point2D, 8>::new();
    let easings = [
        EasingFunction::Linear,
        EasingFunction::EaseIn,
        EasingFunction::EaseOut,
        EasingFunction::EaseInOut,
    ];
    for k in 0..8u32 {
        ok &= keyframes
            .add_keyframe(
                (k * 14) as u8,
                black_box(wave(k)),
                easings[k as usize % easings.len()],
            )
            .is_ok();
    }
    let mut out = Point2D::new(0.0, 0.0);
    for progress in (0..=100u8).step_by(5) {
        match keyframes.value_at(black_box(progress)) {
            Some(v) => c.point(v),
            None => ok = false,
        }
        ok &= keyframes.value_into(black_box(progress), &mut out);
        c.point(out);
    }
    ok && keyframes.keyframe_count() == 8
}

/// `StreamingAnimator` (fixed 100-point window) and `TimeBasedProgress`.
#[inline(never)]
fn anim_stream(c: &mut Check) -> bool {
    let mut ok = true;
    let mut animator = StreamingAnimator::<Point2D>::new();
    for i in 0..150 {
        animator.push_data(black_box(wave(i)));
        animator.set_interpolation_progress(black_box((i % 101) as u8));
        ok &= animator.update_with_delta(black_box(16)).is_ok();
    }
    let mut n = 0;
    for p in animator.current_data() {
        c.point(p);
        n += 1;
    }
    let mut time = ManualTimeProvider::new();
    let mut once = TimeBasedProgress::new(black_box(500));
    let looping = TimeBasedProgress::new_looping(black_box(300));
    for _ in 0..12 {
        c.u32(u32::from(once.progress_from_time(&time)));
        c.u32(u32::from(looping.progress_from_elapsed(black_box(470))));
        time.advance_ms(black_box(50));
    }
    ok &= once.is_complete(&time);
    ok && n == animator.capacity() && animator.len() == n
}

// --- Interaction ------------------------------------------------------------

fn screen() -> Rectangle {
    Rectangle::new(Point::new(8, 4), Size::new(112, 52))
}

/// `find_nearest_point` over a 256-point `StaticDataSeries`, full view and
/// zoomed.
#[inline(never)]
fn hit_test(c: &mut Check) -> bool {
    let mut data = Series::new();
    let mut ok = fill(&mut data, N as u32);
    let bounds = match data.bounds() {
        Ok(b) => b,
        Err(_) => return false,
    };
    let mut viewport = DataViewport::new(bounds);
    let mut hits = 0;
    for round in 0..2 {
        for k in 0..8 {
            let at = Point::new(8 + k * 14, 4 + (k * 7) % 52);
            if let Some(hit) = find_nearest_point(black_box(&data), &viewport, screen(), at, 6) {
                c.usize(hit.point_index);
                c.point(hit.point);
                c.screen(hit.screen_point);
                c.u32(hit.distance_sq);
                hits += 1;
            }
        }
        if round == 0 {
            viewport.zoom(4.0, Point2D::new(128.0, 70.0));
        }
    }
    ok &= hits > 0;
    ok
}

/// `DataViewport` zoom, pan and the data/screen mappings.
#[inline(never)]
fn zoom_pan(c: &mut Check) -> bool {
    let full = match DataBounds::new(0.0f32, 255.0, -10.0, 140.0) {
        Ok(b) => b,
        Err(_) => return false,
    };
    let mut viewport = DataViewport::new(black_box(full)).with_zoom_limits(1.0, 50.0);
    let s = screen();
    viewport.zoom(black_box(2.0), Point2D::new(100.0, 50.0));
    viewport.zoom_at_screen(black_box(1.5), Point::new(40, 20), s);
    viewport.pan(black_box(12.5), black_box(-3.0));
    viewport.pan_screen(black_box(-9), black_box(4), s);
    c.bounds(&viewport.visible());
    c.f32(viewport.zoom_level());
    for i in 0..16u32 {
        let p = wave(i * 16);
        let on_screen = viewport.data_to_screen(p, s);
        c.screen(on_screen);
        c.point(viewport.screen_to_data(on_screen, s));
        c.u32(u32::from(viewport.contains(p)));
    }
    viewport.zoom(black_box(1000.0), Point2D::new(10.0, 10.0));
    let max_zoom = viewport.zoom_level();
    c.f32(max_zoom);
    viewport.reset();
    c.bounds(&viewport.visible());
    viewport.visible() == viewport.full_bounds() && max_zoom <= 50.0
}

// --- Memory pools -----------------------------------------------------------

#[inline(never)]
fn pool(c: &mut Check) -> bool {
    let mut pool = MemoryPool::<64, 32>::new();
    let mut ok = true;
    for _ in 0..32 {
        ok &= pool.allocate().is_some();
    }
    ok &= pool.allocate().is_none();
    for i in (0..32).step_by(2) {
        ok &= pool.deallocate(black_box(i));
    }
    let stats = pool.stats();
    c.usize(stats.allocated);
    c.usize(stats.failed_allocations);
    c.f32(pool.fragmentation_percent());
    pool.reset();
    ok && stats.allocated == 16 && pool.available_count() == 32
}

#[inline(never)]
fn pool_manager(c: &mut Check) -> bool {
    let mut manager = PoolManager::new();
    manager.set_fragmentation_threshold(black_box(25.0));
    let mut ok = true;
    let mut handles = heapless::Vec::<_, 16>::new();
    for size in [8usize, 12, 40, 64, 100, 200, 900, 1000, 16, 60, 250] {
        if let Some(h) = manager.allocate(black_box(size)) {
            let _ = handles.push(h);
        }
    }
    ok &= manager.allocate(black_box(2000)).is_none();
    for h in handles.iter().step_by(2) {
        ok &= manager.deallocate(*h);
    }
    for s in manager.all_stats() {
        c.usize(s.allocated);
        c.usize(s.failed_allocations);
        c.f32(s.fragmentation_percent);
    }
    let usage = manager.total_memory_usage();
    c.usize(usage.total_allocated);
    c.f32(usage.utilization_percent);
    c.u32(u32::from(manager.is_fragmentation_critical()));
    c.usize(manager.defragment());
    manager.reset_all();
    // All eleven fit: 3 small (of 16), 3 medium (of 8), 3 large (of 4), 2 XL
    // (of 2).
    ok && handles.len() == 11 && manager.total_memory_usage().total_allocated == 0
}

// --- Per-candidate scenarios (plan #522, step 3 'before' numbers) -----------

/// `StreamingDataSource::<16>::new`, built by value and passed through
/// `black_box` as an application does when it hands it on.
#[inline(never)]
fn stream_new16(c: &mut Check) -> bool {
    let source = black_box(StreamingDataSource::<SN>::new(black_box(7)));
    let n = source.data().count();
    c.usize(n);
    n == 0
}

/// `StreamingDataPipeline::<Point2D, 16>::add_source`: one source built on
/// the stack and moved in by value (the peak includes building it). The
/// points are read back out of the pipeline's own source and folded into the
/// check, so the whole pipeline is live and cannot be dropped.
#[inline(never)]
fn pipeline_add16(c: &mut Check) -> bool {
    let mut pipeline = SmallPipeline::new(black_box(30));
    let mut ok = true;
    let mut source = StreamingDataSource::<SN>::new(black_box(1));
    for i in 0..8 {
        ok &= source.update(black_box(wave(i))).is_ok();
    }
    ok &= pipeline.add_source(black_box(source)).is_ok();
    ok &= pipeline.update(black_box(33)).is_ok();
    let mut n = 0;
    if let Some(s) = black_box(&mut pipeline).source_mut(0) {
        for p in s.data() {
            c.point(p);
            n += 1;
        }
    }
    for p in pipeline.current_data() {
        c.point(p);
    }
    c.usize(pipeline.source_count());
    ok && pipeline.source_count() == 1 && n == 8
}

/// The in-place twin: `add_source_with` builds the source inside the
/// pipeline, `source_mut` feeds it and reads it back.
#[inline(never)]
fn pipeline_add_with16(c: &mut Check) -> bool {
    let mut pipeline = SmallPipeline::new(black_box(30));
    let mut ok = pipeline
        .add_source_with(black_box(1), SourceConfig::default())
        .is_ok();
    let mut n = 0;
    match black_box(&mut pipeline).source_mut(0) {
        Some(s) => {
            for i in 0..8 {
                ok &= s.update(black_box(wave(i))).is_ok();
            }
            for p in s.data() {
                c.point(p);
                n += 1;
            }
        }
        None => ok = false,
    }
    ok &= pipeline.update(black_box(33)).is_ok();
    for p in pipeline.current_data() {
        c.point(p);
    }
    c.usize(pipeline.source_count());
    ok && pipeline.source_count() == 1 && n == 8
}

/// `ManagedSlidingWindow::clear` on a full window (the peak includes the
/// window itself).
#[inline(never)]
fn managed_clear(c: &mut Check) -> bool {
    let mut window = ManagedSlidingWindow::<Point2D, N>::new();
    for i in 0..PUSHES {
        window.push(black_box(wave(i)));
    }
    let full = window.is_full();
    black_box(&mut window).clear();
    c.usize(window.memory_stats().used);
    c.usize(window.iter().count());
    full && !window.is_full() && window.iter().next().is_none()
}

/// `StaticDataSeries<IntPoint, 256>::sort_by_x` on a series filled in
/// descending X order (merge sort path, length > 16).
#[inline(never)]
fn sort_by_x256(c: &mut Check) -> bool {
    let mut data = StaticDataSeries::<IntPoint, N>::new();
    let mut ok = true;
    for i in 0..N as i32 {
        let x = black_box((N as i32 - 1 - i) * 3);
        ok &= data.push(IntPoint::new(x, (i * 5) % 31)).is_ok();
    }
    black_box(&mut data).sort_by_x();
    let mut prev = i32::MIN;
    for p in data.iter() {
        ok &= p.x >= prev;
        prev = p.x;
        c.u32(p.x as u32);
        c.u32(p.y as u32);
    }
    ok && data.len() == N
}

/// `MultiSeries<Point2D, 4, 256>::push_series`: three 64-point series
/// filled in place (no series is built on the stack and moved in).
#[inline(never)]
fn multi_add_series(c: &mut Check) -> bool {
    let mut multi = MultiSeries::<Point2D, 4, N>::new();
    let mut ok = true;
    for k in 0..3u32 {
        match multi.push_series("") {
            Ok(s) => ok &= fill(s, 64 + k),
            Err(_) => ok = false,
        }
        c.usize(multi.series_count() - 1);
    }
    for i in 0..3 {
        match multi.get_series(i) {
            Some(s) => c.usize(s.len()),
            None => ok = false,
        }
    }
    ok
}

/// `MultiStateAnimator<StaticDataSeries<Point2D, 256>, 3>::value_at`
/// between series keyframes (clones both states, returns by value).
#[inline(never)]
fn multistate_series(c: &mut Check) -> bool {
    let mut keyframes = MultiStateAnimator::<Series, 3>::new();
    let mut ok = true;
    for (k, scale) in [(0u8, 1.0f32), (50, 2.0), (100, 3.0)] {
        ok &= keyframes
            .add_keyframe(k, ramp_series(black_box(scale)), EasingFunction::Linear)
            .is_ok();
    }
    match keyframes.value_at(black_box(25)) {
        Some(v) => {
            for p in v.iter() {
                c.point(p);
            }
            ok &= v.len() == N;
        }
        None => ok = false,
    }
    ok
}

/// The in-place `value_into` of the same animator, into a caller-owned
/// series.
#[inline(never)]
fn multistate_series_into(c: &mut Check) -> bool {
    let mut keyframes = MultiStateAnimator::<Series, 3>::new();
    let mut ok = true;
    for (k, scale) in [(0u8, 1.0f32), (50, 2.0), (100, 3.0)] {
        ok &= keyframes
            .add_keyframe(k, ramp_series(black_box(scale)), EasingFunction::Linear)
            .is_ok();
    }
    let mut out = Series::new();
    ok &= keyframes.value_into(black_box(25), &mut out);
    for p in out.iter() {
        c.point(p);
    }
    ok && out.len() == N
}

#[entry]
fn main() -> ! {
    hprintln!("embedded-charts stack usage (data paths) on QEMU mps2-an505");
    hprintln!(
        "sizes series256={} ring256={} slidingwindow256={} managedwindow256={} streambuffer256={} streamsource256={} pipeline256={} streamanimator={} vecanimator256={} seriesanimator256={} keyframes8={} viewport={} poolmanager={} streamsource16={} pipeline16={} intseries256={} multiseries4x256={} multistateseries3={} chartanimatorf32={}",
        size_of::<Series>(),
        size_of::<PointRingBuffer<N>>(),
        size_of::<SlidingWindowSeries<Point2D, N>>(),
        size_of::<ManagedSlidingWindow<Point2D, N>>(),
        size_of::<UnifiedStreamingBuffer<N>>(),
        size_of::<StreamingDataSource<N>>(),
        size_of::<Pipeline>(),
        size_of::<StreamingAnimator<Point2D>>(),
        size_of::<ChartAnimator<heapless::Vec<f32, N>>>(),
        size_of::<ChartAnimator<Series>>(),
        size_of::<MultiStateAnimator<Point2D, 8>>(),
        size_of::<DataViewport>(),
        size_of::<PoolManager>(),
        size_of::<StreamingDataSource<SN>>(),
        size_of::<SmallPipeline>(),
        size_of::<StaticDataSeries<IntPoint, N>>(),
        size_of::<MultiSeries<Point2D, 4, N>>(),
        size_of::<MultiStateAnimator<Series, 3>>(),
        size_of::<ChartAnimator<f32>>(),
    );

    measure("ringpush", ring_push);
    measure("ringdownsample", ring_downsample);
    measure("slidingwindow", sliding_window);
    measure("slidingseriesiter", sliding_series_iter);
    measure("managedwindow", managed_window);
    measure("streambuffer", stream_buffer);
    measure("streamsource", stream_source);
    measure("pipeline", pipeline);
    measure("aggmean", |c| {
        aggregate(c, black_box(AggregationStrategy::Mean))
    });
    measure("aggmedian", |c| {
        aggregate(c, black_box(AggregationStrategy::Median))
    });
    measure("aggminmax", |c| {
        aggregate(c, black_box(AggregationStrategy::MinMax))
    });
    measure("aggfirst", |c| {
        aggregate(c, black_box(AggregationStrategy::First))
    });
    measure("agglast", |c| {
        aggregate(c, black_box(AggregationStrategy::Last))
    });
    measure("aggmax", |c| {
        aggregate(c, black_box(AggregationStrategy::Max))
    });
    measure("aggmin", |c| {
        aggregate(c, black_box(AggregationStrategy::Min))
    });
    measure("downsampleiter", downsample_iter);
    measure("lttb", downsample_lttb);
    measure("uniform", downsample_uniform);
    measure("bounds256", bounds256);
    measure("animvec", anim_vec);
    measure("animvecinto", anim_vec_into);
    measure("animseries", anim_series);
    measure("animseriesinto", anim_series_into);
    measure("animkeyframes", anim_keyframes);
    measure("animstream", anim_stream);
    measure("hittest256", hit_test);
    measure("zoompan", zoom_pan);
    measure("pool", pool);
    measure("poolmanager", pool_manager);
    measure("streamnew16", stream_new16);
    measure("pipelineadd16", pipeline_add16);
    measure("pipelineaddwith16", pipeline_add_with16);
    measure("managedclear", managed_clear);
    measure("sortbyx256", sort_by_x256);
    measure("multiaddseries", multi_add_series);
    measure("multistateseries", multistate_series);
    measure("multistateseriesinto", multistate_series_into);

    hprintln!("DONE");
    debug::exit(debug::EXIT_SUCCESS);
    loop {
        cortex_m::asm::nop();
    }
}
