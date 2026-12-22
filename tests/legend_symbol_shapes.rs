//! Custom legend symbols: every `SymbolShape` is drawn for real, by all four
//! legend entry types, with integer geometry (so these pins hold under every
//! math backend). Run with `--nocapture` to see the shapes and draw calls.

use embedded_charts::legend::{
    types::{CompactLegendEntry, CustomLegendEntry, StandardLegendEntry, SymbolShape},
    DefaultLegendEntry, LegendEntry, LegendEntryType, SymbolStyle,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const N: usize = 24;
const SHAPES: [SymbolShape; 6] = [
    SymbolShape::Circle,
    SymbolShape::Square,
    SymbolShape::Triangle,
    SymbolShape::Diamond,
    SymbolShape::Star,
    SymbolShape::Cross,
];
const ENTRIES: [&str; 4] = ["default", "standard", "compact", "custom"];

/// Pixel grid that counts the draw calls.
struct Grid {
    px: [[bool; N]; N],
    draw_iter: usize,
    fill_contiguous: usize,
    fill_solid: usize,
    outside: bool,
}

impl Grid {
    fn set(&mut self, p: Point) {
        if (0..N as i32).contains(&p.x) && (0..N as i32).contains(&p.y) {
            self.px[p.y as usize][p.x as usize] = true;
        } else {
            self.outside = true;
        }
    }

    fn calls(&self) -> usize {
        self.draw_iter + self.fill_contiguous + self.fill_solid
    }

    fn lit(&self) -> Vec<Point> {
        let mut out = Vec::new();
        for (y, row) in self.px.iter().enumerate() {
            for (x, _) in row.iter().enumerate().filter(|(_, &lit)| lit) {
                out.push(Point::new(x as i32, y as i32));
            }
        }
        out
    }

    /// The `size` x `size` box at `origin`, one string per row.
    fn dump(&self, origin: Point, size: u32) -> Vec<String> {
        (0..size as usize)
            .map(|y| {
                (0..size as usize)
                    .map(|x| {
                        if self.px[origin.y as usize + y][origin.x as usize + x] {
                            '#'
                        } else {
                            '.'
                        }
                    })
                    .collect()
            })
            .collect()
    }
}

impl OriginDimensions for Grid {
    fn size(&self) -> Size {
        Size::new(N as u32, N as u32)
    }
}

impl DrawTarget for Grid {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.draw_iter += 1;
        for Pixel(p, _) in pixels {
            self.set(p);
        }
        Ok(())
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error> {
        self.fill_contiguous += 1;
        for (p, _) in area.points().zip(colors) {
            self.set(p);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        self.fill_solid += 1;
        for p in area.points() {
            self.set(p);
        }
        Ok(())
    }
}

/// Renders one custom symbol with the entry type number `entry`.
fn render(entry: usize, shape: SymbolShape, size: u32, bounds: Rectangle) -> Grid {
    let ty = LegendEntryType::Custom {
        color: Rgb565::RED,
        shape,
        size,
    };
    let style = SymbolStyle::<Rgb565>::default();
    let mut g = Grid {
        px: [[false; N]; N],
        draw_iter: 0,
        fill_contiguous: 0,
        fill_solid: 0,
        outside: false,
    };
    match entry {
        0 => DefaultLegendEntry::new("x", ty)
            .unwrap()
            .render_symbol(bounds, &style, &mut g),
        1 => StandardLegendEntry::new("x", ty)
            .unwrap()
            .render_symbol(bounds, &style, &mut g),
        2 => CompactLegendEntry::new("x", ty)
            .unwrap()
            .render_symbol(bounds, &style, &mut g),
        _ => CustomLegendEntry::new("x", ty)
            .unwrap()
            .render_symbol(bounds, &style, &mut g),
    }
    .unwrap();
    g
}

fn bounds() -> Rectangle {
    Rectangle::new(Point::new(2, 2), Size::new(20, 20))
}

/// Top-left of the symbol box, the one the square fills.
fn box_origin(size: u32) -> Point {
    let half = (size / 2) as i32;
    Point::new(12 - half, 12 - half)
}

#[test]
fn all_six_shapes_differ_at_size_12_for_every_entry_type() {
    for (e, name) in ENTRIES.iter().enumerate() {
        let drawn: Vec<_> = SHAPES
            .iter()
            .map(|&s| render(e, s, 12, bounds()).lit())
            .collect();
        for a in 0..SHAPES.len() {
            for b in a + 1..SHAPES.len() {
                assert_ne!(
                    drawn[a], drawn[b],
                    "{name}: {:?} and {:?} draw the same pixels",
                    SHAPES[a], SHAPES[b]
                );
            }
        }
    }
}

#[test]
fn entry_types_draw_the_same_symbol() {
    for shape in SHAPES {
        for size in 0..=20 {
            let first = render(0, shape, size, bounds()).lit();
            for (e, name) in ENTRIES.iter().enumerate().skip(1) {
                assert_eq!(
                    first,
                    render(e, shape, size, bounds()).lit(),
                    "{name} {shape:?} size {size}"
                );
            }
        }
    }
}

#[test]
fn symbols_stay_inside_their_size_box() {
    for shape in SHAPES {
        for size in 0..=20u32 {
            // embedded-graphics places the box of an even circle one pixel
            // right and down of the square's; that is unchanged.
            let shift = if shape == SymbolShape::Circle && size > 0 {
                i32::from(size % 2 == 0)
            } else {
                0
            };
            let min = box_origin(size) + Point::new(shift, shift);
            for (e, name) in ENTRIES.iter().enumerate() {
                let g = render(e, shape, size, bounds());
                assert!(!g.outside, "{name} {shape:?} size {size}");
                for p in g.lit() {
                    let d = p - min;
                    assert!(
                        d.x >= 0 && d.y >= 0 && d.x < size as i32 && d.y < size as i32,
                        "{name} {shape:?} size {size}: {p:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn shapes_are_drawn_with_solid_spans() {
    for shape in [
        SymbolShape::Triangle,
        SymbolShape::Diamond,
        SymbolShape::Star,
        SymbolShape::Cross,
    ] {
        for size in [5, 8, 12, 16, 20] {
            let g = render(1, shape, size, bounds());
            assert_eq!(g.draw_iter + g.fill_contiguous, 0, "{shape:?} {size}");
            assert!(g.calls() <= size as usize, "{shape:?} {size}");
        }
    }
}

#[test]
fn draw_calls_per_shape() {
    // Calls at sizes 5, 8, 12 and 16, in `SHAPES` order.
    let mut calls = [[0usize; 4]; 6];
    for (i, shape) in SHAPES.into_iter().enumerate() {
        for (j, size) in [5, 8, 12, 16].into_iter().enumerate() {
            let g = render(1, shape, size, bounds());
            calls[i][j] = g.calls();
            println!(
                "{shape:?} size {size}: {} draw calls, {} pixels",
                g.calls(),
                g.lit().len()
            );
            // The even circle's box is shifted, see the box test.
            let shift = i32::from(shape == SymbolShape::Circle && size % 2 == 0);
            for row in g.dump(box_origin(size) + Point::new(shift, shift), size) {
                println!("  {row}");
            }
        }
    }
    assert_eq!(
        calls,
        [
            [5, 8, 12, 16],
            [1, 1, 1, 1],
            [3, 4, 6, 8],
            [5, 7, 11, 15],
            [5, 7, 10, 15],
            [3, 3, 3, 3],
        ]
    );
}

#[test]
fn shapes_at_size_12() {
    let expect: [(SymbolShape, [&str; 12]); 4] = [
        (
            SymbolShape::Triangle,
            [
                ".....##.....",
                ".....##.....",
                "....####....",
                "....####....",
                "...######...",
                "...######...",
                "..########..",
                "..########..",
                ".##########.",
                ".##########.",
                "############",
                "############",
            ],
        ),
        (
            SymbolShape::Diamond,
            [
                ".....##.....",
                "....####....",
                "...######...",
                "..########..",
                ".##########.",
                "############",
                "############",
                ".##########.",
                "..########..",
                "...######...",
                "....####....",
                ".....##.....",
            ],
        ),
        (
            SymbolShape::Star,
            [
                ".....##.....",
                ".....##.....",
                ".....##.....",
                "....####....",
                ".##########.",
                ".##########.",
                "..########..",
                "...######...",
                "...######...",
                "..########..",
                "..###..###..",
                "..#......#..",
            ],
        ),
        (
            SymbolShape::Cross,
            [
                "....####....",
                "....####....",
                "....####....",
                "....####....",
                "############",
                "############",
                "############",
                "############",
                "....####....",
                "....####....",
                "....####....",
                "....####....",
            ],
        ),
    ];
    for (shape, rows) in expect {
        let g = render(1, shape, 12, bounds());
        assert_eq!(g.dump(box_origin(12), 12), rows, "{shape:?}");
    }
}

#[test]
fn new_shapes_are_mirror_symmetric() {
    for shape in &SHAPES[2..] {
        for size in 1..=20 {
            let rows = render(1, *shape, size, bounds()).dump(box_origin(size), size);
            for row in rows {
                assert!(row.chars().eq(row.chars().rev()), "{shape:?} {size} {row}");
            }
        }
    }
}

#[test]
fn below_five_pixels_the_new_shapes_are_the_square() {
    for size in 0..5 {
        let square = render(1, SymbolShape::Square, size, bounds()).lit();
        for shape in &SHAPES[2..] {
            for (e, name) in ENTRIES.iter().enumerate() {
                assert_eq!(
                    render(e, *shape, size, bounds()).lit(),
                    square,
                    "{name} {shape:?} size {size}"
                );
            }
        }
    }
}

#[test]
fn huge_sizes_and_extreme_coordinates_do_not_panic() {
    let style = SymbolStyle::<Rgb565>::default();
    for b in [
        Rectangle::new(Point::new(i32::MIN, i32::MAX), Size::new(u32::MAX, 1)),
        Rectangle::new(
            Point::new(i32::MAX, i32::MAX),
            Size::new(u32::MAX, u32::MAX),
        ),
        Rectangle::new(Point::new((1 << 28) - 200, -(1 << 28)), Size::new(300, 300)),
        Rectangle::new(Point::zero(), Size::new(u32::MAX, u32::MAX)),
        Rectangle::new(Point::zero(), Size::new(300, 300)),
    ] {
        for shape in SHAPES {
            let mut g = Grid {
                px: [[false; N]; N],
                draw_iter: 0,
                fill_contiguous: 0,
                fill_solid: 0,
                outside: false,
            };
            StandardLegendEntry::new(
                "x",
                LegendEntryType::Custom {
                    color: Rgb565::RED,
                    shape,
                    size: u32::MAX,
                },
            )
            .unwrap()
            .render_symbol(b, &style, &mut g)
            .unwrap();
        }
    }
}
