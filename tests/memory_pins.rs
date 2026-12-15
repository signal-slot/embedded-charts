//! Exact-behaviour pins for `memory.rs` and `memory/pool.rs`.
//!
//! These guard later stack-use cuts (e.g. the `[None; N]` temporary in
//! `ManagedSlidingWindow::clear`). Complements `memory_comprehensive.rs`;
//! it pins exact values and orders rather than broad coverage.

use embedded_charts::data::point::Point2D;
use embedded_charts::error::DataError;
use embedded_charts::memory::pool::MemoryPool;
use embedded_charts::memory::{
    ChartMemoryManager, FixedCapacityCollections, LabelStorage, ManagedSlidingWindow,
    MemoryPoolManager, MemoryStats, PoolSize,
};

fn frag(fragmented: usize, count: usize) -> f32 {
    (fragmented as f32 / count as f32) * 100.0
}

#[test]
fn collections_start_empty_with_exact_capacity() {
    let v: heapless::Vec<Point2D, 7> = FixedCapacityCollections::data_vec();
    assert_eq!((v.len(), v.capacity()), (0, 7));
    let s: heapless::Vec<heapless::String<9>, 3> = FixedCapacityCollections::string_vec();
    assert_eq!((s.len(), s.capacity()), (0, 3));
    let c: heapless::Vec<u16, 5> = FixedCapacityCollections::color_vec();
    assert_eq!((c.len(), c.capacity()), (0, 5));
}

#[test]
fn memory_stats_exact_fields() {
    let mut s = MemoryStats::new(100);
    assert_eq!(
        (s.total_allocated, s.used, s.available, s.peak_usage),
        (100, 0, 100, 0)
    );
    s.update_usage(40);
    assert_eq!((s.used, s.available, s.peak_usage), (40, 60, 40));
    s.update_usage(10);
    assert_eq!((s.used, s.available, s.peak_usage), (10, 90, 40));
    // Over-use saturates available at zero and raises the peak.
    s.update_usage(150);
    assert_eq!((s.used, s.available, s.peak_usage), (150, 0, 150));
    assert_eq!(s.utilization_percent(), 150.0);
    // Zero total: utilization is 0 and never above a threshold >= 0.
    let z = MemoryStats::new(0);
    assert_eq!(z.utilization_percent(), 0.0);
    assert!(!z.is_above_threshold(0.0));
    // Threshold comparison is strict.
    let mut h = MemoryStats::new(200);
    h.update_usage(100);
    assert_eq!(h.utilization_percent(), 50.0);
    assert!(!h.is_above_threshold(50.0));
    assert!(h.is_above_threshold(49.9));
    assert_eq!(h, h);
}

#[test]
fn chart_memory_manager_exact() {
    let mut m = ChartMemoryManager::<1000>::new();
    assert_eq!(*m.stats(), MemoryStats::new(1000));
    assert_eq!(m.high_water_mark(), 0);
    m.update_usage(300);
    m.update_usage(800);
    m.update_usage(100);
    assert_eq!(m.stats().used, 100);
    assert_eq!(m.stats().available, 900);
    assert_eq!(m.stats().peak_usage, 800);
    assert_eq!(m.high_water_mark(), 800);
    assert!(!m.is_memory_critical(10.0));
    assert!(m.is_memory_critical(9.9));
    m.reset_stats();
    assert_eq!(*m.stats(), MemoryStats::new(1000));
    assert_eq!(m.high_water_mark(), 0);
}

#[test]
fn sliding_window_fill_wrap_order_and_stats() {
    let sz = core::mem::size_of::<u32>();
    let mut w = ManagedSlidingWindow::<u32, 3>::new();
    assert!(w.is_empty() && !w.is_full());
    assert_eq!(*w.memory_stats(), MemoryStats::new(3 * sz));
    w.push(1);
    w.push(2);
    assert_eq!(w.len(), 2);
    assert!(!w.is_full());
    assert_eq!(w.iter().collect::<Vec<_>>(), [1, 2]);
    assert_eq!(w.memory_stats().used, 2 * sz);
    w.push(3);
    assert!(w.is_full());
    assert_eq!(w.iter().collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(w.memory_stats().used, 3 * sz);
    // Wrap-around: oldest overwritten, order stays oldest -> newest.
    w.push(4);
    assert_eq!(w.iter().collect::<Vec<_>>(), [2, 3, 4]);
    w.push(5);
    w.push(6);
    w.push(7);
    assert_eq!(w.iter().collect::<Vec<_>>(), [5, 6, 7]);
    assert_eq!(w.len(), 3);
    let st = *w.memory_stats();
    assert_eq!((st.used, st.available, st.peak_usage), (3 * sz, 0, 3 * sz));
}

#[test]
fn sliding_window_clear_resets_but_keeps_peak() {
    let sz = core::mem::size_of::<u16>();
    let mut w = ManagedSlidingWindow::<u16, 4>::new();
    for i in 0..6 {
        w.push(i);
    }
    assert_eq!(w.iter().collect::<Vec<_>>(), [2, 3, 4, 5]);
    w.clear();
    assert!(w.is_empty() && !w.is_full());
    assert_eq!(w.len(), 0);
    assert_eq!(w.iter().count(), 0);
    let st = *w.memory_stats();
    assert_eq!((st.total_allocated, st.used), (4 * sz, 0));
    assert_eq!((st.available, st.peak_usage), (4 * sz, 4 * sz));
    // Refill from scratch: order restarts from slot 0.
    w.push(10);
    w.push(11);
    assert_eq!(w.iter().collect::<Vec<_>>(), [10, 11]);
    for v in 12..16 {
        w.push(v);
    }
    assert_eq!(w.iter().collect::<Vec<_>>(), [12, 13, 14, 15]);
    // Clear on a partial window.
    let mut p = ManagedSlidingWindow::<u16, 4>::default();
    p.push(1);
    p.clear();
    assert_eq!(p.memory_stats().used, 0);
    assert_eq!(p.memory_stats().peak_usage, sz);
}

#[test]
fn sliding_window_single_slot() {
    let mut w = ManagedSlidingWindow::<i8, 1>::new();
    w.push(1);
    assert!(w.is_full());
    w.push(2);
    assert_eq!(w.iter().collect::<Vec<_>>(), [2]);
    assert_eq!(w.len(), 1);
}

#[test]
fn label_storage_exact() {
    let mut l = LabelStorage::<2, 4>::new();
    assert!(l.is_empty());
    assert_eq!(*l.memory_stats(), MemoryStats::new(8));
    assert_eq!(l.get_label(0), None);
    assert_eq!(l.add_label("abcd").unwrap(), 0);
    assert_eq!(l.memory_stats().used, 4);
    // Too long for MAX_LENGTH: InvalidDataPoint, nothing stored.
    assert!(matches!(
        l.add_label("abcde"),
        Err(DataError::InvalidDataPoint)
    ));
    assert_eq!(l.len(), 1);
    assert_eq!(l.add_label("").unwrap(), 1);
    assert_eq!(l.get_label(1), Some(""));
    // Full: BufferFull.
    assert!(matches!(l.add_label("x"), Err(DataError::BufferFull)));
    assert_eq!(l.len(), 2);
    assert_eq!(l.get_label(0), Some("abcd"));
    assert_eq!(l.get_label(2), None);
    assert_eq!(l.memory_stats().used, 4);
    assert_eq!(l.memory_stats().peak_usage, 4);
    l.clear();
    assert!(l.is_empty());
    assert_eq!(l.memory_stats().used, 0);
    assert_eq!(l.memory_stats().available, 8);
    assert_eq!(l.memory_stats().peak_usage, 4);
    assert_eq!(l.add_label("zz").unwrap(), 0);
    assert_eq!(l.get_label(0), Some("zz"));
}

#[test]
fn pool_size_boundaries() {
    assert_eq!(PoolSize::Small.size_bytes(), 16);
    assert_eq!(PoolSize::Medium.size_bytes(), 64);
    assert_eq!(PoolSize::Large.size_bytes(), 256);
    assert_eq!(PoolSize::ExtraLarge.size_bytes(), 1024);
    let cases = [
        (0, Some(PoolSize::Small)),
        (16, Some(PoolSize::Small)),
        (17, Some(PoolSize::Medium)),
        (64, Some(PoolSize::Medium)),
        (65, Some(PoolSize::Large)),
        (256, Some(PoolSize::Large)),
        (257, Some(PoolSize::ExtraLarge)),
        (1024, Some(PoolSize::ExtraLarge)),
        (1025, None),
        (usize::MAX, None),
    ];
    for (size, want) in cases {
        assert_eq!(PoolSize::from_size(size), want, "size {size}");
    }
}

#[test]
fn pool_alloc_free_reuse_order_and_exhaustion() {
    let mut p = MemoryPool::<16, 4>::new();
    assert_eq!(
        (p.capacity(), p.allocated_count(), p.available_count()),
        (4, 0, 4)
    );
    assert_eq!(p.allocate(), Some(0));
    assert_eq!(p.allocate(), Some(1));
    assert_eq!(p.allocate(), Some(2));
    assert_eq!(p.allocate(), Some(3));
    assert_eq!(p.allocate(), None);
    assert_eq!(p.allocate(), None);
    assert_eq!(p.available_count(), 0);
    // Lowest free index is reused first.
    assert!(p.deallocate(2));
    assert!(p.deallocate(0));
    assert_eq!(p.allocate(), Some(0));
    assert_eq!(p.allocate(), Some(2));
    assert_eq!(p.allocate(), None);
    // Double free, out-of-range.
    assert!(p.deallocate(1));
    assert!(!p.deallocate(1));
    assert!(!p.deallocate(4));
    assert!(!p.deallocate(usize::MAX));
    let s = p.stats();
    assert_eq!(s.size, 16);
    assert_eq!((s.capacity, s.allocated, s.available), (4, 3, 1));
    assert_eq!(s.total_allocations, 6);
    assert_eq!(s.total_deallocations, 3);
    assert_eq!(s.failed_allocations, 3);
}

#[test]
fn pool_fragmentation_and_reset() {
    let mut p = MemoryPool::<64, 6>::default();
    assert_eq!(p.fragmentation_percent(), 0.0);
    for _ in 0..6 {
        p.allocate();
    }
    assert_eq!(p.fragmentation_percent(), 0.0);
    p.deallocate(1);
    p.deallocate(3);
    // Pattern U F U F U U: two free runs after a used block.
    assert_eq!(p.fragmentation_percent(), frag(2, 6));
    p.deallocate(2);
    // U F F F U U: one run.
    assert_eq!(p.fragmentation_percent(), frag(1, 6));
    p.deallocate(0);
    // F F F F U U: leading free blocks are not counted.
    assert_eq!(p.fragmentation_percent(), 0.0);
    p.reset();
    let s = p.stats();
    assert_eq!((s.allocated, s.available), (0, 6));
    // Counters survive reset.
    assert_eq!(s.total_allocations, 6);
    assert_eq!(s.total_deallocations, 4);
    assert_eq!(s.fragmentation_percent, 0.0);
    assert_eq!(p.allocate(), Some(0));
    // Zero-count pool.
    let mut z = MemoryPool::<16, 0>::new();
    assert_eq!(z.fragmentation_percent(), 0.0);
    assert_eq!(z.allocate(), None);
    assert_eq!(z.stats().failed_allocations, 1);
    assert!(!z.deallocate(0));
}

#[test]
fn manager_routes_by_size() {
    let mut m = MemoryPoolManager::<1, 2, 1, 1>::new();
    assert!(m.allocate(0).is_some());
    assert!(m.allocate(16).is_none()); // small pool (1) exhausted
    assert!(m.allocate(17).is_some());
    assert!(m.allocate(64).is_some());
    assert!(m.allocate(64).is_none()); // medium (2) exhausted
    assert!(m.allocate(65).is_some());
    assert!(m.allocate(256).is_none());
    assert!(m.allocate(257).is_some());
    assert!(m.allocate(1024).is_none());
    assert!(m.allocate(1025).is_none());
    assert!(m.allocate(usize::MAX).is_none());
    let want = [
        (PoolSize::Small, 16, 1, 1, 1),
        (PoolSize::Medium, 64, 2, 2, 1),
        (PoolSize::Large, 256, 1, 1, 1),
        (PoolSize::ExtraLarge, 1024, 1, 1, 1),
    ];
    let all = m.all_stats();
    for (i, (ps, size, cap, alloc, failed)) in want.into_iter().enumerate() {
        for s in [all[i], m.pool_stats(ps)] {
            assert_eq!(
                (
                    s.size,
                    s.capacity,
                    s.allocated,
                    s.available,
                    s.failed_allocations
                ),
                (size, cap, alloc, cap - alloc, failed),
                "{ps:?}"
            );
            assert_eq!(s.total_allocations, alloc);
        }
    }
}

#[test]
fn manager_handles_free_double_free_and_foreign() {
    let mut m = MemoryPoolManager::<2, 2, 2, 2>::default();
    let a = m.allocate(10).unwrap();
    let b = m.allocate(10).unwrap();
    assert_ne!(a, b);
    assert_eq!(m.pool_stats(PoolSize::Small).allocated, 2);
    assert!(m.deallocate(a));
    assert!(!m.deallocate(a));
    // Freed slot is reused and yields the identical handle.
    assert_eq!(m.allocate(1), Some(a));
    // A handle from another manager that is not allocated here is rejected.
    let mut other = MemoryPoolManager::<2, 2, 2, 2>::new();
    let h = other.allocate(100).unwrap();
    assert!(!m.deallocate(h));
    assert!(other.deallocate(h));
    assert_eq!(m.pool_stats(PoolSize::Large).total_deallocations, 0);
    assert_eq!(m.pool_stats(PoolSize::Small).total_deallocations, 1);
}

#[test]
fn manager_usage_fragmentation_and_reset() {
    let mut m = MemoryPoolManager::<2, 2, 1, 1>::new();
    let u = m.total_memory_usage();
    assert_eq!(u.total_capacity, 2 * 16 + 2 * 64 + 256 + 1024);
    assert_eq!(
        (u.total_allocated, u.total_available),
        (0, u.total_capacity)
    );
    assert_eq!(u.utilization_percent, 0.0);
    m.allocate(16);
    m.allocate(64);
    m.allocate(1000);
    let u = m.total_memory_usage();
    assert_eq!(u.total_allocated, 16 + 64 + 1024);
    assert_eq!(u.total_available, u.total_capacity - u.total_allocated);
    assert_eq!(
        u.utilization_percent,
        (u.total_allocated as f32 / u.total_capacity as f32) * 100.0
    );
    assert_eq!(m.defragment(), 0);
    // Empty manager: zero capacity -> 0 utilization.
    let e = MemoryPoolManager::<0, 0, 0, 0>::new().total_memory_usage();
    assert_eq!((e.total_capacity, e.utilization_percent), (0, 0.0));

    // Fragmentation threshold: default 50 %, strict comparison, clamped.
    let mut f = MemoryPoolManager::<4, 1, 1, 1>::new();
    let hs: Vec<_> = (0..4).map(|_| f.allocate(8).unwrap()).collect();
    f.deallocate(hs[1]); // U F U U -> 1 of 4 = 25 %
    assert!(!f.is_fragmentation_critical());
    f.set_fragmentation_threshold(24.9);
    assert!(f.is_fragmentation_critical());
    f.set_fragmentation_threshold(25.0);
    assert!(!f.is_fragmentation_critical());
    f.set_fragmentation_threshold(-5.0); // clamped to 0
    assert!(f.is_fragmentation_critical());
    f.set_fragmentation_threshold(500.0); // clamped to 100
    assert!(!f.is_fragmentation_critical());

    m.reset_all();
    let u = m.total_memory_usage();
    assert_eq!(u.total_allocated, 0);
    assert_eq!(m.pool_stats(PoolSize::Small).total_allocations, 1);
    // After reset the first small allocation is index 0 again.
    let fresh = MemoryPoolManager::<2, 2, 1, 1>::new().allocate(16);
    assert_eq!(m.allocate(16), fresh);
}
