//! Pixel and draw-call baseline for the error bar renderer.
//!
//! Frame hashes (FNV-1a over every lit pixel) pin the output; the counting
//! target pins how many draw calls it takes to produce it.
#![cfg(feature = "error-bars")]

use embedded_charts::chart::error_bar::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

const W: usize = 64;
const H: usize = 64;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

/// Framebuffer that also counts draw calls. No alloc.
struct Target {
    px: [bool; W * H],
    counts: Counts,
}

impl Target {
    fn new() -> Self {
        Self {
            px: [false; W * H],
            counts: Counts::default(),
        }
    }
    fn set(&mut self, p: Point) {
        if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
            self.px[p.y as usize * W + p.x as usize] = true;
        }
    }
    fn lit(&self) -> usize {
        self.px.iter().filter(|&&b| b).count()
    }
    fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut feed = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(0x100000001b3);
        };
        for y in 0..H {
            for x in 0..W {
                if self.px[y * W + x] {
                    feed(x as u64);
                    feed(y as u64);
                }
            }
        }
        h
    }
}

impl OriginDimensions for Target {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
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
        for Pixel(p, c) in pixels {
            self.counts.draw_iter_pixels += 1;
            if c == BinaryColor::On {
                self.set(p);
            }
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = BinaryColor>,
    {
        self.counts.fill_contiguous_calls += 1;
        let clipped = area.intersection(&self.bounding_box());
        let mut it = colors.into_iter();
        for p in area.points() {
            let Some(c) = it.next() else { break };
            if clipped.contains(p) {
                self.counts.fill_contiguous_pixels += 1;
                if c == BinaryColor::On {
                    self.set(p);
                }
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: BinaryColor) -> Result<(), Self::Error> {
        self.counts.fill_solid_calls += 1;
        let clipped = area.intersection(&self.bounding_box());
        for p in clipped.points() {
            self.counts.fill_solid_pixels += 1;
            if color == BinaryColor::On {
                self.set(p);
            }
        }
        Ok(())
    }
}

fn bounds() -> DataBounds<f32, f32> {
    DataBounds {
        min_x: 0.0,
        max_x: 4.0,
        min_y: 0.0,
        max_y: 4.0,
    }
}

fn pt(x: f32, y: f32, e: ErrorValue) -> ErrorPoint {
    ErrorPoint::new(Point2D::new(x, y), e)
}

#[derive(Clone, Copy)]
enum Kind {
    Vertical,
    Horizontal,
    Both,
    /// Whiskers run past the viewport edges; caps there are dropped.
    OffScreen,
}

fn run(kind: Kind, cap: u32, width: u32) -> (u64, usize, Counts) {
    let mut data = ErrorBarData::<8>::new();
    match kind {
        Kind::Vertical => {
            data.push(pt(1.0, 2.0, ErrorValue::symmetric(1.0))).unwrap();
            data.push(pt(3.0, 1.5, ErrorValue::asymmetric(0.5, 1.5)))
                .unwrap();
        }
        Kind::Horizontal => {
            data.push(pt(1.5, 1.0, ErrorValue::symmetric(0.0).with_x(1.0)))
                .unwrap();
            data.push(pt(
                2.5,
                3.0,
                ErrorValue::symmetric(0.0).with_x_asymmetric(0.5, 1.0),
            ))
            .unwrap();
        }
        Kind::Both => {
            data.push(pt(2.0, 2.0, ErrorValue::symmetric(1.0).with_x(1.0)))
                .unwrap();
        }
        Kind::OffScreen => {
            data.push(pt(0.0, 0.5, ErrorValue::symmetric(3.0).with_x(2.0)))
                .unwrap();
            data.push(pt(4.0, 3.5, ErrorValue::symmetric(3.0).with_x(2.0)))
                .unwrap();
        }
    }
    let r = ErrorBarRenderer::<BinaryColor>::builder()
        .color(BinaryColor::On)
        .line_width(width)
        .cap_width(cap)
        .bounds(bounds())
        .build();
    let mut t = Target::new();
    r.draw(
        &data,
        Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
        &mut t,
    )
    .unwrap();
    (t.hash(), t.lit(), t.counts)
}

fn report(name: &str, r: &(u64, usize, Counts)) {
    eprintln!("{name}: hash={:#018x} lit={} {:?}", r.0, r.1, r.2);
}

// (name, kind, cap, width)
const CASES: [(&str, Kind, u32, u32); 18] = [
    ("vert_cap_w1", Kind::Vertical, 7, 1),
    ("vert_nocap_w1", Kind::Vertical, 0, 1),
    ("vert_cap_w3", Kind::Vertical, 7, 3),
    ("vert_nocap_w3", Kind::Vertical, 0, 3),
    ("horiz_cap_w1", Kind::Horizontal, 7, 1),
    ("horiz_nocap_w1", Kind::Horizontal, 0, 1),
    ("horiz_cap_w3", Kind::Horizontal, 7, 3),
    ("horiz_nocap_w3", Kind::Horizontal, 0, 3),
    ("both_cap_w1", Kind::Both, 7, 1),
    ("both_cap_w3", Kind::Both, 7, 3),
    ("off_cap_w1", Kind::OffScreen, 7, 1),
    ("off_nocap_w1", Kind::OffScreen, 0, 1),
    ("off_cap_w3", Kind::OffScreen, 7, 3),
    ("off_nocap_w3", Kind::OffScreen, 0, 3),
    ("both_cap_w2", Kind::Both, 6, 2),
    ("off_cap_w2", Kind::OffScreen, 6, 2),
    ("horiz_cap_w2", Kind::Horizontal, 6, 2),
    ("vert_cap_w4", Kind::Vertical, 8, 4),
];

/// (name, frame hash, lit pixels, draw_iter calls, draw_iter pixels, fill_solid calls, fill_solid pixels)
const EXPECTED: [(&str, u64, usize, usize, usize, usize, usize); 18] = [
    ("vert_cap_w1", 0xe0516b117f099843, 70, 0, 0, 6, 74),
    ("vert_nocap_w1", 0x9b6b4caad14774cb, 46, 0, 0, 2, 46),
    ("vert_cap_w3", 0x04324bf424b43217, 198, 0, 0, 6, 222),
    ("vert_nocap_w3", 0xdf414e5ca3095a97, 138, 0, 0, 2, 138),
    ("horiz_cap_w1", 0x45eba94688006a4e, 63, 0, 0, 12, 97),
    ("horiz_nocap_w1", 0xd3821ca32b412b9e, 39, 0, 0, 4, 41),
    ("horiz_cap_w3", 0xaa35bcb5e2141241, 177, 0, 0, 12, 291),
    ("horiz_nocap_w3", 0xac5f87350a30f26c, 117, 0, 0, 4, 123),
    ("both_cap_w1", 0x1fa289d9a988b386, 69, 0, 0, 6, 74),
    ("both_cap_w3", 0x643d1240971b1a26, 189, 0, 0, 6, 222),
    ("off_cap_w1", 0x12d0c39e7fab6e44, 184, 0, 0, 8, 190),
    ("off_nocap_w1", 0xd0ccc82ca7272660, 160, 0, 0, 4, 162),
    ("off_cap_w3", 0x35680a9034645d63, 528, 0, 0, 8, 570),
    ("off_nocap_w3", 0x9b3592c6c54986d4, 468, 0, 0, 4, 486),
    ("both_cap_w2", 0x4f46e34d3816e00d, 132, 0, 0, 6, 148),
    ("off_cap_w2", 0x1c0fcbd81273090b, 360, 0, 0, 8, 380),
    ("horiz_cap_w2", 0x586caf6ed2726b94, 122, 0, 0, 12, 194),
    ("vert_cap_w4", 0x6f517f8c767914dd, 288, 0, 0, 6, 328),
];

#[test]
fn error_bar_frames_and_draw_calls() {
    for (i, (name, kind, cap, width)) in CASES.iter().enumerate() {
        let (hash, lit, c) = run(*kind, *cap, *width);
        report(name, &(hash, lit, c));
        let e = EXPECTED[i];
        assert_eq!(e.0, *name);
        assert_eq!(hash, e.1, "{name}: frame hash");
        assert_eq!(lit, e.2, "{name}: lit pixels");
        assert_eq!(c.draw_iter_calls, e.3, "{name}: draw_iter calls");
        assert_eq!(c.draw_iter_pixels, e.4, "{name}: draw_iter pixels");
        assert_eq!(c.fill_solid_calls, e.5, "{name}: fill_solid calls");
        assert_eq!(c.fill_solid_pixels, e.6, "{name}: fill_solid pixels");
        assert_eq!(c.fill_contiguous_calls, 0, "{name}: fill_contiguous calls");
    }
}
