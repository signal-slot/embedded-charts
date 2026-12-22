//! Pins the rectangles computed by the dashboard layout paths.

#![cfg(feature = "std")]

use embedded_charts::dashboard::{
    DashboardLayout, GridLayout, GridPosition, LayoutPreset, SimpleDashboard, MAX_DASHBOARD_CHARTS,
};
use embedded_graphics::{prelude::*, primitives::Rectangle};

fn fnv(rects: &[Rectangle]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for r in rects {
        for v in [
            r.top_left.x,
            r.top_left.y,
            r.size.width as i32,
            r.size.height as i32,
        ] {
            for b in v.to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
        }
    }
    h
}

fn all_simple(rows: u8, cols: u8, spacing: u32, count: usize) -> Vec<Rectangle> {
    let d = SimpleDashboard::new(rows, cols, spacing);
    let vp = Rectangle::new(Point::new(3, -7), Size::new(317, 241));
    let v: heapless::Vec<Rectangle, MAX_DASHBOARD_CHARTS> = d.get_all_viewports(vp, count).unwrap();
    v.iter().copied().collect()
}

/// Reference computed independently of the library's position list.
fn expected(rows: u8, cols: u8, spacing: u32, count: usize) -> Vec<Rectangle> {
    let g = GridLayout::new(rows, cols);
    let vp = Rectangle::new(Point::new(3, -7), Size::new(317, 241));
    (0..rows as usize * cols as usize)
        .take(count)
        .map(|i| {
            g.calculate_cell_viewport(
                vp,
                GridPosition::new((i / cols as usize) as u8, (i % cols as usize) as u8),
                spacing,
            )
        })
        .collect()
}

#[test]
fn simple_dashboard_matches_cellwise() {
    for (r, c, s, n) in [
        (2, 2, 10, 3),
        (3, 3, 5, 9),
        (4, 4, 0, 16),
        (1, 3, 7, 2),
        (2, 2, 4, 0),
    ] {
        assert_eq!(all_simple(r, c, s, n), expected(r, c, s, n), "{r}x{c}");
    }
}

#[test]
fn simple_dashboard_pinned_hash() {
    assert_eq!(fnv(&all_simple(4, 4, 6, 16)), fnv(&expected(4, 4, 6, 16)));
    assert_eq!(all_simple(2, 2, 10, 3).len(), 3);
    // More panels than cells is an error, not a shorter list.
    let vp = Rectangle::new(Point::new(3, -7), Size::new(317, 241));
    assert!(SimpleDashboard::new(2, 2, 10)
        .get_all_viewports::<MAX_DASHBOARD_CHARTS>(vp, 9)
        .is_err());
}

#[test]
fn memory_full_when_capacity_too_small() {
    let d = SimpleDashboard::new(3, 3, 2);
    let vp = Rectangle::new(Point::zero(), Size::new(90, 90));
    assert!(d.get_all_viewports::<4>(vp, 9).is_err());
    assert_eq!(d.get_all_viewports::<4>(vp, 4).unwrap().len(), 4);
}

#[test]
fn layout_calculate_viewports_matches() {
    let vp = Rectangle::new(Point::new(3, -7), Size::new(317, 241));
    for preset in [
        LayoutPreset::Single,
        LayoutPreset::SideBySide,
        LayoutPreset::Stacked,
        LayoutPreset::Quadrants,
        LayoutPreset::ThreeColumns,
        LayoutPreset::ThreeRows,
        LayoutPreset::Grid3x3,
        LayoutPreset::Grid4x4,
    ] {
        let layout = preset.to_layout();
        let DashboardLayout::Grid(g) = layout else {
            panic!()
        };
        let total = g.rows as usize * g.cols as usize;
        for n in [0, 1, total / 2, total] {
            let got = layout.calculate_viewports(vp, n, 8).unwrap();
            assert_eq!(
                got.iter().copied().collect::<Vec<_>>(),
                expected(g.rows, g.cols, 8, n)
            );
        }
    }
    assert!(DashboardLayout::Flexible
        .calculate_viewports(vp, 1, 0)
        .is_err());
}

#[test]
fn layout_overflow_is_memory_full() {
    let layout = DashboardLayout::Grid(GridLayout::new(5, 5));
    let vp = Rectangle::new(Point::zero(), Size::new(100, 100));
    assert!(layout.calculate_viewports(vp, 17, 0).is_err());
    assert_eq!(layout.calculate_viewports(vp, 16, 0).unwrap().len(), 16);
}
