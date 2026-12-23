//! Pixel and draw-call baseline of the legend renderers.
//!
//! Renders the default and the standard legend at every position and in both
//! orientations, with line, rectangle and circle symbols and with 1, 3 and 8
//! entries, into an in-memory frame. For each (renderer, symbol, entries,
//! orientation) the FNV-1a hashes of the ten position frames are folded into
//! one hash and the lit pixels are summed. A counting `DrawTarget` pins the
//! draw-call counts of the same scenes. Regenerate the tables with
//! `LEGEND_BASELINE_PRINT=1 cargo test --test legend_draw_baseline -- --nocapture`.

use embedded_charts::legend::{
    traits::{DefaultLegendRenderer, Legend, LegendRenderer, StandardLegendRenderer},
    types::StandardLegendEntry,
    DefaultLegend, LegendEntryType, LegendOrientation, LegendPosition, PositionCalculator,
    StandardLegend,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: u32 = 240;
const H: u32 = 160;
const BG: Rgb565 = Rgb565::WHITE;

const POSITIONS: [LegendPosition; 10] = [
    LegendPosition::Top,
    LegendPosition::Bottom,
    LegendPosition::Left,
    LegendPosition::Right,
    LegendPosition::TopLeft,
    LegendPosition::TopRight,
    LegendPosition::BottomLeft,
    LegendPosition::BottomRight,
    LegendPosition::Custom(Point::new(7, 11)),
    LegendPosition::Floating(Point::new(31, 23)),
];

#[derive(Clone, Copy, Debug)]
enum Sym {
    Line,
    Rect,
    Circle,
}

const SYMS: [(Sym, &str); 3] = [
    (Sym::Line, "line"),
    (Sym::Rect, "rect"),
    (Sym::Circle, "circle"),
];
const COUNTS: [usize; 3] = [1, 3, 8];
const ORIENTS: [(LegendOrientation, &str); 2] = [
    (LegendOrientation::Vertical, "vertical"),
    (LegendOrientation::Horizontal, "horizontal"),
];

const COLORS: [Rgb565; 8] = [
    Rgb565::RED,
    Rgb565::GREEN,
    Rgb565::BLUE,
    Rgb565::CSS_ORANGE,
    Rgb565::CSS_PURPLE,
    Rgb565::CSS_TEAL,
    Rgb565::CSS_BROWN,
    Rgb565::CSS_DARK_GRAY,
];

fn entry_type(sym: Sym, i: usize) -> LegendEntryType<Rgb565> {
    let color = COLORS[i % COLORS.len()];
    match sym {
        Sym::Line => LegendEntryType::Line {
            color,
            width: 1,
            pattern: embedded_charts::style::LinePattern::Solid,
            marker: None,
        },
        Sym::Rect => LegendEntryType::Bar {
            color,
            border_color: None,
            border_width: 0,
        },
        Sym::Circle => LegendEntryType::Custom {
            color,
            shape: embedded_charts::legend::types::SymbolShape::Circle,
            size: 10,
        },
    }
}

const LABELS: [&str; 8] = [
    "A", "Temp", "Pressure", "x", "Humidity", "Wind", "Dew", "Lux",
];

/// Frame buffer with a hash.
struct Frame {
    px: Vec<Rgb565>,
}

impl Frame {
    fn new() -> Self {
        Self {
            px: vec![BG; (W * H) as usize],
        }
    }
    fn hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for p in &self.px {
            for b in p.into_storage().to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        h
    }
    fn lit(&self) -> usize {
        self.px.iter().filter(|p| **p != BG).count()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in it {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < W && (p.y as u32) < H {
                self.px[(p.y as u32 * W + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

impl Counts {
    fn add(&mut self, o: &Counts) {
        self.draw_iter_calls += o.draw_iter_calls;
        self.draw_iter_pixels += o.draw_iter_pixels;
        self.fill_contiguous_calls += o.fill_contiguous_calls;
        self.fill_contiguous_pixels += o.fill_contiguous_pixels;
        self.fill_solid_calls += o.fill_solid_calls;
        self.fill_solid_pixels += o.fill_solid_pixels;
    }
}

#[derive(Default)]
struct CountingTarget {
    counts: Counts,
}

impl OriginDimensions for CountingTarget {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for CountingTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Self::Error> {
        self.counts.draw_iter_calls += 1;
        self.counts.draw_iter_pixels += it.into_iter().count();
        Ok(())
    }
    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_contiguous_calls += 1;
        self.counts.fill_contiguous_pixels += colors
            .into_iter()
            .count()
            .min((area.size.width * area.size.height) as usize);
        Ok(())
    }
    fn fill_solid(&mut self, area: &Rectangle, _c: Rgb565) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

/// Draws one scene (renderer, symbol, entries, orientation, position).
fn draw_scene<D: DrawTarget<Color = Rgb565>>(
    standard: bool,
    sym: Sym,
    n: usize,
    orient: LegendOrientation,
    pos: LegendPosition,
    target: &mut D,
) {
    let chart = Rectangle::new(Point::zero(), Size::new(W, H));
    let plot = Rectangle::new(Point::new(30, 20), Size::new(W - 60, H - 40));
    let calc = PositionCalculator::new(chart, plot);
    if standard {
        let mut legend = StandardLegend::<Rgb565>::new(pos);
        legend.set_orientation(orient);
        for (i, label) in LABELS.iter().enumerate().take(n) {
            legend
                .add_entry(StandardLegendEntry::new(label, entry_type(sym, i)).unwrap())
                .unwrap();
        }
        let rect = calc
            .calculate_legend_rect(pos, Legend::calculate_size(&legend))
            .unwrap();
        let _ = StandardLegendRenderer::new().render(&legend, rect, target);
    } else {
        let mut legend = DefaultLegend::<Rgb565>::new(pos);
        legend.set_orientation(orient);
        for (i, label) in LABELS.iter().enumerate().take(n) {
            legend.add_entry(label, entry_type(sym, i)).unwrap();
        }
        let rect = calc
            .calculate_legend_rect(pos, legend.calculate_size())
            .unwrap();
        let _ = DefaultLegendRenderer::new().render(&legend, rect, target);
    }
}

fn frame_case(standard: bool, sym: Sym, n: usize, orient: LegendOrientation) -> (u64, usize) {
    let mut folded = 0xcbf2_9ce4_8422_2325u64;
    let mut lit = 0;
    for pos in POSITIONS {
        let mut f = Frame::new();
        draw_scene(standard, sym, n, orient, pos, &mut f);
        for b in f.hash().to_le_bytes() {
            folded ^= b as u64;
            folded = folded.wrapping_mul(0x0000_0100_0000_01b3);
        }
        lit += f.lit();
    }
    (folded, lit)
}

fn count_case(standard: bool, sym: Sym, n: usize, orient: LegendOrientation) -> Counts {
    let mut total = Counts::default();
    for pos in POSITIONS {
        let mut t = CountingTarget::default();
        draw_scene(standard, sym, n, orient, pos, &mut t);
        total.add(&t.counts);
    }
    total
}

fn printing() -> bool {
    std::env::var("LEGEND_BASELINE_PRINT").is_ok()
}

type Key = (bool, &'static str, usize, &'static str);

fn cases() -> Vec<(Key, bool, Sym, usize, LegendOrientation)> {
    let mut v = Vec::new();
    for standard in [false, true] {
        for (sym, sname) in SYMS {
            for n in COUNTS {
                for (o, oname) in ORIENTS {
                    v.push(((standard, sname, n, oname), standard, sym, n, o));
                }
            }
        }
    }
    v
}

#[test]
fn legend_frame_hashes_are_pinned() {
    for (key, standard, sym, n, o) in cases() {
        let (hash, lit) = frame_case(standard, sym, n, o);
        if printing() {
            println!("    ({:?}, 0x{hash:016x}, {lit}),", key);
            continue;
        }
        let expected = FRAMES
            .iter()
            .find(|(k, _, _)| *k == key)
            .expect("missing case");
        assert_eq!((hash, lit), (expected.1, expected.2), "{key:?}");
    }
}

#[test]
fn legend_draw_call_counts_are_pinned() {
    for (key, standard, sym, n, o) in cases() {
        let c = count_case(standard, sym, n, o);
        if printing() {
            println!(
                "    ({:?}, [{}, {}, {}, {}, {}, {}]),",
                key,
                c.draw_iter_calls,
                c.draw_iter_pixels,
                c.fill_contiguous_calls,
                c.fill_contiguous_pixels,
                c.fill_solid_calls,
                c.fill_solid_pixels
            );
            continue;
        }
        let expected = COUNTS_TABLE
            .iter()
            .find(|(k, _)| *k == key)
            .expect("missing case");
        let got = [
            c.draw_iter_calls,
            c.draw_iter_pixels,
            c.fill_contiguous_calls,
            c.fill_contiguous_pixels,
            c.fill_solid_calls,
            c.fill_solid_pixels,
        ];
        assert_eq!(got, expected.1, "{key:?}");
    }
}

/// (key, folded hash, lit pixels). Key: (standard renderer, symbol, entries, orientation).
const FRAMES: &[(Key, u64, usize)] = &[
    ((false, "line", 1, "vertical"), 0xd91546db1c0145b3, 330),
    ((false, "line", 1, "horizontal"), 0xd91546db1c0145b3, 330),
    ((false, "line", 3, "vertical"), 0x8060d52c594619b3, 2190),
    ((false, "line", 3, "horizontal"), 0xbe5712cc89fc33cb, 2190),
    ((false, "line", 8, "vertical"), 0x04f6f5973ddd0edb, 5421),
    ((false, "line", 8, "horizontal"), 0x3f43723fa94f961d, 2729),
    ((false, "rect", 1, "vertical"), 0xe09a9ed67e0fe675, 2080),
    ((false, "rect", 1, "horizontal"), 0xe09a9ed67e0fe675, 2080),
    ((false, "rect", 3, "vertical"), 0x5587419300fb44bc, 7440),
    ((false, "rect", 3, "horizontal"), 0xa749ca29b4aa29bd, 7440),
    ((false, "rect", 8, "vertical"), 0x9fdccc474276b5a3, 18910),
    ((false, "rect", 8, "horizontal"), 0xa0813432d1ad9eff, 10779),
    ((false, "circle", 1, "vertical"), 0x4f373a8d32301250, 960),
    ((false, "circle", 1, "horizontal"), 0x4f373a8d32301250, 960),
    ((false, "circle", 3, "vertical"), 0x8fa3d580d9112351, 4080),
    ((false, "circle", 3, "horizontal"), 0xa6b959fa261eb91b, 4080),
    ((false, "circle", 8, "vertical"), 0x6bbba932bb4785ef, 10298),
    ((false, "circle", 8, "horizontal"), 0xacac8d5415503eb0, 5627),
    ((true, "line", 1, "vertical"), 0xd91546db1c0145b3, 330),
    ((true, "line", 1, "horizontal"), 0xd91546db1c0145b3, 330),
    ((true, "line", 3, "vertical"), 0x8060d52c594619b3, 2190),
    ((true, "line", 3, "horizontal"), 0xbe5712cc89fc33cb, 2190),
    ((true, "line", 8, "vertical"), 0x04f6f5973ddd0edb, 5421),
    ((true, "line", 8, "horizontal"), 0x3f43723fa94f961d, 2729),
    ((true, "rect", 1, "vertical"), 0xe09a9ed67e0fe675, 2080),
    ((true, "rect", 1, "horizontal"), 0xe09a9ed67e0fe675, 2080),
    ((true, "rect", 3, "vertical"), 0x5587419300fb44bc, 7440),
    ((true, "rect", 3, "horizontal"), 0xa749ca29b4aa29bd, 7440),
    ((true, "rect", 8, "vertical"), 0x9fdccc474276b5a3, 18910),
    ((true, "rect", 8, "horizontal"), 0xa0813432d1ad9eff, 10779),
    ((true, "circle", 1, "vertical"), 0x4f373a8d32301250, 960),
    ((true, "circle", 1, "horizontal"), 0x4f373a8d32301250, 960),
    ((true, "circle", 3, "vertical"), 0x8fa3d580d9112351, 4080),
    ((true, "circle", 3, "horizontal"), 0xa6b959fa261eb91b, 4080),
    ((true, "circle", 8, "vertical"), 0x6bbba932bb4785ef, 10298),
    ((true, "circle", 8, "horizontal"), 0xacac8d5415503eb0, 5627),
];

/// (key, [draw_iter calls, draw_iter pixels, fill_contiguous calls, pixels, fill_solid calls, pixels]).
const COUNTS_TABLE: &[(Key, [usize; 6])] = &[
    ((false, "line", 1, "vertical"), [10, 160, 0, 0, 10, 170]),
    ((false, "line", 1, "horizontal"), [10, 160, 0, 0, 10, 170]),
    ((false, "line", 3, "vertical"), [130, 1680, 0, 0, 30, 510]),
    ((false, "line", 3, "horizontal"), [130, 1680, 0, 0, 30, 510]),
    ((false, "line", 8, "vertical"), [320, 4130, 0, 0, 80, 1343]),
    ((false, "line", 8, "horizontal"), [320, 4130, 0, 0, 80, 782]),
    ((false, "rect", 1, "vertical"), [10, 160, 0, 0, 10, 1920]),
    ((false, "rect", 1, "horizontal"), [10, 160, 0, 0, 10, 1920]),
    ((false, "rect", 3, "vertical"), [130, 1680, 0, 0, 30, 5760]),
    (
        (false, "rect", 3, "horizontal"),
        [130, 1680, 0, 0, 30, 5760],
    ),
    ((false, "rect", 8, "vertical"), [320, 4130, 0, 0, 80, 14832]),
    (
        (false, "rect", 8, "horizontal"),
        [320, 4130, 0, 0, 80, 8832],
    ),
    ((false, "circle", 1, "vertical"), [10, 160, 0, 0, 100, 800]),
    (
        (false, "circle", 1, "horizontal"),
        [10, 160, 0, 0, 100, 800],
    ),
    (
        (false, "circle", 3, "vertical"),
        [130, 1680, 0, 0, 300, 2400],
    ),
    (
        (false, "circle", 3, "horizontal"),
        [130, 1680, 0, 0, 300, 2400],
    ),
    (
        (false, "circle", 8, "vertical"),
        [320, 4130, 0, 0, 800, 6220],
    ),
    (
        (false, "circle", 8, "horizontal"),
        [320, 4130, 0, 0, 800, 3680],
    ),
    ((true, "line", 1, "vertical"), [10, 160, 0, 0, 10, 170]),
    ((true, "line", 1, "horizontal"), [10, 160, 0, 0, 10, 170]),
    ((true, "line", 3, "vertical"), [130, 1680, 0, 0, 30, 510]),
    ((true, "line", 3, "horizontal"), [130, 1680, 0, 0, 30, 510]),
    ((true, "line", 8, "vertical"), [320, 4130, 0, 0, 80, 1343]),
    ((true, "line", 8, "horizontal"), [320, 4130, 0, 0, 80, 782]),
    ((true, "rect", 1, "vertical"), [10, 160, 0, 0, 10, 1920]),
    ((true, "rect", 1, "horizontal"), [10, 160, 0, 0, 10, 1920]),
    ((true, "rect", 3, "vertical"), [130, 1680, 0, 0, 30, 5760]),
    ((true, "rect", 3, "horizontal"), [130, 1680, 0, 0, 30, 5760]),
    ((true, "rect", 8, "vertical"), [320, 4130, 0, 0, 80, 14832]),
    ((true, "rect", 8, "horizontal"), [320, 4130, 0, 0, 80, 8832]),
    ((true, "circle", 1, "vertical"), [10, 160, 0, 0, 100, 800]),
    ((true, "circle", 1, "horizontal"), [10, 160, 0, 0, 100, 800]),
    (
        (true, "circle", 3, "vertical"),
        [130, 1680, 0, 0, 300, 2400],
    ),
    (
        (true, "circle", 3, "horizontal"),
        [130, 1680, 0, 0, 300, 2400],
    ),
    (
        (true, "circle", 8, "vertical"),
        [320, 4130, 0, 0, 800, 6220],
    ),
    (
        (true, "circle", 8, "horizontal"),
        [320, 4130, 0, 0, 800, 3680],
    ),
];
