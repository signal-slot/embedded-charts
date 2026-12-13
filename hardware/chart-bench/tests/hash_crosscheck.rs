//! Independent check of the draw-checksum definition documented on
//! `HashTarget`: FNV-1a 32 over the calls as made (no clipping, no
//! reordering), little-endian `i32`/`u32` fields, tags `P`, `C`, `S`, `K`.
//! The reference below shares no code with the crate's hasher.

use chart_bench::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    pixelcolor::{BinaryColor, Rgb565},
    primitives::Rectangle,
    Pixel,
};

/// One documented call, with colours already as their raw code.
enum Rec {
    Pixel(i32, i32, u32),
    Contiguous(i32, i32, u32, u32, Vec<u32>),
    Solid(i32, i32, u32, u32, u32),
    Clear(u32),
}

fn fnv1a(bytes: &[u8]) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for &b in bytes {
        h ^= u32::from(b);
        h = h.wrapping_mul(16_777_619);
    }
    h
}

fn reference(recs: &[Rec]) -> u32 {
    let mut b = Vec::new();
    for r in recs {
        match r {
            Rec::Pixel(x, y, c) => {
                b.push(b'P');
                b.extend(x.to_le_bytes());
                b.extend(y.to_le_bytes());
                b.extend(c.to_le_bytes());
            }
            Rec::Contiguous(x, y, w, h, cs) => {
                b.push(b'C');
                b.extend(x.to_le_bytes());
                b.extend(y.to_le_bytes());
                b.extend(w.to_le_bytes());
                b.extend(h.to_le_bytes());
                for c in cs {
                    b.extend(c.to_le_bytes());
                }
            }
            Rec::Solid(x, y, w, h, c) => {
                b.push(b'S');
                b.extend(x.to_le_bytes());
                b.extend(y.to_le_bytes());
                b.extend(w.to_le_bytes());
                b.extend(h.to_le_bytes());
                b.extend(c.to_le_bytes());
            }
            Rec::Clear(c) => {
                b.push(b'K');
                b.extend(c.to_le_bytes());
            }
        }
    }
    fnv1a(&b)
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

#[test]
fn reference_matches_published_vectors() {
    assert_eq!(fnv1a(b""), 0x811c_9dc5);
    assert_eq!(fnv1a(b"a"), 0xe40c_292c);
    assert_eq!(fnv1a(b"foobar"), 0xbf9c_f968);
}

#[test]
fn mixed_calls_binary_frame() {
    let mut fb = FrameBuffer::new();
    let mut t = HashTarget::new(&mut fb);
    t.draw_iter([
        Pixel(Point::new(0, 0), BinaryColor::On),
        Pixel(Point::new(-1, 5), BinaryColor::On), // clipped by the frame
        Pixel(Point::new(128, 3), BinaryColor::Off), // clipped by the frame
        Pixel(Point::new(127, 63), BinaryColor::On),
    ])
    .unwrap();
    t.fill_solid(&rect(120, 60, 20, 10), BinaryColor::On)
        .unwrap(); // partly off-screen
    t.fill_solid(&rect(5, 5, 0, 7), BinaryColor::On).unwrap(); // empty
    t.fill_contiguous(
        &rect(1, 1, 2, 2),
        [true, false, false, true].map(BinaryColor::from),
    )
    .unwrap();
    t.clear(BinaryColor::Off).unwrap();
    let got = t.hash();
    let want = reference(&[
        Rec::Pixel(0, 0, 1),
        Rec::Pixel(-1, 5, 1),
        Rec::Pixel(128, 3, 0),
        Rec::Pixel(127, 63, 1),
        Rec::Solid(120, 60, 20, 10, 1),
        Rec::Solid(5, 5, 0, 7, 1),
        Rec::Contiguous(1, 1, 2, 2, vec![1, 0, 0, 1]),
        Rec::Clear(0),
    ]);
    assert_eq!(got, want);
}

#[test]
fn mixed_calls_rgb565() {
    let mut n = NullTarget;
    let mut t = HashTarget::new(&mut n);
    t.draw_iter([
        Pixel(Point::new(319, 239), Rgb565::new(31, 0, 0)),
        Pixel(Point::new(320, 240), Rgb565::new(0, 63, 0)), // off panel
        Pixel(Point::new(-3, -4), Rgb565::new(0, 0, 31)),   // off panel
    ])
    .unwrap();
    t.fill_solid(&rect(310, 230, 30, 30), Rgb565::new(31, 63, 31))
        .unwrap();
    t.fill_solid(&rect(0, 0, 4, 0), Rgb565::new(1, 2, 3))
        .unwrap();
    let want = reference(&[
        Rec::Pixel(319, 239, 0xF800),
        Rec::Pixel(320, 240, 0x07E0),
        Rec::Pixel(-3, -4, 0x001F),
        Rec::Solid(310, 230, 30, 30, 0xFFFF),
        Rec::Solid(0, 0, 4, 0, (1 << 11) | (2 << 5) | 3),
    ]);
    assert_eq!(t.hash(), want);
}

#[test]
fn golden_values() {
    let hash = |f: &dyn Fn(&mut HashTarget<FrameBuffer>)| {
        let mut fb = FrameBuffer::new();
        let mut t = HashTarget::new(&mut fb);
        f(&mut t);
        t.hash()
    };
    // Nothing drawn: the FNV-1a offset basis.
    assert_eq!(hash(&|_| {}), 0x811c_9dc5);
    // One pixel, one clear, one empty fill: pinned so a change of the
    // definition (tag, field order, width, endianness) fails here.
    let p = hash(&|t| {
        t.draw_iter([Pixel(Point::new(1, 2), BinaryColor::On)])
            .unwrap()
    });
    let k = hash(&|t| t.clear(BinaryColor::On).unwrap());
    let s = hash(&|t| t.fill_solid(&rect(0, 0, 0, 0), BinaryColor::Off).unwrap());
    assert_eq!(p, reference(&[Rec::Pixel(1, 2, 1)]));
    assert_eq!(k, reference(&[Rec::Clear(1)]));
    assert_eq!(s, reference(&[Rec::Solid(0, 0, 0, 0, 0)]));
    assert_eq!((p, k, s), GOLDEN);
}

// Pixel (1,2) on, clear(On), empty fill_solid(Off); each also equals the independent reference.
const GOLDEN: (u32, u32, u32) = (0x480e_fcfd, 0x344c_a43b, 0xe760_f7c2);

#[test]
fn scenario_hash_and_frame_agree_with_direct_render() {
    let s = FRDM_MCXA153.standard[0];

    let mut direct = FrameBuffer::new();
    assert!(draw_scenario(&FRDM_MCXA153, &s, &mut direct));

    let mut via = FrameBuffer::new();
    let mut t = HashTarget::new(&mut via);
    assert!(draw_scenario(&FRDM_MCXA153, &s, &mut t));
    let h1 = t.hash();

    // Hashing is transparent: the same frame results.
    assert_eq!(via.fnv(), direct.fnv());
    assert_eq!(via.bytes(), direct.bytes());
    assert!(direct.lit() > 0);

    // Deterministic: a second render gives the same draw hash.
    let mut again = FrameBuffer::new();
    let mut t = HashTarget::new(&mut again);
    assert!(draw_scenario(&FRDM_MCXA153, &s, &mut t));
    assert_eq!(t.hash(), h1);
}
