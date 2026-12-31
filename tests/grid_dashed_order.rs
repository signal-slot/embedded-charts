//! The order of `GridBuilder::dashed()` against the other builder calls.
//!
//! `build()` hands the system style down to the child grids, so `dashed()` may
//! come before or after they are set, and `style()` replaces an earlier
//! `dashed()`. All comparisons are of drawn pixels.

#![cfg(feature = "line")]

use embedded_charts::grid::{GridBuilder, GridSpacing, GridStyle, GridSystem, MajorGridStyle};
use embedded_charts::style::LineStyle;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 128;
const H: usize = 96;
const BG: Rgb565 = Rgb565::new(1, 2, 3);

#[derive(PartialEq)]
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

fn empty() -> GridBuilder<Rgb565> {
    GridBuilder::new()
}

fn horizontal(builder: GridBuilder<Rgb565>) -> GridBuilder<Rgb565> {
    builder.horizontal_linear(GridSpacing::Pixels(32))
}

fn vertical(builder: GridBuilder<Rgb565>) -> GridBuilder<Rgb565> {
    builder.vertical_linear(GridSpacing::Pixels(32))
}

fn both(builder: GridBuilder<Rgb565>) -> GridBuilder<Rgb565> {
    vertical(horizontal(builder))
}

/// A system style that differs from the default one and from the dashed one.
fn red() -> GridStyle<Rgb565> {
    let mut style = GridStyle::new();
    style.major = MajorGridStyle::new(LineStyle::solid(Rgb565::RED));
    style
}

/// Asserts that `dashed` draws some, but not all, of the pixels of `solid` and
/// no others.
fn assert_gaps_in(dashed: &Fb, solid: &Fb) {
    let count = |fb: &Fb| fb.px.iter().filter(|&&p| p != BG).count();
    assert!(count(dashed) > 0);
    assert!(count(dashed) < count(solid), "dashed must have gaps");
    assert!(
        dashed
            .px
            .iter()
            .zip(&solid.px)
            .all(|(&d, &s)| d == BG || s != BG),
        "dashed must not leave the solid lines"
    );
}

#[test]
fn dashed_before_or_after_the_grids_draws_the_same() {
    let solid = render(&both(empty()).build());
    let before = render(&both(empty().dashed()).build());
    let between = render(&vertical(horizontal(empty()).dashed()).build());
    let after = render(&both(empty()).dashed().build());

    assert_gaps_in(&after, &solid);
    assert!(before == after);
    assert!(between == after);

    // Each grid is dashed, not only one of them.
    for one in [horizontal, vertical] {
        let dashed = render(&one(empty()).dashed().build());
        assert_gaps_in(&dashed, &render(&one(empty()).build()));
        assert!(dashed
            .px
            .iter()
            .zip(&after.px)
            .all(|(&d, &a)| d == BG || a == d));
    }
}

#[test]
fn style_after_dashed_replaces_it() {
    // The grids draw in the last style given, whatever `dashed()` set before.
    for style in [GridStyle::new(), GridStyle::dashed(), red()] {
        let expected = render(&both(empty()).style(style.clone()).build());
        let before_grids = render(&both(empty().dashed().style(style.clone())).build());
        let after_grids = render(&both(empty()).dashed().style(style).build());
        assert!(before_grids == expected);
        assert!(after_grids == expected);
    }
    let undone = render(&both(empty()).dashed().style(GridStyle::new()).build());
    assert!(undone == render(&both(empty()).build()));
    let solid_red = render(&both(empty()).dashed().style(red()).build());
    assert!(solid_red.px.iter().all(|&p| p == BG || p == Rgb565::RED));
}

#[test]
fn dashed_after_style_replaces_it() {
    let dashed = render(&both(empty()).dashed().build());
    assert_gaps_in(&dashed, &render(&both(empty()).build()));

    let before_grids = render(&both(empty().style(red()).dashed()).build());
    let after_grids = render(&both(empty()).style(red()).dashed().build());
    assert!(before_grids == dashed);
    assert!(after_grids == dashed);
}

#[test]
fn dashed_with_only_one_grid_set() {
    for one in [horizontal, vertical] {
        let solid = render(&one(empty()).build());
        let before = render(&one(empty().dashed()).build());
        let after = render(&one(empty()).dashed().build());

        // Gaps in the set grid's lines, and nothing from the unset one.
        assert_gaps_in(&after, &solid);
        assert!(before == after);
    }
}
