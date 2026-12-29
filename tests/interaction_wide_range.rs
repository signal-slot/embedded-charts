//! Exact results of `screen_to_data` and `zoom_at_screen` where an axis is wider
//! than `f32::MAX`. Every value of such an axis is drawn on its low end, so a
//! shortcut in the pixel search must leave these bits as they are. A pixel whose
//! data lies beyond `f32` has the nearest finite value.
#![cfg(feature = "interaction")]

use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::interaction::DataViewport;
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// Full bounds as `(min_x, max_x, min_y, max_y)`.
const VIEWS: [(f32, f32, f32, f32); 4] = [
    (-3.0e38, 3.0e38, -3.0e38, 3.0e38),
    (f32::MIN, f32::MAX, f32::MIN, f32::MAX),
    // Off centre.
    (-1.0e38, 3.0e38, -3.4e38, 1.0e37),
    // Only X is wider than `f32::MAX`.
    (-3.0e38, 3.0e38, 0.0, 100.0),
];

fn view(index: usize) -> DataViewport {
    let (min_x, max_x, min_y, max_y) = VIEWS[index];
    DataViewport::new(FloatBounds::new(min_x, max_x, min_y, max_y).unwrap())
}

/// Pixel spans of 100, and of 0.
fn screens() -> [Rectangle; 2] {
    [
        Rectangle::new(Point::new(0, 0), Size::new(101, 101)),
        Rectangle::new(Point::new(10, 20), Size::new(1, 1)),
    ]
}

/// `(view, screen, pixel, bits of [x, y])`.
type Mapped = (usize, usize, (i32, i32), [u32; 2]);

/// `(view, factor, pixel, bits of the window [min_x, max_x, min_y, max_y])`.
type Zoomed = (usize, f32, (i32, i32), [u32; 4]);

#[rustfmt::skip]
const MAPPED: &[Mapped] = &[
    (0, 0, (0, 0), [0xff61b1e6, 0x7f61b1e6]),
    (0, 0, (0, 100), [0xff61b1e6, 0xff61b1e6]),
    (0, 0, (100, 0), [0x7f61b1e6, 0x7f61b1e6]),
    (0, 0, (37, 61), [0xfe6ab906, 0xfe469c90]),
    (0, 0, (75, 25), [0x7ee1b1e4, 0x7ee1b1e4]),
    (0, 0, (131, -31), [0x7f7fffff, 0x7f7fffff]),
    (0, 0, (-1000, 1000), [0xff7fffff, 0xff7fffff]),
    (0, 0, (i32::MAX, i32::MIN), [0x7f7fffff, 0x7f7fffff]),
    (0, 1, (0, 0), [0x00000000, 0x00000000]),
    (0, 1, (0, 100), [0x00000000, 0x00000000]),
    (0, 1, (100, 0), [0x00000000, 0x00000000]),
    (0, 1, (37, 61), [0x00000000, 0x00000000]),
    (0, 1, (75, 25), [0x00000000, 0x00000000]),
    (0, 1, (131, -31), [0x00000000, 0x00000000]),
    (0, 1, (-1000, 1000), [0x00000000, 0x00000000]),
    (0, 1, (i32::MAX, i32::MIN), [0x00000000, 0x00000000]),
    (1, 0, (0, 0), [0xff7fffff, 0x7f7fffff]),
    (1, 0, (0, 100), [0xff7fffff, 0xff7fffff]),
    (1, 0, (100, 0), [0x7f7fffff, 0x7f7fffff]),
    (1, 0, (37, 61), [0xfe851eb9, 0xfe6147b2]),
    (1, 0, (75, 25), [0x7efffffe, 0x7efffffe]),
    (1, 0, (131, -31), [0x7f7fffff, 0x7f7fffff]),
    (1, 0, (-1000, 1000), [0xff7fffff, 0xff7fffff]),
    (1, 0, (i32::MAX, i32::MIN), [0x7f7fffff, 0x7f7fffff]),
    (1, 1, (0, 0), [0x00000000, 0x00000000]),
    (1, 1, (0, 100), [0x00000000, 0x00000000]),
    (1, 1, (100, 0), [0x00000000, 0x00000000]),
    (1, 1, (37, 61), [0x00000000, 0x00000000]),
    (1, 1, (75, 25), [0x00000000, 0x00000000]),
    (1, 1, (131, -31), [0x00000000, 0x00000000]),
    (1, 1, (-1000, 1000), [0x00000000, 0x00000000]),
    (1, 1, (i32::MAX, i32::MIN), [0x00000000, 0x00000000]),
    (2, 0, (0, 0), [0xfe967699, 0x7cf0bdc0]),
    (2, 0, (0, 100), [0xfe967699, 0xff7fc99e]),
    (2, 0, (100, 0), [0x7f61b1e6, 0x7cf0bdc0]),
    (2, 0, (37, 61), [0x7e1071da, 0xff1918ae]),
    (2, 0, (75, 25), [0x7f16769a, 0xfe6937d6]),
    (2, 0, (131, -31), [0x7f7fffff, 0x7eb24c88]),
    (2, 0, (-1000, 1000), [0xff7fffff, 0xff7fffff]),
    (2, 0, (i32::MAX, i32::MIN), [0x7f7fffff, 0x7f7fffff]),
    (2, 1, (0, 0), [0x7e96769a, 0xfef843b0]),
    (2, 1, (0, 100), [0x7e96769a, 0xfef843b0]),
    (2, 1, (100, 0), [0x7e96769a, 0xfef843b0]),
    (2, 1, (37, 61), [0x7e96769a, 0xfef843b0]),
    (2, 1, (75, 25), [0x7e96769a, 0xfef843b0]),
    (2, 1, (131, -31), [0x7e96769a, 0xfef843b0]),
    (2, 1, (-1000, 1000), [0x7e96769a, 0xfef843b0]),
    (2, 1, (i32::MAX, i32::MIN), [0x7e96769a, 0xfef843b0]),
    (3, 0, (0, 0), [0xff61b1e6, 0x42c80000]),
    (3, 0, (0, 100), [0xff61b1e6, 0x00000000]),
    (3, 0, (100, 0), [0x7f61b1e6, 0x42c80000]),
    (3, 0, (37, 61), [0xfe6ab906, 0x421c0000]),
    (3, 0, (75, 25), [0x7ee1b1e4, 0x42960000]),
    (3, 0, (131, -31), [0x7f7fffff, 0x43030000]),
    (3, 0, (-1000, 1000), [0xff7fffff, 0xc4610000]),
    (3, 0, (i32::MAX, i32::MIN), [0x7f7fffff, 0x4f000000]),
    (3, 1, (0, 0), [0x00000000, 0x42480000]),
    (3, 1, (0, 100), [0x00000000, 0x42480000]),
    (3, 1, (100, 0), [0x00000000, 0x42480000]),
    (3, 1, (37, 61), [0x00000000, 0x42480000]),
    (3, 1, (75, 25), [0x00000000, 0x42480000]),
    (3, 1, (131, -31), [0x00000000, 0x42480000]),
    (3, 1, (-1000, 1000), [0x00000000, 0x42480000]),
    (3, 1, (i32::MAX, i32::MIN), [0x00000000, 0x42480000]),
];

#[rustfmt::skip]
const ZOOMED: &[Zoomed] = &[
    (0, 0.5, (0, 0), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 0.5, (75, 25), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 0.5, (131, -31), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 1.01, (0, 0), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 1.01, (75, 25), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 1.01, (131, -31), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 2.0, (0, 0), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 2.0, (75, 25), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 2.0, (131, -31), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 10.0, (0, 0), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 10.0, (75, 25), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (0, 10.0, (131, -31), [0xff61b1e6, 0x7f61b1e6, 0xff61b1e6, 0x7f61b1e6]),
    (1, 0.5, (0, 0), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 0.5, (75, 25), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 0.5, (131, -31), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 1.01, (0, 0), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 1.01, (75, 25), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 1.01, (131, -31), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 2.0, (0, 0), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 2.0, (75, 25), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 2.0, (131, -31), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 10.0, (0, 0), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 10.0, (75, 25), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (1, 10.0, (131, -31), [0xff7fffff, 0x7f7fffff, 0xff7fffff, 0x7f7fffff]),
    (2, 0.5, (0, 0), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 0.5, (75, 25), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 0.5, (131, -31), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 1.01, (0, 0), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 1.01, (75, 25), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 1.01, (131, -31), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 2.0, (0, 0), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 2.0, (75, 25), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 2.0, (131, -31), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 10.0, (0, 0), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 10.0, (75, 25), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (2, 10.0, (131, -31), [0xfe967699, 0x7f61b1e6, 0xff7fc99e, 0x7cf0bdc2]),
    (3, 0.5, (0, 0), [0xff61b1e6, 0x7f61b1e6, 0x00000000, 0x42c80000]),
    (3, 0.5, (75, 25), [0xff61b1e6, 0x7f61b1e6, 0x00000000, 0x42c80000]),
    (3, 0.5, (131, -31), [0xff61b1e6, 0x7f61b1e6, 0x00000000, 0x42c80000]),
    (3, 1.01, (0, 0), [0xff61b1e6, 0x7f61b1e6, 0x3f7d7700, 0x42c80000]),
    (3, 1.01, (75, 25), [0xff61b1e6, 0x7f61b1e6, 0x3f3e1900, 0x42c78144]),
    (3, 1.01, (131, -31), [0xff61b1e6, 0x7f61b1e6, 0x3f7d7700, 0x42c80000]),
    (3, 2.0, (0, 0), [0xff61b1e6, 0x7f61b1e6, 0x42480000, 0x42c80000]),
    (3, 2.0, (75, 25), [0xff61b1e6, 0x7f61b1e6, 0x42160000, 0x42af0000]),
    (3, 2.0, (131, -31), [0xff61b1e6, 0x7f61b1e6, 0x42480000, 0x42c80000]),
    (3, 10.0, (0, 0), [0xff61b1e6, 0x7f61b1e6, 0x42b40000, 0x42c80000]),
    (3, 10.0, (75, 25), [0xff61b1e6, 0x7f61b1e6, 0x42870000, 0x429b0000]),
    (3, 10.0, (131, -31), [0xff61b1e6, 0x7f61b1e6, 0x42b40000, 0x42c80000]),
];

#[test]
fn screen_to_data_over_a_range_wider_than_f32() {
    for &(index, screen, (x, y), want) in MAPPED {
        let got = view(index).screen_to_data(Point::new(x, y), screens()[screen]);
        assert_eq!(
            [got.x.to_bits(), got.y.to_bits()],
            want,
            "view {index}, screen {screen}, pixel ({x}, {y}): {got:?}"
        );
    }
}

#[test]
fn zoom_at_screen_over_a_range_wider_than_f32() {
    for &(index, factor, (x, y), want) in ZOOMED {
        let mut view = view(index);
        view.zoom_at_screen(factor, Point::new(x, y), screens()[0]);
        let got = view.visible();
        assert_eq!(
            [got.min_x, got.max_x, got.min_y, got.max_y].map(f32::to_bits),
            want,
            "view {index}, factor {factor}, pixel ({x}, {y}): {got:?}"
        );
    }
}
