//! Line markers, line patterns and bar or pie borders of legend symbols, for all
//! four legend entry types. Integer geometry only, so the pins hold under every
//! math backend. Run with `--nocapture` to see the markers and draw calls.

use embedded_charts::{
    legend::{
        types::{
            CompactLegendEntry, CustomLegendEntry, MarkerShape, MarkerStyle, StandardLegendEntry,
        },
        DefaultLegendEntry, LegendEntry, LegendEntryType, SymbolStyle,
    },
    style::LinePattern,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const N: usize = 32;
const LINE: Rgb565 = Rgb565::RED;
const MARK: Rgb565 = Rgb565::GREEN;
const EDGE: Rgb565 = Rgb565::BLUE;
const SHAPES: [MarkerShape; 6] = [
    MarkerShape::Circle,
    MarkerShape::Square,
    MarkerShape::Triangle,
    MarkerShape::Diamond,
    MarkerShape::Cross,
    MarkerShape::Plus,
];
const ENTRIES: [&str; 4] = ["default", "standard", "compact", "custom"];

/// Pixel grid that counts the draw calls.
struct Grid {
    px: [[Option<Rgb565>; N]; N],
    draw_iter: usize,
    fill_contiguous: usize,
    fill_solid: usize,
    outside: bool,
}

impl Grid {
    fn new() -> Self {
        Self {
            px: [[None; N]; N],
            draw_iter: 0,
            fill_contiguous: 0,
            fill_solid: 0,
            outside: false,
        }
    }

    fn set(&mut self, p: Point, c: Rgb565) {
        if (0..N as i32).contains(&p.x) && (0..N as i32).contains(&p.y) {
            self.px[p.y as usize][p.x as usize] = Some(c);
        } else {
            self.outside = true;
        }
    }

    fn calls(&self) -> usize {
        self.draw_iter + self.fill_contiguous + self.fill_solid
    }

    fn of(&self, color: Rgb565) -> Vec<Point> {
        let mut out = Vec::new();
        for (y, row) in self.px.iter().enumerate() {
            for (x, _) in row.iter().enumerate().filter(|(_, &c)| c == Some(color)) {
                out.push(Point::new(x as i32, y as i32));
            }
        }
        out
    }

    /// The `size` pixels at `origin`: `#` marker, `-` line, `B` border.
    fn dump(&self, origin: Point, size: Size) -> Vec<String> {
        (0..size.height as usize)
            .map(|y| {
                (0..size.width as usize)
                    .map(
                        |x| match self.px[origin.y as usize + y][origin.x as usize + x] {
                            Some(MARK) => '#',
                            Some(LINE) => '-',
                            Some(EDGE) => 'B',
                            _ => '.',
                        },
                    )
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
        for Pixel(p, c) in pixels {
            self.set(p, c);
        }
        Ok(())
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error> {
        self.fill_contiguous += 1;
        for (p, c) in area.points().zip(colors) {
            self.set(p, c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fill_solid += 1;
        // Clip first: some tests fill areas billions of pixels wide.
        let mut clip = |start: i32, len: u32| {
            let end = start as i64 + len as i64;
            self.outside |= len > 0 && (start < 0 || end > N as i64);
            (start as i64).max(0)..end.min(N as i64)
        };
        let columns = clip(area.top_left.x, area.size.width);
        for y in clip(area.top_left.y, area.size.height) {
            for x in columns.clone() {
                self.px[y as usize][x as usize] = Some(color);
            }
        }
        Ok(())
    }
}

/// Renders one symbol with the entry type number `entry`.
fn draw<D>(entry: usize, ty: LegendEntryType<Rgb565>, bounds: Rectangle, target: &mut D)
where
    D: DrawTarget<Color = Rgb565>,
{
    let style = SymbolStyle::<Rgb565>::default();
    match entry {
        0 => DefaultLegendEntry::new("x", ty)
            .unwrap()
            .render_symbol(bounds, &style, target),
        1 => StandardLegendEntry::new("x", ty)
            .unwrap()
            .render_symbol(bounds, &style, target),
        2 => CompactLegendEntry::new("x", ty)
            .unwrap()
            .render_symbol(bounds, &style, target),
        _ => CustomLegendEntry::new("x", ty)
            .unwrap()
            .render_symbol(bounds, &style, target),
    }
    .unwrap();
}

fn render(entry: usize, ty: LegendEntryType<Rgb565>, bounds: Rectangle) -> Grid {
    let mut g = Grid::new();
    draw(entry, ty, bounds, &mut g);
    g
}

/// The symbol bounds the legend renderers use: 20 px wide, one line high.
/// The line symbol runs from x = 6 to x = 22 at y = 14, centre (14, 14).
fn bounds() -> Rectangle {
    Rectangle::new(Point::new(4, 6), Size::new(20, 16))
}

fn line(pattern: LinePattern, marker: Option<MarkerStyle<Rgb565>>) -> LegendEntryType<Rgb565> {
    LegendEntryType::Line {
        color: LINE,
        width: 2,
        pattern,
        marker,
    }
}

fn marked(shape: MarkerShape, size: u32, filled: bool) -> LegendEntryType<Rgb565> {
    line(
        LinePattern::Solid,
        Some(MarkerStyle::new(shape, MARK, size, filled)),
    )
}

/// The `size` x `size` marker box centred on the line symbol.
fn marker_box(size: u32) -> Rectangle {
    let half = (size / 2) as i32;
    Rectangle::new(Point::new(14 - half, 14 - half), Size::new_equal(size))
}

fn boxes(pie: bool, border_color: Option<Rgb565>, border_width: u32) -> LegendEntryType<Rgb565> {
    if pie {
        LegendEntryType::Pie {
            color: LINE,
            border_color,
            border_width,
        }
    } else {
        LegendEntryType::Bar {
            color: LINE,
            border_color,
            border_width,
        }
    }
}

#[test]
fn every_marker_changes_the_line_symbol_and_all_differ() {
    for (e, name) in ENTRIES.iter().enumerate() {
        let plain = render(e, line(LinePattern::Solid, None), bounds());
        for filled in [true, false] {
            let drawn: Vec<_> = SHAPES
                .iter()
                .map(|&s| render(e, marked(s, 9, filled), bounds()).of(MARK))
                .collect();
            for (a, shape) in SHAPES.iter().enumerate() {
                assert!(!drawn[a].is_empty(), "{name} {shape:?} {filled}");
                for b in a + 1..SHAPES.len() {
                    assert_ne!(drawn[a], drawn[b], "{name} {shape:?} {:?}", SHAPES[b]);
                }
            }
        }
        assert!(plain.of(MARK).is_empty());
    }
}

#[test]
fn entry_types_draw_the_same_symbol() {
    for shape in SHAPES {
        for filled in [true, false] {
            for size in 0..=18 {
                let first = render(0, marked(shape, size, filled), bounds());
                for (e, name) in ENTRIES.iter().enumerate().skip(1) {
                    let other = render(e, marked(shape, size, filled), bounds());
                    assert_eq!(first.px, other.px, "{name} {shape:?} {size} {filled}");
                }
            }
        }
    }
}

#[test]
fn an_outline_is_the_one_pixel_edge_of_the_filled_marker() {
    for shape in SHAPES {
        for size in 1..=15 {
            let filled = render(1, marked(shape, size, true), bounds()).of(MARK);
            let outline = render(1, marked(shape, size, false), bounds()).of(MARK);
            assert!(
                outline.iter().all(|p| filled.contains(p)),
                "{shape:?} {size}"
            );
            // The circle outline is the `embedded-graphics` inside stroke.
            if shape != MarkerShape::Circle {
                let edge: Vec<_> = filled
                    .iter()
                    .copied()
                    .filter(|&p| {
                        [(-1, 0), (1, 0), (0, -1), (0, 1)]
                            .iter()
                            .any(|&(x, y)| !filled.contains(&(p + Point::new(x, y))))
                    })
                    .collect();
                assert_eq!(outline, edge, "{shape:?} {size}");
            }
        }
        let filled = render(1, marked(shape, 9, true), bounds()).of(MARK);
        let outline = render(1, marked(shape, 9, false), bounds()).of(MARK);
        assert!(outline.len() < filled.len(), "{shape:?}");
    }
}

#[test]
fn cross_is_diagonal_and_plus_is_upright() {
    for size in [5, 9] {
        let b = marker_box(size);
        let top_left = b.top_left;
        let top_middle = b.top_left + Point::new(size as i32 / 2, 0);
        let cross = render(1, marked(MarkerShape::Cross, size, true), bounds()).of(MARK);
        let plus = render(1, marked(MarkerShape::Plus, size, true), bounds()).of(MARK);
        assert!(cross.contains(&top_left) && !cross.contains(&top_middle));
        assert!(plus.contains(&top_middle) && !plus.contains(&top_left));
    }
}

#[test]
fn markers_fill_their_box_and_stay_inside_the_symbol_bounds() {
    for b in [
        bounds(),
        Rectangle::new(Point::new(3, 5), Size::new(19, 11)),
        Rectangle::new(Point::new(3, 5), Size::new(12, 12)),
        Rectangle::new(Point::new(3, 5), Size::new(7, 16)),
    ] {
        let plain = render(1, line(LinePattern::Solid, None), b);
        for shape in SHAPES {
            for filled in [true, false] {
                for size in (0..=24).chain([1000, u32::MAX]) {
                    let g = render(1, marked(shape, size, filled), b);
                    let marker = g.of(MARK);
                    let limit = size.min(b.size.width).min(b.size.height);
                    assert_eq!(marker.is_empty(), limit == 0, "{shape:?} {size} {b:?}");
                    for &p in &marker {
                        assert!(b.contains(p), "{shape:?} {size} {filled} {p:?} {b:?}");
                    }
                    if let (Some(first), Some(last)) = (
                        marker.iter().map(|p| p.x).min(),
                        marker.iter().map(|p| p.x).max(),
                    ) {
                        assert!((last - first + 1) as u32 <= limit, "{shape:?} {size}");
                    }
                    // Outside the marker, the line is as without one.
                    for p in plain.of(LINE) {
                        assert!(marker.contains(&p) || g.of(LINE).contains(&p));
                    }
                }
            }
        }
    }
}

#[test]
fn markers_at_sizes_5_and_9() {
    let mut calls = [[[0usize; 2]; 2]; 6];
    for (i, shape) in SHAPES.into_iter().enumerate() {
        for (j, size) in [5, 9].into_iter().enumerate() {
            for (k, filled) in [true, false].into_iter().enumerate() {
                let g = render(1, marked(shape, size, filled), bounds());
                // One call of the total is the line.
                calls[i][j][k] = g.calls() - 1;
                println!(
                    "{shape:?} size {size} filled {filled}: {} marker draw calls",
                    calls[i][j][k]
                );
                let b = marker_box(size);
                let around = b.top_left - Point::new(2, 0);
                for row in g.dump(around, b.size + Size::new(4, 0)) {
                    println!("  {row}");
                }
                assert_eq!(g.draw_iter + g.fill_contiguous, 0, "{shape:?} {size}");
            }
        }
    }
    // [size 5, size 9], each [filled, outline], in `SHAPES` order.
    assert_eq!(
        calls,
        [
            [[5, 8], [9, 16]],
            [[1, 4], [1, 4]],
            [[3, 6], [5, 10]],
            [[5, 8], [9, 16]],
            [[9, 9], [15, 28]],
            [[3, 4], [3, 12]],
        ]
    );
}

#[test]
fn markers_at_size_9() {
    let rows = |shape, filled| {
        render(1, marked(shape, 9, filled), bounds()).dump(marker_box(9).top_left, Size::new(9, 9))
    };
    assert_eq!(
        rows(MarkerShape::Cross, true),
        [
            "##.....##",
            "###...###",
            ".###.###.",
            "..#####..",
            "---###---",
            "..#####..",
            ".###.###.",
            "###...###",
            "##.....##",
        ]
    );
    assert_eq!(
        rows(MarkerShape::Plus, false),
        [
            "...###...",
            "...#.#...",
            "...#.#...",
            "###...###",
            "#-------#",
            "###...###",
            "...#.#...",
            "...#.#...",
            "...###...",
        ]
    );
    assert_eq!(
        rows(MarkerShape::Circle, false),
        [
            "..#####..",
            ".##...##.",
            "##.....##",
            "#.......#",
            "#-------#",
            "#.......#",
            "##.....##",
            ".##...##.",
            "..#####..",
        ]
    );
}

/// The columns of the line symbol of `bounds()` that are lit, as `-` and `.`.
fn line_row(g: &Grid) -> String {
    g.dump(Point::new(6, 14), Size::new(17, 1)).remove(0)
}

#[test]
fn patterns_leave_gaps_in_the_symbol_line() {
    for (e, name) in ENTRIES.iter().enumerate() {
        for (pattern, want) in [
            (LinePattern::Solid, "-----------------"),
            (LinePattern::Dashed, "----..----..----."),
            (LinePattern::Dotted, "-..-..-..-..-..-."),
            (LinePattern::DashDot, "----..-..----..-."),
            (LinePattern::Custom, "-----------------"),
        ] {
            let g = render(e, line(pattern, None), bounds());
            assert_eq!(line_row(&g), want, "{name} {pattern:?}");
            assert_eq!(g.draw_iter + g.fill_contiguous, 0);
            assert_eq!(g.of(LINE).len(), want.matches('-').count());
        }
    }
}

#[test]
fn a_marker_covers_the_middle_of_a_patterned_line() {
    let marker = MarkerStyle::new(MarkerShape::Square, MARK, 5, true);
    let g = render(1, line(LinePattern::Dashed, Some(marker)), bounds());
    assert_eq!(line_row(&g), "----..#####.----.");
}

#[test]
fn very_long_patterned_lines_are_solid() {
    // 3 px of the width are not part of the line.
    let calls = |width| {
        let b = Rectangle::new(Point::new(0, 0), Size::new(width, 4));
        render(1, line(LinePattern::Dotted, None), b).calls()
    };
    assert_eq!(calls(259), 86);
    assert_eq!(calls(260), 1);
    assert_eq!(calls(u32::MAX), 1);
}

#[test]
fn borders_are_drawn_inside_the_rectangle() {
    // The 16 x 12 rectangle of `bounds()`.
    let rect = Rectangle::new(Point::new(6, 8), Size::new(16, 12));
    for pie in [false, true] {
        for (e, name) in ENTRIES.iter().enumerate() {
            let plain = render(e, boxes(pie, None, 0), bounds());
            assert_eq!(plain.of(LINE).len(), 16 * 12);
            for width in [1u32, 2, 5, 6, 7, u32::MAX] {
                let g = render(e, boxes(pie, Some(EDGE), width), bounds());
                // At most half of the 12 px height.
                let w = width.min(6);
                let inner = Rectangle::new(
                    rect.top_left + Point::new(w as i32, w as i32),
                    Size::new(16 - 2 * w, 12 - 2 * w),
                );
                for p in rect.points() {
                    let want = if inner.contains(p) { LINE } else { EDGE };
                    assert_eq!(
                        g.px[p.y as usize][p.x as usize],
                        Some(want),
                        "{name} pie {pie} width {width} {p:?}"
                    );
                }
                assert_eq!(g.of(LINE).len() + g.of(EDGE).len(), 16 * 12);
                assert_eq!(g.draw_iter + g.fill_contiguous, 0);
                assert!(g.calls() <= 5, "{name} {width}: {}", g.calls());
            }
        }
    }
}

#[test]
fn borders_stay_within_small_rectangles() {
    for w in 0..=6u32 {
        for h in 0..=6u32 {
            let b = Rectangle::new(Point::new(3, 3), Size::new(w, h));
            let plain = render(1, boxes(false, None, 0), b);
            let g = render(1, boxes(false, Some(EDGE), 1), b);
            let mut lit = g.of(LINE);
            lit.extend(g.of(EDGE));
            lit.sort_by_key(|p| (p.y, p.x));
            assert_eq!(lit, plain.of(LINE), "{w} x {h}");
            // Below 2 px there is no half to give to the border.
            assert_eq!(g.of(EDGE).is_empty(), w.min(h) < 2, "{w} x {h}");
        }
    }
}

#[test]
fn a_border_needs_both_a_colour_and_a_width() {
    for pie in [false, true] {
        for e in 0..ENTRIES.len() {
            let plain = render(e, boxes(pie, None, 0), bounds());
            for (color, width) in [(None, 3), (Some(EDGE), 0)] {
                let g = render(e, boxes(pie, color, width), bounds());
                assert_eq!(g.px, plain.px);
                assert_eq!(g.calls(), plain.calls());
            }
        }
    }
}

#[test]
fn extreme_coordinates_do_not_panic() {
    /// Accepts everything without looking at it.
    struct Sink;
    impl OriginDimensions for Sink {
        fn size(&self) -> Size {
            Size::new(N as u32, N as u32)
        }
    }
    impl DrawTarget for Sink {
        type Color = Rgb565;
        type Error = core::convert::Infallible;
        fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
            &mut self,
            _: I,
        ) -> Result<(), Self::Error> {
            Ok(())
        }
        fn fill_solid(&mut self, _: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    let limit = 1 << 28;
    let points = [
        Point::new(i32::MIN, i32::MIN),
        Point::new(i32::MAX, i32::MAX),
        Point::new(i32::MIN, i32::MAX),
        Point::new(limit - 100, -limit + 100),
        Point::zero(),
    ];
    let sizes = [
        Size::zero(),
        Size::new(20, 16),
        Size::new(300, 300),
        Size::new(u32::MAX, u32::MAX),
    ];
    let mut types = vec![
        boxes(false, Some(EDGE), u32::MAX),
        boxes(true, Some(EDGE), 1),
    ];
    for shape in SHAPES {
        for filled in [true, false] {
            types.push(marked(shape, u32::MAX, filled));
        }
    }
    for pattern in [
        LinePattern::Dashed,
        LinePattern::Dotted,
        LinePattern::DashDot,
    ] {
        types.push(line(pattern, None));
    }
    for p in points {
        for s in sizes {
            for ty in &types {
                for e in 0..ENTRIES.len() {
                    // A plain fill of a huge rectangle is iterated per pixel by
                    // some `embedded-graphics` paths, so only count it.
                    draw(e, ty.clone(), Rectangle::new(p, s), &mut Sink);
                }
            }
        }
    }
}

#[test]
fn builder_methods_with_options_differ_from_the_plain_ones() {
    use embedded_charts::legend::{
        traits::{LegendRenderer, StandardLegendRenderer},
        LegendBuilder, StandardLegendBuilder,
    };
    let area = Rectangle::new(Point::zero(), Size::new(N as u32, N as u32));
    let picture = |b: StandardLegendBuilder<Rgb565>| {
        let mut g = Grid::new();
        StandardLegendRenderer::new()
            .render(&b.build().unwrap(), area, &mut g)
            .unwrap();
        g.px
    };
    let new = StandardLegendBuilder::<Rgb565>::new;
    let marker = MarkerStyle::new(MarkerShape::Circle, MARK, 7, true);
    assert_ne!(
        picture(new().add_line_entry("a", LINE).unwrap()),
        picture(new().add_line_entry_with_marker("a", LINE, marker).unwrap()),
    );
    assert_ne!(
        picture(new().add_bar_entry("a", LINE).unwrap()),
        picture(new().add_bar_entry_with_border("a", LINE, EDGE, 1).unwrap()),
    );
}
