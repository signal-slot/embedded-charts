//! Tests of the 1bpp frame buffer and its lit-pixel count, through the public API.

use chart_bench::{FrameBuffer, FB_HEIGHT, FB_WIDTH};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

fn set(fb: &mut FrameBuffer, x: i32, y: i32) {
    fb.draw_iter([Pixel(Point::new(x, y), BinaryColor::On)])
        .unwrap();
}

#[test]
fn new_frame_is_empty() {
    let fb = FrameBuffer::new();
    assert_eq!(fb.lit(), 0);
    assert!(fb.bytes().iter().all(|&b| b == 0));
}

#[test]
fn four_corners_count() {
    let (w, h) = (FB_WIDTH as i32, FB_HEIGHT as i32);
    let mut fb = FrameBuffer::new();
    for (n, (x, y)) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]
        .into_iter()
        .enumerate()
    {
        set(&mut fb, x, y);
        assert_eq!(fb.lit(), n as u32 + 1);
    }
}

#[test]
fn pixels_outside_are_ignored() {
    let (w, h) = (FB_WIDTH as i32, FB_HEIGHT as i32);
    let mut fb = FrameBuffer::new();
    for (x, y) in [
        (-1, 0),
        (0, -1),
        (-1, -1),
        (w, 0),
        (0, h),
        (w, h),
        (i32::MIN, i32::MIN),
        (i32::MAX, i32::MAX),
        (i32::MIN, 0),
        (0, i32::MAX),
    ] {
        set(&mut fb, x, y);
    }
    assert_eq!(fb.lit(), 0);
    assert!(fb.bytes().iter().all(|&b| b == 0));
}

#[test]
fn same_pixel_twice_counts_once() {
    let mut fb = FrameBuffer::new();
    set(&mut fb, 10, 20);
    set(&mut fb, 10, 20);
    assert_eq!(fb.lit(), 1);
}

#[test]
fn fill_solid_is_clipped() {
    let mut fb = FrameBuffer::new();
    // Spans x -5..5 and y -3..7: the visible part is 5 x 7.
    fb.fill_solid(
        &Rectangle::new(Point::new(-5, -3), Size::new(10, 10)),
        BinaryColor::On,
    )
    .unwrap();
    assert_eq!(fb.lit(), 5 * 7);

    // Past the bottom-right corner: the visible part is 3 x 2.
    let mut fb = FrameBuffer::new();
    fb.fill_solid(
        &Rectangle::new(
            Point::new(FB_WIDTH as i32 - 3, FB_HEIGHT as i32 - 2),
            Size::new(10, 10),
        ),
        BinaryColor::On,
    )
    .unwrap();
    assert_eq!(fb.lit(), 3 * 2);

    // Entirely outside.
    let mut fb = FrameBuffer::new();
    fb.fill_solid(
        &Rectangle::new(Point::new(200, 100), Size::new(10, 10)),
        BinaryColor::On,
    )
    .unwrap();
    assert_eq!(fb.lit(), 0);
}

#[test]
fn clear_resets_lit() {
    let mut fb = FrameBuffer::new();
    set(&mut fb, 1, 1);
    set(&mut fb, 100, 50);
    assert_eq!(fb.lit(), 2);
    fb.clear_all();
    assert_eq!(fb.lit(), 0);
    assert!(fb.bytes().iter().all(|&b| b == 0));
}

#[test]
fn checksum_is_deterministic_and_sensitive() {
    let build = || {
        let mut fb = FrameBuffer::new();
        set(&mut fb, 3, 4);
        set(&mut fb, 99, 33);
        fb
    };
    let a = build();
    let b = build();
    assert_eq!(a.fnv(), b.fnv());
    assert_eq!(a.fnv(), a.fnv());

    let empty = FrameBuffer::new();
    assert_ne!(a.fnv(), empty.fnv());

    let mut c = build();
    set(&mut c, 64, 32);
    assert_ne!(a.fnv(), c.fnv());

    // Moving one pixel by one position also changes it.
    let mut d = FrameBuffer::new();
    set(&mut d, 4, 4);
    set(&mut d, 99, 33);
    assert_ne!(a.fnv(), d.fnv());
}
