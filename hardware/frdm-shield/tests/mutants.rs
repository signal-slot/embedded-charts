//! Kills the mutants that `cargo mutants` found surviving `layout.rs`. The
//! expected geometry is the README's, written out here rather than taken from
//! the crate's constants.

use chart_bench::FrameBuffer;
use embedded_graphics::{
    geometry::Size, pixelcolor::Rgb565, prelude::*, primitives::Rectangle, Pixel,
};
use frdm_shield::draw_frame;
use std::convert::Infallible;

/// Counts how often each panel pixel is written; off-panel writes are ignored.
struct Writes(Vec<u32>);

impl Writes {
    fn hit(&mut self, p: Point) {
        if (0..320).contains(&p.x) && (0..240).contains(&p.y) {
            self.0[(p.y * 320 + p.x) as usize] += 1;
        }
    }
}

impl OriginDimensions for Writes {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for Writes {
    type Color = Rgb565;
    type Error = Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Infallible> {
        it.into_iter().for_each(|Pixel(p, _)| self.hit(p));
        Ok(())
    }
    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Infallible> {
        area.points().for_each(|p| self.hit(p));
        Ok(())
    }
    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Infallible> {
        area.points().zip(colors).for_each(|(p, _)| self.hit(p));
        Ok(())
    }
}

/// The frame area is streamed once. A margin fill that reaches into it gives
/// the same final picture, but blanks those rows of the panel before every
/// frame, and leaves them black if a later write fails.
#[test]
fn frame_area_is_written_only_by_the_blit() {
    let mut w = Writes(vec![0; 320 * 240]);
    draw_frame(&mut w, &FrameBuffer::new(), b"x").unwrap();
    for y in 64..192 {
        for x in 32..288 {
            assert_eq!(w.0[y * 320 + x], 1, "{x},{y}");
        }
    }
}
