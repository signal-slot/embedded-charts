//! Gaps a mutation survey found in the merged-rectangle drawing of circle
//! legend symbols and markers (`src/legend/symbol.rs`), at every size the
//! legend draws (0 to 256 px).
//!
//! - The other tests bound the `fill_solid` calls only up to 20 px, so a merge
//!   of equal rows that was lost for larger circles went unnoticed.
//! - The merge is shared with the marker outlines. Rows of the outlined
//!   diagonal cross can agree in their first span and differ later, but its
//!   pixels were checked only up to 15 px.

use embedded_charts::{
    legend::{
        types::{MarkerShape, MarkerStyle, SymbolShape},
        DefaultLegendEntry, LegendEntry, LegendEntryType, SymbolStyle,
    },
    style::LinePattern,
};
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Circle, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle, StrokeAlignment},
};

/// The colour of the symbol or marker; everything else is ignored.
const INK: Rgb565 = Rgb565::GREEN;
/// The largest size the legend draws.
const MAX: u32 = 256;
const N: usize = MAX as usize + 16;

/// The pixels in `INK` and the `fill_solid` calls that drew them.
struct Canvas {
    px: Vec<bool>,
    fills: usize,
}

impl Canvas {
    fn new() -> Self {
        Self {
            px: vec![false; N * N],
            fills: 0,
        }
    }

    fn get(&self, x: usize, y: usize) -> bool {
        self.px[y * N + x]
    }

    /// The fills needed when neighbouring rows with equal pixels are one
    /// rectangle per span.
    fn merged_fills(&self) -> usize {
        let mut fills = 0;
        let mut above: &[bool] = &[false; N];
        for row in self.px.chunks(N) {
            if row != above {
                fills += (0..N)
                    .filter(|&x| row[x] && (x == 0 || !row[x - 1]))
                    .count();
            }
            above = row;
        }
        fills
    }

    /// The pixels that have a 4-neighbour outside the picture's shape.
    fn edge(&self) -> Vec<bool> {
        let mut edge = vec![false; N * N];
        // The shape stays clear of the canvas border.
        for y in 1..N - 1 {
            for x in 1..N - 1 {
                edge[y * N + x] = self.get(x, y)
                    && !(self.get(x - 1, y)
                        && self.get(x + 1, y)
                        && self.get(x, y - 1)
                        && self.get(x, y + 1));
            }
        }
        edge
    }
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(N as u32, N as u32)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, color) in pixels {
            if color == INK {
                self.px[p.y as usize * N + p.x as usize] = true;
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        if color == INK {
            self.fills += 1;
            self.draw_iter(area.points().map(|p| Pixel(p, color)))?;
        }
        Ok(())
    }
}

fn bounds() -> Rectangle {
    Rectangle::new(Point::new(4, 4), Size::new_equal(MAX + 8))
}

/// The centre of [`bounds`].
fn center() -> Point {
    bounds().top_left + Point::new_equal((bounds().size.width / 2) as i32)
}

fn render(entry_type: LegendEntryType<Rgb565>) -> Canvas {
    let mut canvas = Canvas::new();
    DefaultLegendEntry::new("x", entry_type)
        .unwrap()
        .render_symbol(bounds(), &SymbolStyle::default(), &mut canvas)
        .unwrap();
    canvas
}

fn marked(shape: MarkerShape, size: u32, filled: bool) -> LegendEntryType<Rgb565> {
    LegendEntryType::Line {
        color: Rgb565::RED,
        width: 1,
        pattern: LinePattern::Solid,
        marker: Some(MarkerStyle::new(shape, INK, size, filled)),
    }
}

/// `circle` as `embedded-graphics` draws it, filled or with a 1-px inside
/// stroke.
fn reference(circle: Circle, filled: bool) -> Canvas {
    let style = if filled {
        PrimitiveStyle::with_fill(INK)
    } else {
        PrimitiveStyleBuilder::new()
            .stroke_color(INK)
            .stroke_width(1)
            .stroke_alignment(StrokeAlignment::Inside)
            .build()
    };
    let mut canvas = Canvas::new();
    circle.into_styled(style).draw(&mut canvas).unwrap();
    canvas
}

fn assert_merged(got: Canvas, expected: Canvas, what: &str) {
    assert!(got.px == expected.px, "{what}: other pixels");
    let max = expected.merged_fills();
    assert!(
        got.fills <= max,
        "{what}: {} fill_solid calls, at most {max}",
        got.fills
    );
}

#[test]
fn custom_circle_symbols_of_every_size_are_merged() {
    for size in 0..=MAX {
        let got = render(LegendEntryType::Custom {
            color: INK,
            shape: SymbolShape::Circle,
            size,
        });
        let expected = reference(Circle::with_center(center(), size), true);
        assert_merged(got, expected, &format!("symbol, size {size}"));
    }
}

#[test]
fn circle_markers_of_every_size_are_merged() {
    for size in 0..=MAX {
        let top_left = center() - Point::new_equal((size / 2) as i32);
        for filled in [true, false] {
            let got = render(marked(MarkerShape::Circle, size, filled));
            let expected = reference(Circle::new(top_left, size), filled);
            assert_merged(got, expected, &format!("marker {size}, filled {filled}"));
        }
    }
}

#[test]
fn an_outlined_cross_marker_of_every_size_is_the_edge_of_the_filled_one() {
    for size in 0..=MAX {
        let filled = render(marked(MarkerShape::Cross, size, true));
        let outline = render(marked(MarkerShape::Cross, size, false));
        assert!(outline.px == filled.edge(), "size {size}");
    }
}
