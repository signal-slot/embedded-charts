//! A few thousand random legends, compared pixel by pixel with a picture that
//! this file draws from what the rustdoc of `src/legend` says.
//!
//! The generator has a fixed seed, so every run draws the same legends; a
//! failure prints the seed, the case number and all settings of the legend.
//! Checked for each, with `StandardLegendRenderer` or `DefaultLegendRenderer`:
//!
//! - `calculate_size` and `calculate_layout` give what the layout rules give;
//! - `render` gives the reference picture, on a display that holds everything;
//! - a second `render` on top of the first, and one on a fresh display, give
//!   the same pixels;
//! - a small display, which clips, shows the same pixels as that part of the
//!   large one;
//! - `render_entry` gives the reference picture of one entry.
//!
//! The reference draws labels with `embedded_graphics::text::Text` in
//! `FONT_6X10`, circles with `embedded_graphics::primitives::Circle`, and
//! everything else pixel by pixel.
//!
//! # What the documentation leaves open, and the generator therefore avoids
//!
//! - A legend without any entry: nothing says whether it has a background.
//!   Every legend here has an entry, though all of them may be hidden.
//! - `BackgroundStyle::corner_radius` and `opacity` are described as rounding
//!   and blending, which the renderers do not do. They stay 0 and 255.
//! - The pixels of a star of 5 px or more. Stars here are smaller than that,
//!   where they are documented to be the square.
//! - Labels with control characters such as `'\n'`.
//! - Viewports and entry bounds that do not fit `i32`, and coordinates far
//!   beyond any display (the robustness tests cover those).
//!
//! # Readings of the documentation that the reference relies on
//!
//! - The centre of an area of size `s` at `p` is `p + s / 2`, rounded down, and
//!   a box of `size` around it starts at `centre - size / 2`. The custom circle
//!   is the one of `Circle::with_center`, the circle marker that of
//!   `Circle::new`, outlined by a 1 px stroke inside it.
//! - A label has `Baseline::Middle` at the vertical centre of its entry, and is
//!   drawn after the symbol of the same entry.
//! - The symbol area is no wider than the entry, so a viewport narrower than
//!   `spacing.symbol_width` shrinks the symbols of a vertical legend.
//! - The arms of the upright plus are a quarter of its size, at least 1 px,
//!   widened by 1 px where needed to have the parity of the size. (So a plus of
//!   6 px has 2 px arms, although `MarkerStyle` says 1 px below 8 px.)
//! - Triangle and diamond are the pixels described at [`Shape::covers`].
//! - `SymbolStyle`, `font_size`, `max_text_width`, `alignment`, padding,
//!   margins and the line `width` do not change the picture.

use std::sync::LazyLock;

use embedded_charts::{
    legend::{
        style::{Margins, Padding, SymbolQuality, TextAlignment},
        types::{MarkerShape, MarkerStyle, StandardLegendEntry, SymbolShape},
        DefaultLegend, DefaultLegendEntry, DefaultLegendRenderer, Legend, LegendAlignment,
        LegendBuilder, LegendEntry, LegendEntryType, LegendOrientation, LegendPosition,
        LegendRenderer, LegendStyle, PositionCalculator, StandardLegend, StandardLegendBuilder,
        StandardLegendRenderer,
    },
    style::LinePattern,
};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::{Circle, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle, StrokeAlignment},
    text::{Baseline, Text},
};

const SEED: u64 = 0x6c65_6765_6e64;
const CASES: u32 = 3000;

/// The display that holds everything a legend of this file can draw.
const LARGE: Rectangle = Rectangle::new(Point::new(-112, -112), Size::new(1024, 608));
/// The display that clips. It lies inside [`LARGE`].
const SMALL: Rectangle = Rectangle::new(Point::zero(), Size::new(128, 96));
/// Colour of an untouched pixel; the generator never picks it.
const UNTOUCHED: u16 = 0x0841;

// ---------------------------------------------------------------- displays

struct Display {
    area: Rectangle,
    pixels: Vec<u16>,
    /// Pixels drawn outside `area`.
    outside: usize,
}

impl Display {
    fn new(area: Rectangle) -> Self {
        // Cloning a blank picture is much faster than filling one in a debug
        // build.
        static BLANK: LazyLock<Vec<u16>> = LazyLock::new(|| {
            let pixels = |a: Rectangle| (a.size.width * a.size.height) as usize;
            vec![UNTOUCHED; pixels(LARGE).max(pixels(SMALL))]
        });
        Self {
            area,
            pixels: BLANK[..(area.size.width * area.size.height) as usize].to_vec(),
            outside: 0,
        }
    }

    fn index(&self, p: Point) -> Option<usize> {
        let (x, y) = (p.x - self.area.top_left.x, p.y - self.area.top_left.y);
        let (w, h) = (self.area.size.width as i32, self.area.size.height as i32);
        (x >= 0 && y >= 0 && x < w && y < h).then(|| (y * w + x) as usize)
    }

    fn plot(&mut self, x: i32, y: i32, color: Rgb565) {
        match self.index(Point::new(x, y)) {
            Some(i) => self.pixels[i] = RawU16::from(color).into_inner(),
            None => self.outside += 1,
        }
    }

    /// The first pixel of `self` that differs from `other` at the same place.
    fn difference(&self, other: &Display) -> Option<(Point, u16, u16)> {
        // The usual case, without looking at single pixels.
        if self.area == other.area && self.pixels == other.pixels {
            return None;
        }
        let width = self.area.size.width as usize;
        self.pixels.iter().enumerate().find_map(|(i, &mine)| {
            let p = self.area.top_left + Point::new((i % width) as i32, (i / width) as i32);
            let theirs = other.pixels[other.index(p).expect("inside the other display")];
            (mine != theirs).then_some((p, mine, theirs))
        })
    }
}

impl Dimensions for Display {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, color) in pixels {
            self.plot(p.x, p.y, color);
        }
        Ok(())
    }

    /// The same pixels as the default, which is slow in a debug build.
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let inside = area.intersection(&self.area);
        let pixels = |a: Rectangle| a.size.width as usize * a.size.height as usize;
        self.outside += pixels(*area) - pixels(inside);
        let width = inside.size.width as usize;
        for y in inside.rows() {
            if let Some(start) = self.index(Point::new(inside.top_left.x, y)) {
                if width > 0 {
                    self.pixels[start..start + width].fill(RawU16::from(color).into_inner());
                }
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- settings

/// SplitMix64.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 to `n - 1`.
    fn below(&mut self, n: u32) -> u32 {
        (self.next() % u64::from(n)) as u32
    }

    fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.below((high - low + 1) as u32) as i32
    }

    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len() as u32) as usize]
    }

    fn color(&mut self) -> Rgb565 {
        let raw = if self.one_in(2) {
            self.pick(&[0x0000, 0xffff, 0xf800, 0x07e0, 0x001f, 0xfd20])
        } else {
            self.next() as u16
        };
        Rgb565::from(RawU16::new(if raw == UNTOUCHED { 0x1234 } else { raw }))
    }

    fn maybe_color(&mut self) -> Option<Rgb565> {
        (!self.one_in(3)).then(|| self.color())
    }

    /// A label of at most `limit` bytes.
    fn label(&mut self, limit: usize) -> String {
        let characters = match self.below(8) {
            0 => 0,
            1 => 1,
            2..=5 => 2 + self.below(10),
            _ => 12 + self.below(60),
        };
        let mut label = String::new();
        for _ in 0..characters {
            let c = match self.below(12) {
                0 => ' ',
                1 => self.pick(&['.', ',', ':', ';', '!', '?', '-', '_', '(', ')', '%', '/']),
                2 => self.pick(&['é', 'ß', '°', 'µ', '€', '→', '漢', '😀', '\u{a0}']),
                _ => char::from(self.between(33, 126) as u8),
            };
            if label.len() + c.len_utf8() > limit {
                break;
            }
            label.push(c);
        }
        label
    }
}

/// The filled shapes of markers and custom symbols.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Square,
    Triangle,
    Diamond,
    /// The upright plus.
    Plus,
    /// The two diagonals, `(n / 4) | 1` pixels wide.
    Diagonals,
    /// Only used below 5 px.
    Star,
}

impl Shape {
    /// Whether the pixel in column `x`, row `y` of an `n` x `n` box belongs to
    /// the shape. `dx` and `dy` are twice the distances from the centre of the
    /// box. The triangle widens by half a pixel per row and side, from its apex
    /// in the top row; the diamond reaches `n / 2` from the centre along the
    /// two axes together. Below 5 px every shape is the square.
    fn covers(self, n: i32, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= n || y >= n {
            return false;
        }
        if n < 5 {
            return true;
        }
        let (dx, dy) = ((2 * x - (n - 1)).abs(), (2 * y - (n - 1)).abs());
        match self {
            Shape::Square => true,
            Shape::Triangle => dx <= y + 1,
            Shape::Diamond => dx + dy <= n,
            Shape::Plus => {
                let mut arm = (n / 4).max(1);
                if arm % 2 != n % 2 {
                    arm += 1;
                }
                dx < arm || dy < arm
            }
            Shape::Diagonals => {
                let reach = ((n / 4) | 1) / 2;
                (x - y).abs() <= reach || (x - (n - 1 - y)).abs() <= reach
            }
            Shape::Star => unreachable!("stars of 5 px and more are not generated"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Marker {
    /// `None` is the circle.
    shape: Option<Shape>,
    color: Rgb565,
    size: u32,
    filled: bool,
}

#[derive(Debug, Clone, Copy)]
enum Symbol {
    Line {
        color: Rgb565,
        width: u32,
        pattern: LinePattern,
        marker: Option<Marker>,
    },
    Box {
        pie: bool,
        color: Rgb565,
        border_color: Option<Rgb565>,
        border_width: u32,
    },
    Custom {
        color: Rgb565,
        /// `None` is the circle.
        shape: Option<Shape>,
        size: u32,
    },
}

impl Symbol {
    fn random(random: &mut Random) -> Self {
        const SHAPES: [Option<Shape>; 6] = [
            None,
            Some(Shape::Square),
            Some(Shape::Triangle),
            Some(Shape::Diamond),
            Some(Shape::Plus),
            Some(Shape::Diagonals),
        ];
        let size = |random: &mut Random| match random.below(8) {
            0 => random.below(5),
            1 => random.pick(&[64, 256, 257, u32::MAX]),
            _ => random.below(33),
        };
        let color = random.color();
        match random.below(3) {
            0 => Symbol::Line {
                color,
                width: random.below(5),
                pattern: random.pick(&[
                    LinePattern::Solid,
                    LinePattern::Dashed,
                    LinePattern::Dotted,
                    LinePattern::DashDot,
                    LinePattern::Custom,
                ]),
                marker: (!random.one_in(3)).then(|| Marker {
                    shape: random.pick(&SHAPES),
                    color: random.color(),
                    size: size(random),
                    filled: random.one_in(2),
                }),
            },
            1 => Symbol::Box {
                pie: random.one_in(2),
                color,
                border_color: random.maybe_color(),
                border_width: if random.one_in(8) {
                    u32::MAX
                } else {
                    random.below(9)
                },
            },
            _ => {
                if random.one_in(8) {
                    // The custom symbols have a star and no diagonals.
                    Symbol::Custom {
                        color,
                        shape: Some(Shape::Star),
                        size: random.below(5),
                    }
                } else {
                    Symbol::Custom {
                        color,
                        shape: random.pick(&SHAPES[..5]),
                        size: size(random),
                    }
                }
            }
        }
    }

    fn entry_type(self) -> LegendEntryType<Rgb565> {
        match self {
            Symbol::Line {
                color,
                width,
                pattern,
                marker,
            } => LegendEntryType::Line {
                color,
                width,
                pattern,
                marker: marker.map(|m| {
                    let shape = match m.shape {
                        None => MarkerShape::Circle,
                        Some(Shape::Square) => MarkerShape::Square,
                        Some(Shape::Triangle) => MarkerShape::Triangle,
                        Some(Shape::Diamond) => MarkerShape::Diamond,
                        Some(Shape::Plus) => MarkerShape::Plus,
                        Some(Shape::Diagonals) => MarkerShape::Cross,
                        Some(Shape::Star) => unreachable!("markers have no star"),
                    };
                    MarkerStyle::new(shape, m.color, m.size, m.filled)
                }),
            },
            Symbol::Box {
                pie: false,
                color,
                border_color,
                border_width,
            } => LegendEntryType::Bar {
                color,
                border_color,
                border_width,
            },
            Symbol::Box {
                pie: true,
                color,
                border_color,
                border_width,
            } => LegendEntryType::Pie {
                color,
                border_color,
                border_width,
            },
            Symbol::Custom { color, shape, size } => LegendEntryType::Custom {
                color,
                shape: match shape {
                    None => SymbolShape::Circle,
                    Some(Shape::Square) => SymbolShape::Square,
                    Some(Shape::Triangle) => SymbolShape::Triangle,
                    Some(Shape::Diamond) => SymbolShape::Diamond,
                    Some(Shape::Plus) => SymbolShape::Cross,
                    Some(Shape::Star) => SymbolShape::Star,
                    Some(Shape::Diagonals) => unreachable!("custom symbols have no diagonals"),
                },
                size,
            },
        }
    }
}

#[derive(Debug, Clone)]
struct Entry {
    label: String,
    symbol: Symbol,
    visible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Standard,
    /// A `StandardLegend` made by `StandardLegendBuilder`.
    Built,
    Default,
}

#[derive(Debug, Clone, Copy)]
struct Spacing {
    symbol_width: u32,
    symbol_text_gap: u32,
    entry_spacing: u32,
}

impl Spacing {
    /// Width of the area the symbol is drawn in, before the 256 px limit.
    fn area_width(&self) -> u32 {
        self.symbol_width.max(4)
    }

    /// From the left of an entry to its label.
    fn text_offset(&self) -> u32 {
        if (self.symbol_width, self.symbol_text_gap) == (20, 8) {
            25
        } else {
            self.area_width() + self.symbol_text_gap.max(1)
        }
    }

    fn entry_width(&self, char_width: u32, label: &str) -> u32 {
        self.area_width()
            + self.symbol_text_gap.max(1)
            + label.chars().count() as u32 * char_width.max(6)
    }
}

#[derive(Debug, Clone)]
struct Case {
    kind: Kind,
    horizontal: bool,
    entries: Vec<Entry>,
    spacing: Spacing,
    /// Padding and margins, which the picture does not depend on.
    padding: u32,
    margins: u32,
    text_color: Rgb565,
    line_height: u32,
    char_width: u32,
    /// Font size, longest text width and alignment: no effect on the picture.
    font_size: u32,
    max_text_width: u32,
    alignment: TextAlignment,
    symbol_size: u32,
    symbol_border: u32,
    symbol_color: Rgb565,
    quality: SymbolQuality,
    background: Option<Rgb565>,
    border_color: Option<Rgb565>,
    border_width: u32,
    viewport: Rectangle,
    entry_bounds: Rectangle,
}

impl Case {
    fn random(random: &mut Random) -> Self {
        let kind = random.pick(&[Kind::Standard, Kind::Standard, Kind::Built, Kind::Default]);
        let (capacity, label_limit) = match kind {
            Kind::Default => (8, 32),
            _ => (16, 64),
        };
        let count = if random.one_in(8) {
            capacity
        } else if random.one_in(2) {
            1 + random.below(3)
        } else {
            1 + random.below(capacity)
        };
        let all_hidden = random.one_in(30);
        let entries = (0..count)
            .map(|_| Entry {
                label: random.label(label_limit),
                symbol: Symbol::random(random),
                visible: !all_hidden && !random.one_in(5),
            })
            .collect();

        let (symbol_width, symbol_text_gap) = match random.below(8) {
            0 | 1 => (20, 8),
            2 => (random.below(5), random.below(2)),
            3 => (random.pick(&[255, 256, 257, 300]), random.below(13)),
            _ => (random.below(41), random.below(13)),
        };
        let spacing = Spacing {
            symbol_width,
            symbol_text_gap,
            entry_spacing: match random.below(8) {
                0 => 0,
                1 => random.pick(&[100, 1000, u32::MAX]),
                _ => random.below(13),
            },
        };

        let mut case = Self {
            kind,
            horizontal: random.one_in(2),
            entries,
            spacing,
            padding: random.below(20),
            margins: random.below(20),
            text_color: random.color(),
            line_height: match random.below(8) {
                0 => random.below(11),
                1 => 16,
                _ => 8 + random.below(25),
            },
            char_width: random.below(13),
            font_size: random.below(30),
            max_text_width: random.below(200),
            alignment: random.pick(&[
                TextAlignment::Left,
                TextAlignment::Center,
                TextAlignment::Right,
            ]),
            symbol_size: random.below(30),
            symbol_border: random.below(4),
            symbol_color: random.color(),
            quality: random.pick(&[
                SymbolQuality::Fast,
                SymbolQuality::Standard,
                SymbolQuality::High,
            ]),
            background: random.maybe_color(),
            border_color: random.maybe_color(),
            border_width: match random.below(10) {
                0 => 0,
                1 => random.pick(&[20, 1000, u32::MAX]),
                _ => random.below(9),
            },
            viewport: Rectangle::zero(),
            entry_bounds: Rectangle::new(
                Point::new(random.between(-60, 100), random.between(-40, 80)),
                Size::new(random.below(200), random.below(33)),
            ),
        };
        case.viewport = case.random_viewport(random);
        case
    }

    fn random_viewport(&self, random: &mut Random) -> Rectangle {
        let (width, height) = self.size();
        // Sizes near what the legend needs, within what the large display holds.
        let near = |random: &mut Random, needed: u32, limit: u32| {
            let needed = needed.min(limit);
            match random.below(6) {
                0 => needed,
                1 => needed.saturating_sub(1),
                2 => (needed + random.below(30)).min(limit),
                3 => random.below(needed + 1),
                4 => random.below(30),
                _ => random.below(limit + 1),
            }
        };
        let size = Size::new(near(random, width, 500), near(random, height, 320));
        let top_left = Point::new(random.between(-100, 160), random.between(-100, 130));
        if !random.one_in(5) {
            return Rectangle::new(top_left, size);
        }
        // Where `PositionCalculator` puts a legend of that size.
        let chart = Rectangle::new(
            Point::new(random.between(-20, 20), random.between(-20, 20)),
            Size::new(100 + random.below(150), 80 + random.below(100)),
        );
        let position = random.pick(&[
            LegendPosition::Top,
            LegendPosition::Bottom,
            LegendPosition::Left,
            LegendPosition::Right,
            LegendPosition::TopLeft,
            LegendPosition::TopRight,
            LegendPosition::BottomLeft,
            LegendPosition::BottomRight,
        ]);
        let alignment = random.pick(&[
            LegendAlignment::Start,
            LegendAlignment::Center,
            LegendAlignment::End,
        ]);
        let rect = PositionCalculator::new(chart, chart)
            .with_alignment(alignment)
            .calculate_legend_rect(position, size)
            .unwrap();
        // A legend larger than the chart may be placed far out.
        Rectangle::new(
            Point::new(
                rect.top_left.x.clamp(-100, 160),
                rect.top_left.y.clamp(-100, 130),
            ),
            rect.size,
        )
    }

    fn visible(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| e.visible)
    }

    /// What `calculate_size` is documented to give, saturating.
    fn size(&self) -> (u32, u32) {
        let count = self.visible().count() as u32;
        if count == 0 {
            return (0, 0);
        }
        let gaps = (count - 1).saturating_mul(self.spacing.entry_spacing);
        let widths = self
            .visible()
            .map(|e| self.spacing.entry_width(self.char_width, &e.label));
        if self.horizontal {
            (widths.sum::<u32>().saturating_add(gaps), self.line_height)
        } else {
            let height = (count * self.line_height).saturating_add(gaps);
            (widths.max().unwrap(), height)
        }
    }

    /// The rectangles of the entries that are drawn, in order.
    fn layout(&self) -> Vec<Rectangle> {
        let mut rects = Vec::new();
        let mut at = 0u64;
        let viewport = self.viewport;
        for entry in self.visible() {
            let (offset, size, length, room) = if self.horizontal {
                let width = self.spacing.entry_width(self.char_width, &entry.label);
                (
                    Point::new(at as i32, 0),
                    Size::new(width, self.line_height),
                    width,
                    viewport.size.width,
                )
            } else {
                (
                    Point::new(0, at as i32),
                    Size::new(viewport.size.width, self.line_height),
                    self.line_height,
                    viewport.size.height,
                )
            };
            if at + u64::from(length) > u64::from(room) {
                break;
            }
            rects.push(Rectangle::new(viewport.top_left + offset, size));
            at += u64::from(length) + u64::from(self.spacing.entry_spacing);
        }
        rects
    }

    fn style(&self) -> LegendStyle<Rgb565> {
        let mut style = LegendStyle::new();
        style.text.color = self.text_color;
        style.text.line_height = self.line_height;
        style.text.char_width = self.char_width;
        style.text.font_size = self.font_size;
        style.text.max_text_width = self.max_text_width;
        style.text.alignment = self.alignment;
        style.symbol.size = self.symbol_size;
        style.symbol.border_width = self.symbol_border;
        style.symbol.default_color = self.symbol_color;
        style.symbol.quality = self.quality;
        style.background.color = self.background;
        style.background.border_color = self.border_color;
        style.background.border_width = self.border_width;
        style.spacing.symbol_width = self.spacing.symbol_width;
        style.spacing.symbol_text_gap = self.spacing.symbol_text_gap;
        style.spacing.entry_spacing = self.spacing.entry_spacing;
        style.spacing.padding = Padding::all(self.padding);
        style.spacing.margins = Margins::all(self.margins);
        style
    }

    fn orientation(&self) -> LegendOrientation {
        if self.horizontal {
            LegendOrientation::Horizontal
        } else {
            LegendOrientation::Vertical
        }
    }
}

// ---------------------------------------------------------------- reference

/// The background and border of the viewport.
fn reference_background(case: &Case, display: &mut Display) {
    let Size { width, height } = case.viewport.size;
    let border = u64::from(case.border_width);
    for y in 0..height {
        for x in 0..width {
            // Distance to the nearest edge of the viewport.
            let inwards = x.min(width - 1 - x).min(y).min(height - 1 - y);
            // A border that would meet itself fills the whole viewport.
            let meets = 2 * border >= u64::from(width) || 2 * border >= u64::from(height);
            let color = match case.border_color {
                Some(color) if border > 0 && (meets || u64::from(inwards) < border) => Some(color),
                _ => case.background,
            };
            if let Some(color) = color {
                let p = case.viewport.top_left + Point::new(x as i32, y as i32);
                display.plot(p.x, p.y, color);
            }
        }
    }
}

fn center(area: Rectangle) -> Point {
    area.top_left + Point::new((area.size.width / 2) as i32, (area.size.height / 2) as i32)
}

fn reference_symbol(symbol: Symbol, area: Rectangle, display: &mut Display) {
    let Size { width, height } = area.size;
    let limit = |size: u32| size.min(width).min(height).min(256);
    match symbol {
        Symbol::Line {
            color,
            pattern,
            marker,
            ..
        } => {
            if width > 0 && height > 0 {
                // From x + 2 to x + width - 2, in either direction.
                let (from, to) = if width < 3 {
                    (0, width as i32 - 1)
                } else {
                    (2, width as i32 - 2)
                };
                let (from, to) = (from.min(to), from.max(to));
                for x in from..=to {
                    let at = x - from;
                    let dash = match pattern {
                        LinePattern::Dashed => at % 6 < 4,
                        LinePattern::Dotted => at % 3 == 0,
                        LinePattern::DashDot => at % 9 < 4 || at % 9 == 6,
                        _ => true,
                    };
                    if dash {
                        display.plot(area.top_left.x + x, center(area).y, color);
                    }
                }
            }
            if let Some(marker) = marker {
                reference_marker(marker, limit(marker.size), center(area), display);
            }
        }
        Symbol::Box {
            color,
            border_color,
            border_width,
            ..
        } => {
            let (w, h) = (width.min(16), height.min(12));
            let origin =
                area.top_left + Point::new(((width - w) / 2) as i32, ((height - h) / 2) as i32);
            let border = border_width.min(w.min(h) / 2);
            for y in 0..h {
                for x in 0..w {
                    let inwards = x.min(w - 1 - x).min(y).min(h - 1 - y);
                    let color = match border_color {
                        Some(border_color) if inwards < border => border_color,
                        _ => color,
                    };
                    let p = origin + Point::new(x as i32, y as i32);
                    display.plot(p.x, p.y, color);
                }
            }
        }
        Symbol::Custom { color, shape, size } => {
            let n = limit(size);
            match shape {
                None => Circle::with_center(center(area), n)
                    .into_styled(PrimitiveStyle::with_fill(color))
                    .draw(display)
                    .unwrap(),
                Some(shape) => {
                    let origin = center(area) - Point::new_equal((n / 2) as i32);
                    let n = n as i32;
                    for y in 0..n {
                        for x in 0..n {
                            if shape.covers(n, x, y) {
                                display.plot(origin.x + x, origin.y + y, color);
                            }
                        }
                    }
                }
            }
        }
    }
}

fn reference_marker(marker: Marker, size: u32, center: Point, display: &mut Display) {
    let origin = center - Point::new_equal((size / 2) as i32);
    let n = size as i32;
    match marker.shape {
        None => {
            let style = if marker.filled {
                PrimitiveStyle::with_fill(marker.color)
            } else {
                PrimitiveStyleBuilder::new()
                    .stroke_color(marker.color)
                    .stroke_width(1)
                    .stroke_alignment(StrokeAlignment::Inside)
                    .build()
            };
            Circle::new(origin, size)
                .into_styled(style)
                .draw(display)
                .unwrap();
        }
        Some(shape) => {
            for y in 0..n {
                for x in 0..n {
                    let inside = |dx, dy| shape.covers(n, x + dx, y + dy);
                    let interior = inside(-1, 0) && inside(1, 0) && inside(0, -1) && inside(0, 1);
                    if inside(0, 0) && (marker.filled || !interior) {
                        display.plot(origin.x + x, origin.y + y, marker.color);
                    }
                }
            }
        }
    }
}

fn reference_entry(
    entry: &Entry,
    bounds: Rectangle,
    spacing: Spacing,
    text_color: Rgb565,
    display: &mut Display,
) {
    let area = Rectangle::new(
        bounds.top_left,
        Size::new(
            bounds.size.width.min(spacing.area_width()).min(256),
            bounds.size.height,
        ),
    );
    reference_symbol(entry.symbol, area, display);
    let position = Point::new(
        bounds.top_left.x + spacing.text_offset() as i32,
        center(bounds).y,
    );
    Text::with_baseline(
        &entry.label,
        position,
        MonoTextStyle::new(&FONT_6X10, text_color),
        Baseline::Middle,
    )
    .draw(display)
    .unwrap();
}

fn reference(case: &Case, display: &mut Display) {
    reference_background(case, display);
    for (entry, bounds) in case.visible().zip(case.layout()) {
        reference_entry(entry, bounds, case.spacing, case.text_color, display);
    }
}

// ---------------------------------------------------------------- checks

fn same(actual: &Display, expected: &Display, what: &str, context: &str) {
    assert_eq!(
        actual.outside, 0,
        "{what}: pixels outside the display\n{context}"
    );
    if let Some((p, got, want)) = actual.difference(expected) {
        panic!("{what}: pixel {p:?} is {got:#06x}, expected {want:#06x}\n{context}");
    }
}

fn check<R>(
    case: &Case,
    renderer: &R,
    legend: &R::Legend,
    entries: &[<R::Legend as Legend<Rgb565>>::Entry],
    context: &str,
) where
    R: LegendRenderer<Rgb565>,
{
    let size = legend.calculate_size();
    assert_eq!(
        (size.width, size.height),
        case.size(),
        "calculate_size\n{context}"
    );

    let layout = case.layout();
    match renderer.calculate_layout(legend, case.viewport) {
        Ok(actual) => assert_eq!(&actual[..], &layout[..], "calculate_layout\n{context}"),
        Err(error) => assert!(
            layout.len() > 8,
            "calculate_layout failed: {error:?}\n{context}"
        ),
    }

    let mut expected = Display::new(LARGE);
    reference(case, &mut expected);
    assert_eq!(
        expected.outside, 0,
        "the large display is too small\n{context}"
    );

    let mut large = Display::new(LARGE);
    renderer
        .render(legend, case.viewport, &mut large)
        .unwrap_or_else(|e| panic!("render: {e:?}\n{context}"));
    same(&large, &expected, "render", context);

    renderer
        .render(legend, case.viewport, &mut large)
        .unwrap_or_else(|e| panic!("second render: {e:?}\n{context}"));
    same(&large, &expected, "render on top of itself", context);

    let mut again = Display::new(LARGE);
    renderer
        .render(legend, case.viewport, &mut again)
        .unwrap_or_else(|e| panic!("second render: {e:?}\n{context}"));
    same(&again, &large, "render on a second display", context);

    // A display that clips. What falls outside it is dropped, not counted.
    let mut small = Display::new(SMALL);
    renderer
        .render(legend, case.viewport, &mut small)
        .unwrap_or_else(|e| panic!("clipped render: {e:?}\n{context}"));
    small.outside = 0;
    same(&small, &large, "clipped render", context);

    // `render_entry` draws in black with the default spacing.
    let default = Spacing {
        symbol_width: 20,
        symbol_text_gap: 8,
        entry_spacing: 4,
    };
    let index = entries.len() - 1;
    let mut one = Display::new(LARGE);
    renderer
        .render_entry(&entries[index], case.entry_bounds, &mut one)
        .unwrap_or_else(|e| panic!("render_entry: {e:?}\n{context}"));
    let mut expected = Display::new(LARGE);
    reference_entry(
        &case.entries[index],
        case.entry_bounds,
        default,
        Rgb565::BLACK,
        &mut expected,
    );
    same(&one, &expected, "render_entry", context);
}

fn standard_legend(case: &Case) -> StandardLegend<Rgb565> {
    let mut legend = if case.kind == Kind::Built {
        let mut builder = StandardLegendBuilder::new()
            .orientation(case.orientation())
            .style(case.style());
        for entry in &case.entries {
            builder = builder
                .add_entry(&entry.label, entry.symbol.entry_type())
                .unwrap();
        }
        builder.build().unwrap()
    } else {
        let mut legend = StandardLegend::new(LegendPosition::Right);
        legend.set_orientation(case.orientation());
        legend.set_style(case.style());
        for entry in &case.entries {
            let new = StandardLegendEntry::new(&entry.label, entry.symbol.entry_type()).unwrap();
            legend.add_entry(new).unwrap();
        }
        legend
    };
    for (added, entry) in legend.entries_mut().iter_mut().zip(&case.entries) {
        added.set_visible(entry.visible);
    }
    legend
}

fn default_legend(case: &Case) -> DefaultLegend<Rgb565> {
    let mut legend = DefaultLegend::new(LegendPosition::Right);
    legend.set_orientation(case.orientation());
    legend.set_style(case.style());
    for entry in &case.entries {
        let new = DefaultLegendEntry::new(&entry.label, entry.symbol.entry_type())
            .unwrap()
            .with_visible(entry.visible);
        Legend::add_entry(&mut legend, new).unwrap();
    }
    legend
}

#[test]
fn random_legends_match_the_reference() {
    let mut random = Random(SEED);
    // How often the situations that the cases are meant to reach came up.
    let (mut cut, mut complete, mut clipped, mut negative, mut over_eight) = (0, 0, 0, 0, 0);
    for number in 0..CASES {
        let case = Case::random(&mut random);
        let context = format!("seed {SEED:#x}, case {number}: {case:#?}");
        match case.kind {
            Kind::Default => {
                let legend = default_legend(&case);
                let renderer = DefaultLegendRenderer::new();
                check(&case, &renderer, &legend, legend.entries(), &context);
            }
            Kind::Standard | Kind::Built => {
                let legend = standard_legend(&case);
                let renderer = StandardLegendRenderer::new();
                check(&case, &renderer, &legend, legend.entries(), &context);
            }
        }

        let drawn = case.layout().len();
        let visible = case.visible().count();
        cut += u32::from(drawn > 0 && drawn < visible);
        complete += u32::from(drawn > 1 && drawn == visible);
        over_eight += u32::from(drawn > 8);
        negative += u32::from(case.viewport.top_left.x < 0 || case.viewport.top_left.y < 0);
        clipped +=
            u32::from(drawn > 0 && case.viewport.intersection(&SMALL).size != case.viewport.size);
    }
    for (what, count) in [
        ("legends cut short", cut),
        ("complete legends of several entries", complete),
        ("legends drawing more than 8 entries", over_eight),
        ("viewports at negative coordinates", negative),
        ("legends partly off the small display", clipped),
    ] {
        assert!(count >= CASES / 50, "only {count} {what}");
    }
}
