//! `EPaperRenderer` with rectangles and lines at the limits of `i32`, in and
//! outside batch mode, on a display that clips fills as many drivers do.
//!
//! The display counts draw calls and pixels, so a draw that does not end fails.

mod robustness_support;

use embedded_charts::render::{EPaperRenderer, OptimizedRenderer};
use embedded_graphics::{
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};
use robustness_support::ClippingTarget;
use std::collections::HashSet;

const MIN: i32 = i32::MIN;
const MAX: i32 = i32::MAX;
const SIDE: i32 = 240;

type Lit = HashSet<(i32, i32)>;

/// A [`ClippingTarget`] that also notes the pixels it shows.
struct Screen<'a> {
    inner: ClippingTarget<BinaryColor>,
    lit: &'a mut Lit,
}

impl<'a> Screen<'a> {
    fn new(corner: Point, lit: &'a mut Lit) -> Self {
        let area = Rectangle::new(corner, Size::new_equal(SIDE as u32));
        Self {
            inner: ClippingTarget::new(area),
            lit,
        }
    }
}

impl Dimensions for Screen<'_> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl DrawTarget for Screen<'_> {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        let area = self.inner.bounding_box();
        let lit = &mut *self.lit;
        self.inner
            .draw_iter(pixels.into_iter().inspect(|Pixel(p, _)| {
                if area.contains(*p) {
                    lit.insert((p.x, p.y));
                }
            }))
    }

    fn fill_solid(&mut self, area: &Rectangle, color: BinaryColor) -> Result<(), Self::Error> {
        self.inner.fill_solid(area, color)?;
        let shown = area.intersection(&self.inner.bounding_box());
        self.lit.extend(shown.points().map(|p| (p.x, p.y)));
        Ok(())
    }
}

/// What the renderer shows on a display at `corner`.
fn shown(corner: Point, batch: bool, draw: impl Fn(&mut EPaperRenderer<Screen<'_>>)) -> Lit {
    let mut lit = Lit::new();
    {
        let mut renderer = EPaperRenderer::new(Screen::new(corner, &mut lit));
        if batch {
            renderer.begin_batch();
        }
        draw(&mut renderer);
        if batch {
            renderer.end_batch();
        }
    }
    lit
}

fn rects(corner: Point, batch: bool, rects: &[Rectangle]) -> Lit {
    shown(corner, batch, |r| {
        for &rect in rects {
            r.draw_filled_rect_optimized(rect, BinaryColor::On).unwrap();
        }
    })
}

fn line(corner: Point, batch: bool, start: (i32, i32), end: (i32, i32), width: u32) -> Lit {
    shown(corner, batch, |r| {
        r.draw_line_optimized(start.into(), end.into(), BinaryColor::On, width)
            .unwrap();
    })
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn block(x: core::ops::Range<i32>, y: core::ops::Range<i32>) -> Lit {
    x.flat_map(|x| y.clone().map(move |y| (x, y))).collect()
}

#[test]
fn a_rectangle_reaching_past_the_last_column_shows_its_visible_part() {
    let past = [rect(MAX - 5, 0, 10, 10)];
    for batch in [false, true] {
        assert_eq!(rects(Point::zero(), batch, &past), Lit::new());
        // The display ends before the last coordinate, which no fill can hold.
        let at_the_end = Point::new(MAX - SIDE, 0);
        assert_eq!(
            rects(at_the_end, batch, &past),
            block(MAX - 5..MAX, 0..10),
            "batch {batch}"
        );
        let endless = [rect(100, 20, u32::MAX, 10)];
        assert_eq!(
            rects(Point::zero(), batch, &endless),
            block(100..SIDE, 20..30),
            "batch {batch}"
        );
    }
}

#[test]
fn rectangles_at_both_ends_of_i32_are_drawn() {
    let ends = [
        rect(MIN, MIN, 10, 10),
        rect(MAX - 1, MAX - 1, 10, 10),
        rect(5, 5, 3, 3),
    ];
    for batch in [false, true] {
        assert_eq!(
            rects(Point::zero(), batch, &ends),
            block(5..8, 5..8),
            "batch {batch}"
        );
    }
}

#[test]
fn a_line_from_min_to_max_shows_the_diagonal() {
    let diagonal: Lit = (0..SIDE).map(|i| (i, i)).collect();
    for batch in [false, true] {
        let lit = line(Point::zero(), batch, (MIN, MIN), (MAX, MAX), 1);
        assert_eq!(lit, diagonal, "batch {batch}");
    }
}

#[test]
fn a_line_across_all_columns_shows_its_row() {
    for batch in [false, true] {
        for (start, end) in [((MIN, 5), (MAX, 5)), ((MAX, 5), (MIN, 5))] {
            let lit = line(Point::zero(), batch, start, end, 1);
            assert_eq!(lit, block(0..SIDE, 5..6), "batch {batch}");
        }
        // The same the other way up, and with a wider stroke
        let lit = line(Point::zero(), batch, (7, MIN), (7, MAX), 3);
        assert_eq!(lit, block(6..9, 0..SIDE), "batch {batch}");
    }
}

#[test]
fn lines_out_of_sight_draw_nothing_and_ordinary_ones_keep_their_pixels() {
    for batch in [false, true] {
        for (start, end) in [
            ((MIN, -50), (MAX, -50)),
            ((MAX - 1, 0), (MAX, 9)),
            ((MIN, MIN), (MIN, MAX)),
        ] {
            assert_eq!(line(Point::zero(), batch, start, end, 1), Lit::new());
        }
        // Partly off the display, and short or long enough for embedded-graphics
        for (start, end, width) in [
            ((-30, -7), (300, 101), 1),
            ((-30, 250), (260, -9), 6),
            ((-5000, -40), (5000, 260), 1),
            ((100, 100), (100, 100), 4),
        ] {
            let mut direct = Lit::new();
            Line::new(start.into(), end.into())
                .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, width))
                .draw(&mut Screen::new(Point::zero(), &mut direct))
                .unwrap();
            let lit = line(Point::zero(), batch, start, end, width);
            assert_eq!(lit, direct, "batch {batch}: {start:?} -> {end:?}");
            assert!(!direct.is_empty());
        }
    }
}
