//! Failing example: `ChartRenderer::draw_grid` never returns when the grid
//! spacing has a zero width or height. See ../library-faults.md.
//!
//! Not part of any build. From the repository root, copy it next to the
//! library's tests, run it and remove the copy (any one backend will do):
//!
//! ```sh
//! cp tests/no-std-run/findings/library-faults/draw_grid_zero_spacing.rs tests/
//! cargo test --no-default-features --features fixed-point,line --test draw_grid_zero_spacing
//! rm tests/draw_grid_zero_spacing.rs
//! ```
//!
//! It ends even on the unfixed library: the target reports an error after 1000
//! draw calls, which stops the endless loop.

use embedded_charts::render::ChartRenderer;
use embedded_charts::style::LineStyle;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Draws nothing and gives up after 1000 calls (a 20 x 20 grid needs about 10).
struct Limited(u32);

impl OriginDimensions for Limited {
    fn size(&self) -> Size {
        Size::new(64, 64)
    }
}

impl DrawTarget for Limited {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I>(&mut self, _pixels: I) -> Result<(), ()>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0 += 1;
        if self.0 > 1000 {
            Err(())
        } else {
            Ok(())
        }
    }
}

fn assert_returns(spacing: Size) {
    let mut target = Limited(0);
    let result = ChartRenderer::draw_grid(
        Rectangle::new(Point::zero(), Size::new(20, 20)),
        spacing,
        &LineStyle::solid(Rgb565::WHITE),
        &mut target,
    );
    assert!(
        result.is_ok(),
        "spacing {spacing:?}: still drawing after {} calls",
        target.0 - 1
    );
}

#[test]
fn zero_width_spacing_ends() {
    assert_returns(Size::new(0, 5));
}

#[test]
fn zero_height_spacing_ends() {
    assert_returns(Size::new(5, 0));
}

#[test]
fn zero_spacing_ends() {
    assert_returns(Size::zero());
}
