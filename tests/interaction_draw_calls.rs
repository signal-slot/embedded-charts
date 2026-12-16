//! Draw calls and pixels of `interaction::draw_highlight`.
//!
//! On a panel without a frame buffer every draw call costs a window set-up.
//! This test records the calls (printed with `--nocapture`) and an FNV-1a
//! hash of the resulting frame, so the markers can be drawn as fewer, larger
//! calls while the pixels stay identical, including at the target's edges.

#![cfg(feature = "interaction")]

use embedded_charts::data::point::Point2D;
use embedded_charts::interaction::{draw_highlight, HighlightStyle, HitResult};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

const W: u32 = 40;
const H: u32 = 40;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

/// Frame buffer that also counts calls. Each pixel records how often it was
/// written (saturating), so overdraw shows up in the hash.
struct Target {
    frame: [u8; (W * H) as usize],
    counts: Counts,
}

impl Target {
    fn new() -> Self {
        Self {
            frame: [0; (W * H) as usize],
            counts: Counts::default(),
        }
    }

    fn put(&mut self, p: Point) {
        if p.x >= 0 && p.y >= 0 && (p.x as u32) < W && (p.y as u32) < H {
            let i = (p.y as u32 * W + p.x as u32) as usize;
            self.frame[i] = self.frame[i].saturating_add(1);
        }
    }

    /// FNV-1a over the frame, where each byte is the write count of a pixel.
    fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in self.frame {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }
}

impl OriginDimensions for Target {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for Target {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        self.counts.draw_iter_calls += 1;
        for Pixel(p, _) in pixels {
            self.counts.draw_iter_pixels += 1;
            self.put(p);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = BinaryColor>,
    {
        self.counts.fill_contiguous_calls += 1;
        let bounds = Rectangle::new(Point::zero(), Size::new(W, H));
        for (p, _) in area.points().zip(colors) {
            self.counts.fill_contiguous_pixels += 1;
            if bounds.contains(p) {
                self.put(p);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: BinaryColor) -> Result<(), Self::Error> {
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += area.size.width as usize * area.size.height as usize;
        for p in area.points() {
            self.put(p);
        }
        Ok(())
    }
}

fn hit_at(x: i32, y: i32) -> HitResult {
    HitResult {
        series_index: 0,
        point_index: 0,
        point: Point2D::new(0.0, 0.0),
        screen_point: Point::new(x, y),
        distance_sq: 0,
    }
}

fn run(square: bool, size: u32, at: (i32, i32)) -> (Counts, u64) {
    let style = if square {
        HighlightStyle::square(BinaryColor::On, size)
    } else {
        HighlightStyle::crosshair(BinaryColor::On, size)
    };
    let mut t = Target::new();
    draw_highlight(&hit_at(at.0, at.1), &style, &mut t).unwrap();
    (t.counts, t.hash())
}

/// (square, size, centre, expected hash, expected counts as
/// [iter calls, iter px, contiguous calls, contiguous px, solid calls, solid px]).
type Case = (bool, u32, (i32, i32), u64, [usize; 6]);

#[test]
fn highlight_draw_calls_and_frames() {
    let cases: &[Case] = &[
        (false, 0, (20, 20), 0xb29c3438137cfb74, [0, 0, 0, 0, 1, 1]),
        (false, 0, (2, 1), 0x066e35ee59f77bac, [0, 0, 0, 0, 1, 1]),
        (false, 0, (38, 39), 0xa9447f0590db9cfc, [0, 0, 0, 0, 1, 1]),
        (false, 0, (-3, 20), 0xa947e50590de8025, [0, 0, 0, 0, 1, 1]),
        (false, 0, (60, 60), 0xa947e50590de8025, [0, 0, 0, 0, 1, 1]),
        (false, 1, (20, 20), 0x6ec1876d4f670ce0, [0, 0, 0, 0, 3, 5]),
        (false, 1, (2, 1), 0xf7e61f639d085b78, [0, 0, 0, 0, 3, 5]),
        (false, 1, (38, 39), 0x241103233daa1691, [0, 0, 0, 0, 3, 5]),
        (false, 1, (-3, 20), 0xa947e50590de8025, [0, 0, 0, 0, 3, 5]),
        (false, 1, (60, 60), 0xa947e50590de8025, [0, 0, 0, 0, 3, 5]),
        (false, 3, (20, 20), 0x7519179e31f6b18c, [0, 0, 0, 0, 3, 13]),
        (false, 3, (2, 1), 0x8088e184991d80c7, [0, 0, 0, 0, 3, 13]),
        (false, 3, (38, 39), 0xb2282ba4fcc998c3, [0, 0, 0, 0, 3, 13]),
        (false, 3, (-3, 20), 0xb80e9e8b540733a4, [0, 0, 0, 0, 3, 13]),
        (false, 3, (60, 60), 0xa947e50590de8025, [0, 0, 0, 0, 3, 13]),
        (false, 8, (20, 20), 0xdbe1cb4f5cb44ca4, [0, 0, 0, 0, 3, 33]),
        (false, 8, (2, 1), 0x5c33d0e86c88fb63, [0, 0, 0, 0, 3, 33]),
        (false, 8, (38, 39), 0x9e2cec5469d312f7, [0, 0, 0, 0, 3, 33]),
        (false, 8, (-3, 20), 0x03e54f711fe3a263, [0, 0, 0, 0, 3, 33]),
        (false, 8, (60, 60), 0xa947e50590de8025, [0, 0, 0, 0, 3, 33]),
        (true, 0, (20, 20), 0xb29c3438137cfb74, [0, 0, 0, 0, 1, 1]),
        (true, 0, (2, 1), 0x066e35ee59f77bac, [0, 0, 0, 0, 1, 1]),
        (true, 0, (38, 39), 0xa9447f0590db9cfc, [0, 0, 0, 0, 1, 1]),
        (true, 0, (-3, 20), 0xa947e50590de8025, [0, 0, 0, 0, 1, 1]),
        (true, 0, (60, 60), 0xa947e50590de8025, [0, 0, 0, 0, 1, 1]),
        (true, 1, (20, 20), 0x6db83107f0b8fe9d, [0, 0, 0, 0, 4, 8]),
        (true, 1, (2, 1), 0x06606ce15c63205d, [0, 0, 0, 0, 4, 8]),
        (true, 1, (38, 39), 0xc210c74b1ea33cc8, [0, 0, 0, 0, 4, 8]),
        (true, 1, (-3, 20), 0xa947e50590de8025, [0, 0, 0, 0, 4, 8]),
        (true, 1, (60, 60), 0xa947e50590de8025, [0, 0, 0, 0, 4, 8]),
        (true, 3, (20, 20), 0xb4b3001c1b813d2d, [0, 0, 0, 0, 4, 24]),
        (true, 3, (2, 1), 0x6f365779ce40a4a3, [0, 0, 0, 0, 4, 24]),
        (true, 3, (38, 39), 0x71602af64e6dd441, [0, 0, 0, 0, 4, 24]),
        (true, 3, (-3, 20), 0x45fb6be556f4dba4, [0, 0, 0, 0, 4, 24]),
        (true, 3, (60, 60), 0xa947e50590de8025, [0, 0, 0, 0, 4, 24]),
        (true, 8, (20, 20), 0xdb7b22496223fde5, [0, 0, 0, 0, 4, 64]),
        (true, 8, (2, 1), 0x610510bf6312ee83, [0, 0, 0, 0, 4, 64]),
        (true, 8, (38, 39), 0xef046f8b91406cf7, [0, 0, 0, 0, 4, 64]),
        (true, 8, (-3, 20), 0x133bee337fe64b5a, [0, 0, 0, 0, 4, 64]),
        (true, 8, (60, 60), 0xa947e50590de8025, [0, 0, 0, 0, 4, 64]),
    ];
    for &(square, size, at, hash, c) in cases {
        let (counts, h) = run(square, size, at);
        assert_eq!(h, hash, "hash square={square} size={size} at={at:?}");
        let got = [
            counts.draw_iter_calls,
            counts.draw_iter_pixels,
            counts.fill_contiguous_calls,
            counts.fill_contiguous_pixels,
            counts.fill_solid_calls,
            counts.fill_solid_pixels,
        ];
        assert_eq!(got, c, "counts square={square} size={size} at={at:?}");
    }
}
