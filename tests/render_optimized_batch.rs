//! Batch mode of the optimized renderers must draw every pixel: batch output
//! == plain output == embedded-graphics primitives drawn directly.

use embedded_charts::render::{EPaperRenderer, OLEDRenderer, OptimizedRenderer, TFTRenderer};
use embedded_graphics::{
    mock_display::{ColorMapping, MockDisplay},
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};

fn lines() -> [(Point, Point); 6] {
    [
        (Point::new(2, 3), Point::new(30, 3)),  // horizontal
        (Point::new(5, 1), Point::new(5, 40)),  // vertical (OLED column)
        (Point::new(8, 10), Point::new(8, 17)), // vertical, one 8-pixel column
        (Point::new(1, 1), Point::new(25, 20)), // diagonal
        (Point::new(40, 30), Point::new(33, 12)),
        (Point::new(0, 50), Point::new(20, 50)),
    ]
}

fn rects() -> [Rectangle; 4] {
    [
        Rectangle::new(Point::new(3, 4), Size::new(8, 5)), // small (<= 8 wide)
        Rectangle::new(Point::new(20, 20), Size::new(3, 12)),
        Rectangle::new(Point::new(30, 30), Size::new(20, 15)), // large
        Rectangle::new(Point::new(1, 41), Size::new(1, 1)),
    ]
}

fn display<C: PixelColor + ColorMapping>() -> MockDisplay<C> {
    let mut d = MockDisplay::new();
    d.set_allow_overdraw(true);
    d.set_allow_out_of_bounds_drawing(true);
    d
}

// The renderers own their display and expose no accessor, so share it via a
// DrawTarget wrapper that borrows the MockDisplay mutably.
struct Borrowed<'a, C: PixelColor + ColorMapping>(&'a mut MockDisplay<C>);

impl<C: PixelColor + ColorMapping> OriginDimensions for Borrowed<'_, C> {
    fn size(&self) -> Size {
        self.0.size()
    }
}

impl<C: PixelColor + ColorMapping> DrawTarget for Borrowed<'_, C> {
    type Color = C;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<C>>>(&mut self, p: I) -> Result<(), Self::Error> {
        self.0.draw_iter(p).unwrap();
        Ok(())
    }
}

fn run<C, F>(on: C, make: F)
where
    C: PixelColor + ColorMapping + core::fmt::Debug,
    F: for<'a> Fn(Borrowed<'a, C>) -> Box<dyn OptimizedRenderer<C> + 'a>,
{
    let mut plain = display::<C>();
    let mut batch = display::<C>();
    let mut reference = display::<C>();
    {
        let mut p = make(Borrowed(&mut plain));
        let mut b = make(Borrowed(&mut batch));
        for (s, e) in lines() {
            p.draw_line_optimized(s, e, on, 1).unwrap();
            Line::new(s, e)
                .into_styled(PrimitiveStyle::with_stroke(on, 1))
                .draw(&mut reference)
                .unwrap();
        }
        for r in rects() {
            p.draw_filled_rect_optimized(r, on).unwrap();
            r.into_styled(PrimitiveStyle::with_fill(on))
                .draw(&mut reference)
                .unwrap();
        }
        b.begin_batch();
        for (s, e) in lines() {
            b.draw_line_optimized(s, e, on, 1).unwrap();
        }
        for r in rects() {
            b.draw_filled_rect_optimized(r, on).unwrap();
        }
        b.end_batch();
    }
    assert_eq!(plain, reference, "plain != embedded-graphics");
    assert_eq!(batch, plain, "batch != plain");
    assert!(plain.affected_area().size.width > 0);
}

#[test]
fn oled_batch_matches_plain_and_eg() {
    run::<BinaryColor, _>(BinaryColor::On, |d| Box::new(OLEDRenderer::new(d)));
}

#[test]
fn tft_batch_matches_plain_and_eg() {
    run::<Rgb565, _>(Rgb565::RED, |d| Box::new(TFTRenderer::new(d)));
}

#[test]
fn epaper_batch_matches_plain_and_eg() {
    run::<BinaryColor, _>(BinaryColor::On, |d| Box::new(EPaperRenderer::new(d)));
}
