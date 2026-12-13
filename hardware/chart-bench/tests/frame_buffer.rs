//! Host tests of the 1bpp frame buffer: clipping, the lit-pixel count,
//! clearing and the frame checksum. Public API only.

use chart_bench::{BenchTarget, FrameBuffer, FB_HEIGHT, FB_WIDTH};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Dimensions, Point, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

const W: i32 = FB_WIDTH as i32;
const H: i32 = FB_HEIGHT as i32;

fn on(fb: &mut FrameBuffer, x: i32, y: i32) {
    fb.draw_iter([Pixel(Point::new(x, y), BinaryColor::On)])
        .unwrap();
}

#[test]
fn new_frame_is_empty() {
    let fb = FrameBuffer::new();
    assert_eq!(fb.lit(), 0);
    assert!(fb.bytes().iter().all(|&b| b == 0));
    assert_eq!(fb.bytes().len(), FB_WIDTH * FB_HEIGHT / 8);
    assert_eq!(FrameBuffer::default().bytes(), fb.bytes());
    assert_eq!(
        fb.bounding_box(),
        Rectangle::new(Point::zero(), Size::new(FB_WIDTH as u32, FB_HEIGHT as u32))
    );
    assert_eq!(BenchTarget::lit(&fb), Some(0));
}

#[test]
fn corners_count_one_each() {
    let corners = [(0, 0), (W - 1, 0), (0, H - 1), (W - 1, H - 1)];
    let mut fb = FrameBuffer::new();
    for (n, &(x, y)) in corners.iter().enumerate() {
        on(&mut fb, x, y);
        assert_eq!(fb.lit(), n as u32 + 1, "after corner ({x}, {y})");
    }
    // Layout: pixel i = y * W + x is bit i % 8 of byte i / 8.
    let b = fb.bytes();
    assert_eq!(b[0], 0x01);
    assert_eq!(b[(FB_WIDTH - 1) / 8], 0x80);
    assert_eq!(b[(FB_HEIGHT - 1) * FB_WIDTH / 8], 0x01);
    assert_eq!(b[FB_WIDTH * FB_HEIGHT / 8 - 1], 0x80);
}

#[test]
fn outside_pixels_are_ignored() {
    let outside = [
        (-1, 0),
        (0, -1),
        (-1, -1),
        (i32::MIN, i32::MIN),
        (W, 0),
        (0, H),
        (W, H),
        (W - 1, H),
        (W, H - 1),
        (i32::MAX, i32::MAX),
        (-1, H - 1),
        (W - 1, -1),
    ];
    let mut fb = FrameBuffer::new();
    fb.draw_iter(
        outside
            .iter()
            .map(|&(x, y)| Pixel(Point::new(x, y), BinaryColor::On)),
    )
    .unwrap();
    assert_eq!(fb.lit(), 0);
    assert!(fb.bytes().iter().all(|&b| b == 0));
}

#[test]
fn same_pixel_twice_counts_once() {
    let mut fb = FrameBuffer::new();
    on(&mut fb, 5, 7);
    on(&mut fb, 5, 7);
    assert_eq!(fb.lit(), 1);
    fb.draw_iter([
        Pixel(Point::new(5, 7), BinaryColor::On),
        Pixel(Point::new(5, 7), BinaryColor::On),
    ])
    .unwrap();
    assert_eq!(fb.lit(), 1);
    fb.draw_iter([Pixel(Point::new(5, 7), BinaryColor::Off)])
        .unwrap();
    assert_eq!(fb.lit(), 0);
}

#[test]
fn fill_solid_is_clipped() {
    let mut fb = FrameBuffer::new();
    // Top-left overhang: (-3, -2) .. (4, 4) keeps (0, 0) .. (4, 4), 5 x 5.
    fb.fill_solid(
        &Rectangle::new(Point::new(-3, -2), Size::new(8, 7)),
        BinaryColor::On,
    )
    .unwrap();
    assert_eq!(fb.lit(), 25);

    fb.clear_all();
    // Bottom-right overhang: (W - 4, H - 3) .. (W + 5, H + 5) keeps 4 x 3.
    fb.fill_solid(
        &Rectangle::new(Point::new(W - 4, H - 3), Size::new(10, 9)),
        BinaryColor::On,
    )
    .unwrap();
    assert_eq!(fb.lit(), 12);
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) as usize;
            let set = fb.bytes()[i / 8] & (1 << (i % 8)) != 0;
            assert_eq!(set, x >= W - 4 && y >= H - 3, "pixel ({x}, {y})");
        }
    }

    fb.clear_all();
    // Larger than the frame on every side: the whole frame.
    fb.fill_solid(
        &Rectangle::new(Point::new(-10, -10), Size::new(300, 200)),
        BinaryColor::On,
    )
    .unwrap();
    assert_eq!(fb.lit(), (FB_WIDTH * FB_HEIGHT) as u32);

    fb.clear_all();
    // Entirely outside: nothing.
    fb.fill_solid(
        &Rectangle::new(Point::new(W, 0), Size::new(10, 10)),
        BinaryColor::On,
    )
    .unwrap();
    fb.fill_solid(
        &Rectangle::new(Point::new(-20, -20), Size::new(10, 10)),
        BinaryColor::On,
    )
    .unwrap();
    assert_eq!(fb.lit(), 0);
}

#[test]
fn clearing_resets_lit() {
    let mut fb = FrameBuffer::new();
    fb.fill_solid(
        &Rectangle::new(Point::new(10, 10), Size::new(20, 5)),
        BinaryColor::On,
    )
    .unwrap();
    assert_eq!(fb.lit(), 100);
    fb.clear_all();
    assert_eq!(fb.lit(), 0);
    assert_eq!(fb.fnv(), FrameBuffer::new().fnv());

    on(&mut fb, 1, 1);
    // `prepare` clears the frame buffer too.
    fb.prepare(Rectangle::new(Point::zero(), Size::new(1, 1)));
    assert_eq!(fb.lit(), 0);

    on(&mut fb, 2, 2);
    fb.clear(BinaryColor::Off).unwrap();
    assert_eq!(fb.lit(), 0);
}

#[test]
fn checksum_is_deterministic_and_sensitive() {
    let draw = |fb: &mut FrameBuffer| {
        fb.fill_solid(
            &Rectangle::new(Point::new(3, 4), Size::new(17, 9)),
            BinaryColor::On,
        )
        .unwrap();
        on(fb, W - 1, H - 1);
    };
    let mut a = FrameBuffer::new();
    let mut b = FrameBuffer::new();
    draw(&mut a);
    draw(&mut b);
    assert_eq!(a.fnv(), b.fnv());
    assert_eq!(a.fnv(), a.fnv());
    assert_eq!(BenchTarget::fnv(&a), Some(a.fnv()));

    let base = a.fnv();
    // Setting one more pixel changes it.
    on(&mut b, 0, 0);
    assert_ne!(b.fnv(), base);
    // Clearing one pixel changes it.
    let mut c = FrameBuffer::new();
    draw(&mut c);
    c.draw_iter([Pixel(Point::new(3, 4), BinaryColor::Off)])
        .unwrap();
    assert_ne!(c.fnv(), base);
    // Moving one pixel (same lit count) changes it.
    let mut d = FrameBuffer::new();
    let mut e = FrameBuffer::new();
    on(&mut d, 40, 20);
    on(&mut e, 41, 20);
    assert_eq!(d.lit(), e.lit());
    assert_ne!(d.fnv(), e.fnv());
    // Redrawing the same frame after a clear gives the same checksum.
    a.clear_all();
    draw(&mut a);
    assert_eq!(a.fnv(), base);
    // An empty frame differs from a non-empty one.
    assert_ne!(FrameBuffer::new().fnv(), base);
}
