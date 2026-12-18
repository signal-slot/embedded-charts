//! Draw calls and pixel output of dashed, dotted and dash-dot grid lines.
//!
//! Axis-aligned dashes are drawn as `fill_solid` rectangles; dots stay
//! circles. Each scenario renders a horizontal and a vertical grid through a
//! target that counts `draw_iter` / `fill_contiguous` / `fill_solid` calls and
//! keeps a frame buffer. The FNV-1a hash of the frame buffer is pinned; the
//! one-pixel cut shift of the `floating-point` backend (see `grid_dashed.rs`)
//! gives it its own pins. Numbers are printed with `--nocapture`.

#![allow(dead_code, unused_imports)]

use embedded_charts::grid::{types::LinearGrid, GridContainer, GridSpacing, GridStyle, GridSystem};
use embedded_charts::style::LinePattern;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 128;
const H: usize = 96;
const BG: Rgb565 = Rgb565::new(1, 2, 3);

#[derive(Debug, Default, Clone, Copy)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_contiguous_calls: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

struct Target {
    px: [Rgb565; W * H],
    counts: Counts,
}

impl Target {
    fn new() -> Self {
        Self {
            px: [BG; W * H],
            counts: Counts::default(),
        }
    }
    fn set(&mut self, x: i32, y: i32, c: Rgb565) {
        if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
            self.px[y as usize * W + x as usize] = c;
        }
    }
    fn hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for p in &self.px {
            for b in p.into_storage().to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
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
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.counts.draw_iter_calls += 1;
        for Pixel(p, c) in pixels {
            self.counts.draw_iter_pixels += 1;
            self.set(p.x, p.y, c);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.counts.fill_contiguous_calls += 1;
        for (p, c) in area.points().zip(colors) {
            self.set(p.x, p.y, c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        for p in area.points() {
            self.set(p.x, p.y, color);
        }
        Ok(())
    }
}

fn style(pattern: LinePattern, width: u32) -> GridStyle<Rgb565> {
    let mut s = GridStyle::<Rgb565>::new();
    s.major.line.line_style.color = Rgb565::new(30, 10, 5);
    s.major.line.line_style.width = width;
    s.major.line.line_style.pattern = pattern;
    s
}

fn render(pattern: LinePattern, width: u32, horizontal: bool, vertical: bool) -> Target {
    let mut grid = GridSystem::<Rgb565>::new();
    if horizontal {
        grid.set_horizontal_grid(GridContainer::Linear(
            LinearGrid::horizontal(GridSpacing::Pixels(24)).with_style(style(pattern, width)),
        ));
    }
    if vertical {
        grid.set_vertical_grid(GridContainer::Linear(
            LinearGrid::vertical(GridSpacing::Pixels(32)).with_style(style(pattern, width)),
        ));
    }
    let mut t = Target::new();
    grid.draw(
        Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
        &mut t,
    )
    .unwrap();
    t
}

/// (name, pattern, width, horizontal, vertical, hash on floating-point, hash otherwise)
type Case = (&'static str, LinePattern, u32, bool, bool, u64, u64);

const CASES: &[Case] = &[
    (
        "dashed h w1",
        LinePattern::Dashed,
        1,
        true,
        false,
        0x0e713d11bb5988b9,
        0x0e713d11bb5988b9,
    ),
    (
        "dashed v w1",
        LinePattern::Dashed,
        1,
        false,
        true,
        0xb725464af92eeeb5,
        0xe5b7e3f694c74eb5,
    ),
    (
        "dashed h+v w1",
        LinePattern::Dashed,
        1,
        true,
        true,
        0x80a48249f373cf48,
        0x1bbecc4651026f48,
    ),
    (
        "dashed h+v w2",
        LinePattern::Dashed,
        2,
        true,
        true,
        0xe46cf0e7004e0b31,
        0x970a8101ad6fe030,
    ),
    (
        "dashed h+v w3",
        LinePattern::Dashed,
        3,
        true,
        true,
        0x16d85be3503daf34,
        0xe250e4d7142a6855,
    ),
    (
        "dotted h+v w1",
        LinePattern::Dotted,
        1,
        true,
        true,
        0x501fbd4b0fe41a41,
        0x6b22579dcbef0901,
    ),
    (
        "dashdot h+v w1",
        LinePattern::DashDot,
        1,
        true,
        true,
        0xbb24ad16a72dc184,
        0x41e2f43907caeb40,
    ),
    (
        "dashdot h+v w2",
        LinePattern::DashDot,
        2,
        true,
        true,
        0x4fe761f7eeba6b28,
        0x939dc20f81d841b9,
    ),
];

#[test]
fn dashed_grid_pixels_and_draw_calls() {
    for &(name, pattern, w, h, v, hash_fp, hash_other) in CASES {
        let t = render(pattern, w, h, v);
        let c = t.counts;
        eprintln!(
            "{name}: hash={:#018x} draw_iter(calls={}, pixels={}) fill_contiguous(calls={}) fill_solid(calls={}, pixels={})",
            t.hash(),
            c.draw_iter_calls,
            c.draw_iter_pixels,
            c.fill_contiguous_calls,
            c.fill_solid_calls,
            c.fill_solid_pixels
        );
        // Axis-aligned dashes are `fill_solid` rectangles now (before: every
        // dash was a per-pixel `draw_iter` from a styled `Line`), the dots
        // already went through `fill_solid`, so no patterned grid line uses
        // `draw_iter` at all.
        assert_eq!(c.draw_iter_calls, 0, "{name}: draw_iter still used");
        assert_eq!(c.draw_iter_pixels, 0, "{name}: draw_iter still used");
        assert!(c.fill_solid_calls > 0, "{name}: no fills");
        #[cfg(feature = "floating-point")]
        let _ = hash_other;
        #[cfg(not(feature = "floating-point"))]
        let _ = hash_fp;
        #[cfg(feature = "floating-point")]
        assert_eq!(t.hash(), hash_fp, "{name}: pixels changed");
        #[cfg(not(feature = "floating-point"))]
        assert_eq!(t.hash(), hash_other, "{name}: pixels changed");
    }
}
