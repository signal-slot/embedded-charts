//! Behaviour of `ManagedSlidingWindow` storage (push order, wrap-around,
//! stats, clear). Guards the storage change from `[Option<T>; N]` to a
//! `heapless::Vec<T, N>`.

use embedded_charts::memory::ManagedSlidingWindow;

fn items<const N: usize>(w: &ManagedSlidingWindow<u32, N>) -> std::vec::Vec<u32> {
    w.iter().collect()
}

#[test]
fn push_order_before_full() {
    let mut w = ManagedSlidingWindow::<u32, 4>::new();
    assert!(w.is_empty());
    assert_eq!(items(&w), std::vec::Vec::<u32>::new());
    w.push(1);
    w.push(2);
    w.push(3);
    assert_eq!(w.len(), 3);
    assert!(!w.is_full());
    assert_eq!(items(&w), std::vec![1, 2, 3]);
}

#[test]
fn wrap_around_keeps_newest_in_order() {
    let mut w = ManagedSlidingWindow::<u32, 4>::new();
    for i in 1..=4 {
        w.push(i);
    }
    assert!(w.is_full());
    assert_eq!(items(&w), std::vec![1, 2, 3, 4]);
    w.push(5);
    assert_eq!(w.len(), 4);
    assert_eq!(items(&w), std::vec![2, 3, 4, 5]);
    for i in 6..=11 {
        w.push(i);
    }
    assert_eq!(w.len(), 4);
    assert_eq!(items(&w), std::vec![8, 9, 10, 11]);
    assert!(w.is_full());
}

#[test]
fn memory_stats_used_peak_total() {
    let mut w = ManagedSlidingWindow::<u32, 4>::new();
    assert_eq!(w.memory_stats().total_allocated, 16);
    assert_eq!(w.memory_stats().used, 0);
    w.push(1);
    w.push(2);
    assert_eq!(w.memory_stats().used, 8);
    for i in 3..=10 {
        w.push(i);
    }
    assert_eq!(w.memory_stats().used, 16);
    assert_eq!(w.memory_stats().peak_usage, 16);
    assert_eq!(w.memory_stats().total_allocated, 16);
    w.clear();
    assert_eq!(w.memory_stats().used, 0);
    assert_eq!(w.memory_stats().peak_usage, 16);
}

#[test]
fn clear_then_push() {
    let mut w = ManagedSlidingWindow::<u32, 3>::new();
    for i in 1..=5 {
        w.push(i);
    }
    w.clear();
    assert!(w.is_empty());
    assert!(!w.is_full());
    assert_eq!(w.len(), 0);
    assert_eq!(items(&w), std::vec::Vec::<u32>::new());
    w.push(10);
    w.push(20);
    assert_eq!(items(&w), std::vec![10, 20]);
    assert_eq!(w.len(), 2);
    w.push(30);
    w.push(40);
    assert_eq!(items(&w), std::vec![20, 30, 40]);
}

#[test]
fn old_items_not_visible_after_clear() {
    let mut w = ManagedSlidingWindow::<u32, 4>::new();
    for i in 1..=4 {
        w.push(i);
    }
    w.clear();
    // Iteration must never expose stale slots, also while refilling.
    assert_eq!(w.iter().count(), 0);
    w.push(99);
    assert_eq!(items(&w), std::vec![99]);
    assert_eq!(w.iter().nth(1), None);
}
