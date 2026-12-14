//! `GridBuilder::dashed()` must reach the renderer and draw gaps.
//!
//! The existing segment code (`DefaultGridRenderer::draw_dashed_line`) draws
//! 8-long dashes and 4-long gaps. The expected gap positions are pinned from
//! its output on a vertical line: the first dash ends at `LAST_ON`, the gap
//! covers `GAP`, and the next dash starts right after. With `floating-point`
//! the unit vector comes out a hair under 1, so every cut lands one pixel
//! earlier than on the other backends.

#![cfg(feature = "line")]

use embedded_charts::grid::{GridBuilder, GridSpacing, GridSystem};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 128;
const H: usize = 96;
#[cfg(feature = "floating-point")]
const LAST_ON: usize = 7;
#[cfg(not(feature = "floating-point"))]
const LAST_ON: usize = 8;
const GAP: [usize; 3] = [LAST_ON + 1, LAST_ON + 2, LAST_ON + 3];

const BG: Rgb565 = Rgb565::new(1, 2, 3);

struct Fb {
    px: [Rgb565; W * H],
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.px[p.y as usize * W + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

fn render(grid: &GridSystem<Rgb565>) -> Fb {
    let mut fb = Fb { px: [BG; W * H] };
    let vp = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));
    grid.draw(vp, &mut fb).unwrap();
    fb
}

fn builder() -> GridBuilder<Rgb565> {
    GridBuilder::new().vertical_linear(GridSpacing::Pixels(32))
}

fn touched(fb: &Fb) -> usize {
    fb.px.iter().filter(|&&p| p != BG).count()
}

/// Columns of `fb` that contain any non-background pixel.
fn columns(fb: &Fb) -> Vec<usize> {
    (0..W)
        .filter(|&x| (0..H).any(|y| fb.px[y * W + x] != BG))
        .collect()
}

#[test]
fn dashed_differs_from_solid_and_has_gaps() {
    let solid = render(&builder().build());
    let dashed = render(&builder().dashed().build());

    assert!(touched(&solid) > 0);
    assert!(touched(&dashed) > 0);
    assert!(touched(&dashed) < touched(&solid), "dashed must have gaps");
    assert!(dashed.px != solid.px);

    let cols = columns(&dashed);
    assert!(!cols.is_empty());
    // Every grid column of the solid grid is dashed, none gains pixels.
    assert_eq!(cols, columns(&solid));
    for &x in &cols {
        let set = |y: usize| dashed.px[y * W + x] != BG;
        for y in 0..=LAST_ON {
            assert!(set(y), "x={x} y={y} should be inside the first dash");
        }
        for y in GAP {
            assert!(!set(y), "x={x} y={y} should be in the first gap");
        }
        assert!(set(LAST_ON + 4), "x={x} should start the second dash");
        // The solid grid has no gaps in the same column.
        assert!((0..H).all(|y| solid.px[y * W + x] != BG));
    }
}

#[test]
fn default_grid_is_unchanged_by_dashed_plumbing() {
    // Without dashed(), builder output keeps the solid default.
    let a = render(&builder().build());
    let b = render(&builder().minimal().build());
    assert!(touched(&a) > 0 && touched(&b) > 0);
    assert!((0..H).all(|y| a.px[y * W + columns(&a)[0]] != BG));
}
