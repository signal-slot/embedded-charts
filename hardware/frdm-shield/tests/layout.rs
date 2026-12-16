use chart_bench::FrameBuffer;
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{BinaryColor, Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};
use frdm_shield::*;
use std::convert::Infallible;

struct Mem {
    px: Vec<Rgb565>,
    contiguous: Vec<Rectangle>,
}

impl Mem {
    fn new() -> Self {
        Mem {
            px: vec![Rgb565::new(1, 2, 3); (WIDTH * HEIGHT) as usize],
            contiguous: vec![],
        }
    }
    fn at(&self, x: u32, y: u32) -> Rgb565 {
        self.px[(y * WIDTH + x) as usize]
    }
}

impl OriginDimensions for Mem {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for Mem {
    type Color = Rgb565;
    type Error = Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, c) in it {
            if (0..WIDTH as i32).contains(&p.x) && (0..HEIGHT as i32).contains(&p.y) {
                self.px[(p.y as u32 * WIDTH + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        for p in area.points() {
            self.px[(p.y as u32 * WIDTH + p.x as u32) as usize] = color;
        }
        Ok(())
    }
    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Infallible> {
        self.contiguous.push(*area);
        let mut it = colors.into_iter();
        for p in area.points() {
            self.px[(p.y as u32 * WIDTH + p.x as u32) as usize] = it.next().unwrap();
        }
        assert!(it.next().is_none(), "{area:?}");
        Ok(())
    }
}

fn sample() -> FrameBuffer {
    let mut fb = FrameBuffer::new();
    fb.draw_iter(
        [(0, 0), (127, 63), (5, 7), (64, 32)]
            .map(|(x, y)| Pixel(Point::new(x, y), BinaryColor::On)),
    )
    .unwrap();
    fb
}

fn strip_lit(m: &Mem) -> usize {
    (0..STRIP_H)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .filter(|&(x, y)| m.at(x, y) != OFF)
        .count()
}

#[test]
fn buffer_pixels_map_to_2x2_blocks() {
    let fb = sample();
    let mut m = Mem::new();
    draw_frame(&mut m, &fb, b"x").unwrap();
    for y in 0..64u32 {
        for x in 0..128u32 {
            let want = if matches!((x, y), (0, 0) | (127, 63) | (5, 7) | (64, 32)) {
                ON
            } else {
                OFF
            };
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                assert_eq!(m.at(32 + 2 * x + dx, 64 + 2 * y + dy), want, "{x},{y}");
            }
        }
    }
}

#[test]
fn margins_are_black() {
    let mut m = Mem::new();
    draw_frame(&mut m, &sample(), b"x").unwrap();
    for y in 16..HEIGHT {
        for x in 0..WIDTH {
            let inside = (32..288).contains(&x) && (64..192).contains(&y);
            if !inside {
                assert_eq!(m.at(x, y), OFF, "{x},{y}");
            }
        }
    }
}

#[test]
fn one_fill_contiguous_over_the_blit() {
    let mut m = Mem::new();
    draw_frame(&mut m, &sample(), b"x").unwrap();
    assert_eq!(
        m.contiguous,
        vec![Rectangle::new(Point::new(32, 64), Size::new(256, 128))]
    );
    assert_eq!(BLIT, m.contiguous[0]);
}

#[test]
fn strip_text_follows_the_name() {
    let fb = sample();
    let (mut a, mut b, mut c) = (Mem::new(), Mem::new(), Mem::new());
    draw_frame(&mut a, &fb, b"line").unwrap();
    draw_frame(&mut b, &fb, b"pie").unwrap();
    draw_frame(&mut c, &fb, b"line").unwrap();
    assert!(strip_lit(&a) > 0);
    assert_ne!(a.px, b.px);
    assert_eq!(a.px, c.px);
    // Only white text on black in the strip.
    for x in 0..WIDTH {
        assert!([OFF, TEXT].contains(&a.at(x, 5)));
    }
}

#[test]
fn strip_text_matches_framebuffer_values() {
    // Render the expected text on its own and compare the strip.
    use embedded_graphics::{
        mono_font::{ascii::FONT_6X10, MonoTextStyle},
        text::Text,
    };
    let fb = sample();
    let mut m = Mem::new();
    draw_frame(&mut m, &fb, b"line-1").unwrap();
    let s = format!("line-1 fnv={:08x} lit={}", fb.fnv(), fb.lit());
    let mut e = Mem::new();
    e.fill_solid(
        &Rectangle::new(Point::zero(), Size::new(WIDTH, STRIP_H)),
        OFF,
    )
    .unwrap();
    Text::new(&s, Point::new(4, 11), MonoTextStyle::new(&FONT_6X10, TEXT))
        .draw(&mut e)
        .unwrap();
    for y in 0..STRIP_H {
        for x in 0..WIDTH {
            assert_eq!(m.at(x, y), e.at(x, y), "{x},{y}");
        }
    }
}

#[test]
fn long_names_are_truncated_to_the_strip() {
    let fb = sample();
    let mut m = Mem::new();
    let long = [b'W'; 200];
    draw_frame(&mut m, &fb, &long).unwrap();
    // The tail stays; the name gives way.
    let tail = format!(" fnv={:08x} lit={}", fb.fnv(), fb.lit());
    let s = format!("{}{}", "W".repeat(53 - tail.len()), tail);
    assert_eq!(s.len(), 53);
    let mut e = Mem::new();
    e.fill_solid(
        &Rectangle::new(Point::zero(), Size::new(WIDTH, STRIP_H)),
        OFF,
    )
    .unwrap();
    use embedded_graphics::{
        mono_font::{ascii::FONT_6X10, MonoTextStyle},
        text::Text,
    };
    Text::new(&s, Point::new(4, 11), MonoTextStyle::new(&FONT_6X10, TEXT))
        .draw(&mut e)
        .unwrap();
    for y in 0..STRIP_H {
        for x in 0..WIDTH {
            assert_eq!(m.at(x, y), e.at(x, y), "{x},{y}");
        }
    }
}

#[test]
fn boot_pattern() {
    let mut m = Mem::new();
    draw_boot(&mut m).unwrap();
    let sq = |x0: u32, y0: u32, c: Rgb565| {
        for y in y0..y0 + 12 {
            for x in x0..x0 + 12 {
                assert_eq!(m.at(x, y), c, "{x},{y}");
            }
        }
    };
    sq(0, 0, Rgb565::RED);
    sq(308, 0, Rgb565::GREEN);
    sq(308, 228, Rgb565::BLUE);
    sq(0, 228, Rgb565::YELLOW);
    // Border: 2 px wide, outside the squares.
    for i in 12..228 {
        for k in 0..2 {
            assert_eq!(m.at(k, i), Rgb565::WHITE);
            assert_eq!(m.at(319 - k, i), Rgb565::WHITE);
        }
    }
    for i in 12..308 {
        for k in 0..2 {
            assert_eq!(m.at(i, 239 - k), Rgb565::WHITE);
        }
        assert_eq!(m.at(i, 0), Rgb565::WHITE);
        assert_eq!(m.at(i, 1), Rgb565::WHITE);
    }
    // Inside the border and below the strip it is black.
    assert_eq!(m.at(2, 100), OFF);
    assert_eq!(m.at(160, 120), OFF);
    assert_eq!(m.at(12, 227), OFF);
    // Strip text drawn, none under the squares.
    assert!((16..304).any(|x| (2..14).any(|y| m.at(x, y) == TEXT)));
}
