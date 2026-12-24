//! Edge cases of the draw-stream checksum: `HashTarget` hashes the calls as
//! made, before and independently of any clipping the inner target does (the
//! definition in hardware/README.md and on `HashTarget`). The expected values
//! are built from an independent byte-level FNV-1a below.

use chart_bench::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    pixelcolor::{BinaryColor, Rgb565},
    primitives::Rectangle,
    Pixel,
};

const BASIS: u32 = 0x811C_9DC5;

fn fnv(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(BASIS, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

fn pixel_rec(x: i32, y: i32, c: u32) -> Vec<u8> {
    let mut v = vec![b'P'];
    v.extend(x.to_le_bytes());
    v.extend(y.to_le_bytes());
    v.extend(c.to_le_bytes());
    v
}

fn area_rec(tag: u8, x: i32, y: i32, w: u32, h: u32) -> Vec<u8> {
    let mut v = vec![tag];
    v.extend(x.to_le_bytes());
    v.extend(y.to_le_bytes());
    v.extend(w.to_le_bytes());
    v.extend(h.to_le_bytes());
    v
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

/// Draws pixels through a hashed frame buffer; returns (hash, frame).
fn hash_pixels(px: &[(i32, i32)]) -> (u32, FrameBuffer) {
    let mut fb = FrameBuffer::new();
    let mut t = HashTarget::new(&mut fb);
    t.draw_iter(
        px.iter()
            .map(|&(x, y)| Pixel(Point::new(x, y), BinaryColor::On)),
    )
    .unwrap();
    (t.hash(), fb)
}

fn expect_pixels(px: &[(i32, i32)]) -> u32 {
    let b: Vec<u8> = px.iter().flat_map(|&(x, y)| pixel_rec(x, y, 1)).collect();
    fnv(&b)
}

#[test]
fn empty_iterator_leaves_basis() {
    let (h, fb) = hash_pixels(&[]);
    assert_eq!(h, BASIS);
    assert_eq!(fb.lit(), 0);
    let mut fb = FrameBuffer::new();
    let mut t = HashTarget::new(&mut fb);
    t.fill_contiguous(&rect(0, 0, 0, 0), std::iter::empty())
        .unwrap();
    // Only the header is recorded: no colours were consumed.
    assert_eq!(t.hash(), fnv(&area_rec(b'C', 0, 0, 0, 0)));
}

#[test]
fn pixels_off_the_frame_are_hashed_but_not_drawn() {
    let px = [(128, 0), (0, 64), (1000, 1000), (i32::MAX, i32::MAX)];
    let (h, fb) = hash_pixels(&px);
    assert_eq!(h, expect_pixels(&px));
    assert_ne!(h, BASIS);
    assert_eq!(fb.lit(), 0);
    assert_eq!(fb.fnv(), FrameBuffer::new().fnv());
}

#[test]
fn negative_coordinates_are_hashed_as_i32_le_and_not_drawn() {
    let px = [(-1, 0), (0, -1), (-5, -7), (i32::MIN, i32::MIN)];
    let (h, fb) = hash_pixels(&px);
    assert_eq!(h, expect_pixels(&px));
    assert_eq!(fb.lit(), 0);
    // (-1, 0) and (0, -1) differ, and neither equals (255, 0) style aliasing.
    assert_ne!(hash_pixels(&[(-1, 0)]).0, hash_pixels(&[(0, -1)]).0);
    assert_ne!(hash_pixels(&[(-1, 0)]).0, hash_pixels(&[(255, 0)]).0);
}

#[test]
fn partly_clipped_pixels_hash_all_and_draw_the_inside() {
    let px = [(-1, 0), (0, 0), (127, 63), (128, 63), (5, 64)];
    let (h, fb) = hash_pixels(&px);
    assert_eq!(h, expect_pixels(&px));
    assert_eq!(fb.lit(), 2);
}

#[test]
fn fill_solid_partly_outside() {
    let a = rect(-2, -3, 6, 7); // inside part: x 0..4, y 0..4
    let mut fb = FrameBuffer::new();
    let mut t = HashTarget::new(&mut fb);
    t.fill_solid(&a, BinaryColor::On).unwrap();
    let mut b = area_rec(b'S', -2, -3, 6, 7);
    b.extend(1u32.to_le_bytes());
    // The area is hashed unclipped.
    assert_eq!(t.hash(), fnv(&b));
    assert_eq!(fb.lit(), 16);
}

#[test]
fn fill_solid_fully_outside_and_zero_size() {
    for (r, lit) in [
        (rect(200, 200, 5, 5), 0),
        (rect(-10, -10, 3, 3), 0),
        (rect(3, 3, 0, 5), 0),
        (rect(3, 3, 5, 0), 0),
        (rect(3, 3, 0, 0), 0),
    ] {
        let mut fb = FrameBuffer::new();
        let mut t = HashTarget::new(&mut fb);
        t.fill_solid(&r, BinaryColor::On).unwrap();
        let mut b = area_rec(
            b'S',
            r.top_left.x,
            r.top_left.y,
            r.size.width,
            r.size.height,
        );
        b.extend(1u32.to_le_bytes());
        assert_eq!(t.hash(), fnv(&b), "{r:?}");
        assert_eq!(fb.lit(), lit, "{r:?}");
    }
}

#[test]
fn fill_contiguous_partly_outside_hashes_every_colour() {
    // 4x3 area with 2 columns and 1 row off the frame (top-left at -2, -1).
    let a = rect(-2, -1, 4, 3);
    let cols: Vec<BinaryColor> = (0..12)
        .map(|i| {
            if i % 3 == 0 {
                BinaryColor::Off
            } else {
                BinaryColor::On
            }
        })
        .collect();
    let mut fb = FrameBuffer::new();
    let mut t = HashTarget::new(&mut fb);
    t.fill_contiguous(&a, cols.iter().copied()).unwrap();
    let mut b = area_rec(b'C', -2, -1, 4, 3);
    for c in &cols {
        b.extend(u32::from(c.is_on()).to_le_bytes());
    }
    assert_eq!(t.hash(), fnv(&b));
    // Inside part: x 0..2, y 0..2 = row-major colours index 6,7 / 10,11.
    let on = [6, 7, 10, 11].iter().filter(|&&i| cols[i].is_on()).count();
    assert_eq!(fb.lit() as usize, on);
}

#[test]
fn fill_contiguous_zero_size_consumes_nothing() {
    for r in [rect(0, 0, 0, 4), rect(0, 0, 4, 0), rect(-3, 500, 0, 0)] {
        let mut fb = FrameBuffer::new();
        let mut t = HashTarget::new(&mut fb);
        t.fill_contiguous(&r, std::iter::empty()).unwrap();
        let h_empty = t.hash();
        assert_eq!(
            h_empty,
            fnv(&area_rec(
                b'C',
                r.top_left.x,
                r.top_left.y,
                r.size.width,
                r.size.height
            ))
        );
        assert_eq!(fb.lit(), 0);
    }
}

#[test]
fn pixel_by_pixel_and_fill_differ_by_definition_but_draw_the_same_frame() {
    let a = rect(-1, 2, 3, 2); // inside part: x 0..2, y 2..4
    let pts: Vec<(i32, i32)> = (2..4).flat_map(|y| (-1..2).map(move |x| (x, y))).collect();
    let (hp, fp) = hash_pixels(&pts);

    let mut f1 = FrameBuffer::new();
    let mut t = HashTarget::new(&mut f1);
    t.fill_solid(&a, BinaryColor::On).unwrap();
    let hs = t.hash();

    let mut f2 = FrameBuffer::new();
    let mut t = HashTarget::new(&mut f2);
    t.fill_contiguous(&a, std::iter::repeat_n(BinaryColor::On, 6))
        .unwrap();
    let hc = t.hash();

    assert_eq!(fp.bytes(), f1.bytes());
    assert_eq!(fp.bytes(), f2.bytes());
    assert_eq!(fp.lit(), 4);
    assert_eq!(hp, expect_pixels(&pts));
    // The checksum records calls, not the resulting frame.
    assert_ne!(hp, hs);
    assert_ne!(hp, hc);
    assert_ne!(hs, hc);
}

#[test]
fn rgb565_null_target_matches_frame_independent_definition() {
    // The Core Basic panel wrapper must equal HashTarget<NullTarget>.
    let mut n = NullTarget;
    let mut t = HashTarget::new(&mut n);
    t.draw_iter([
        Pixel(Point::new(-1, -1), Rgb565::new(31, 0, 0)),
        Pixel(Point::new(400, 300), Rgb565::new(0, 63, 0)),
    ])
    .unwrap();
    t.fill_solid(&rect(310, 230, 20, 20), Rgb565::new(0, 0, 31))
        .unwrap();
    t.fill_contiguous(&rect(-1, -1, 0, 3), std::iter::empty())
        .unwrap();
    let mut b = pixel_rec(-1, -1, 0xF800);
    b.extend(pixel_rec(400, 300, 0x07E0));
    b.extend(area_rec(b'S', 310, 230, 20, 20));
    b.extend(0x001Fu32.to_le_bytes());
    b.extend(area_rec(b'C', -1, -1, 0, 3));
    assert_eq!(t.hash(), fnv(&b));
}
