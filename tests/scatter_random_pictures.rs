//! A few thousand random scatter charts, compared pixel by pixel with a picture
//! that this file draws from what the rustdoc of `src/chart/scatter.rs` says.
//!
//! The generator has a fixed seed, so every run draws the same charts; a
//! failure prints the seed, the case number, all settings and the first pixel
//! that differs. Checked for each case:
//!
//! - the chart gives the reference picture on a display that holds everything;
//! - a second display, which cuts off a random part, shows the same pixels as
//!   that part of the large one;
//! - with `CollisionStrategy::None` ("no collision handling") the picture is
//!   the one with detection disabled;
//! - margins stored in the chart do not matter, only those passed to `draw`.
//!
//! The reference does not call the chart or `PrimitiveRenderer`. Circles,
//! squares, borders and lines are the `embedded_graphics` primitives. For each
//! pixel it holds the **set** of colours that the documentation allows. Mostly
//! that is one colour. Where a pixel is not defined, the set has several, and
//! "whatever was there before" can be one of them.
//!
//! # What the documentation leaves open
//!
//! These pixels may have either colour:
//!
//! - Slanted edges of a triangle or diamond: the pixels that the edge between
//!   its corners passes within half a pixel of, and the bottom row of a
//!   triangle. All pixels further inside must be filled, those further outside
//!   must not.
//! - A star of 5 px or more is only described as a five-pointed star that fills
//!   its box. Pixels at least 1 px inside a pentagram with thin arms must be
//!   drawn, those at least 1 px outside one with thick arms must not. With a
//!   border that leaves room for the fill, a star pixel may have either of the
//!   two colours. `stars_fill_their_box_and_are_symmetric` checks the rest, up
//!   to size 34: **of size 35 with a border of 7 px the chart shows no fill**,
//!   although `PointShape::Star` says that it does from 5 times the width.
//! - Dashes on sloping lines: a pixel whose distance along the line is within a
//!   small tolerance of the end of a dash, or before the start or past the end
//!   of the line. Tolerance is 0.1 px per sloping segment since the pattern
//!   started. On horizontal and vertical lines the dashes are exact until the
//!   first sloping segment.
//! - The dash phase in and after a segment that is cut at the edge of the plot
//!   area. There, a dashed line may be any part of the solid one.
//! - The end of a sloping segment at the edge of the plot area, if it is not on
//!   a pixel: it may be on either neighbour. What all possible lines share must
//!   be drawn, and nothing outside of them.
//! - Mapped sizes that fall between two sizes: either one. `SquareRoot` and
//!   `Logarithmic` sizes depend on the math backend and may also be 5 % of the
//!   size range (at least 1 px) off.
//!
//! The generator avoids:
//!
//! - Positions between two pixels. Values are steps of a power-of-two range and
//!   each step is a whole number of pixels.
//! - Flat data or a range of zero width in a plot with an even number of
//!   pixels, which has no middle one.
//! - Pairs of points whose collision is not certain. Under `floating-point`,
//!   whose square root is up to 6.1 % too large, that is a distance within 7 %
//!   of the limit. The chart takes the root only for points at most 20 px apart
//!   on each axis; beyond that every backend is exact.
//! - Under `integer-math`, points that should collide and are at most 20 px
//!   apart on each axis, but not on the same pixel. The chart does not see
//!   that they collide: `tests/no-std-run/findings/scatter-collision`.
//! - Two markers whose sizes have an odd sum, where the distance is less than
//!   half that sum plus `min_distance`, but not less than the sum rounded down.
//!   **Here the chart contradicts its documentation:** it halves the sum with
//!   integers. The smallest case: sizes 1 and 2, `min_distance` 0, centres 1 px
//!   apart. The limit is 1.5 px, so they collide, but both are drawn.
//! - A cross or an X of size 1. **Here a display that cuts off a part shows
//!   another picture:** the upper of its two rows is missing if the centre is on
//!   the first row below the display, as the chart takes the marker for 1 px
//!   high. The documentation does not mention it.
//! - Collision detection together with sizes that are not certain.
//! - An empty colour palette, a size range with `min_size > max_size`, and data
//!   without any finite point.
//! - Grids, and axes that draw something: other tests cover them. Axes here
//!   only set ranges.
//! - Coordinates far beyond any display, and markers larger than 40 px (the
//!   robustness tests cover those).
//! - Anti-aliased markers. They are opt-in, so the pictures here are the same
//!   with the `anti-aliasing` feature, and nothing is gated on it.
//!
//! # Readings of the documentation that the reference relies on
//!
//! - The box of a marker of `size` starts at `centre - size / 2`, rounded
//!   towards the centre. Corners of a triangle or diamond and the ends of a
//!   cross or X are `size / 2` from the centre.
//! - The arms of a cross and an X are `embedded_graphics` lines of width 2 from
//!   end to end. The documentation gives no width;
//!   `line_markers_cover_their_lines` in `tests/scatter_mutants.rs` allows 1 px
//!   on either side of the line, and `tests/aa_pie_scatter_variants_baseline.rs`
//!   pins one cross.
//! - A border is centred on the outline and lies on top of the fill.
//! - Nothing is drawn outside the viewport.
//! - Markers are drawn in data order.
//! - `IndexBased` colours repeat, and left-out points count in the index.
//! - `ValueBased` and `DistanceBased` colours change at equal steps, and a
//!   colour starts exactly at its step (`value_colours_split_the_range` in
//!   `tests/scatter_gaps.rs`, `distance_colors_change_exactly_at_equal_steps` in
//!   `tests/scatter_axis_colours.rs`). Equal values are in the middle.
//! - Sizes and value-based colours are scaled to all finite points, also those
//!   outside an axis range.
//! - A point moved by `Offset` counts as accepted at its new place.
//! - A connection line runs past a point that collision detection hides.

#![cfg(all(
    feature = "scatter",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartConfig, Margins},
        BorderStyle, CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy,
        ConnectionStyle, LinePattern, PointShape, ScatterChart, SizeMapping, SizeScaling,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyle, Rectangle},
};

const SEED: u64 = 0x7363_6174_7465;
const CASES: u32 = 2500;

/// How far markers and lines of this file can reach out of the viewport.
const REACH: i32 = 72;

/// Points at most this far apart on each axis go through the square root of the
/// math backend.
const SHORT: i32 = 20;
const APPROXIMATE_ROOT: bool = cfg!(feature = "floating-point");
/// See the finding `scatter-collision`.
const SHORT_DISTANCES_ARE_WRONG: bool = cfg!(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math"
)));

// ----------------------------------------------------------------- colours

/// A set of colours, one bit for each. In a picture on its own, bit 0 is an
/// untouched pixel.
type Colors = u32;

const UNTOUCHED: Colors = 1;
const BACKGROUND: u8 = 1;
const LINE: u8 = 2;
const BORDER: u8 = 3;
const MARKER: u8 = 4;
/// The first colour of the palette; there are up to 16.
const PALETTE: u8 = 5;

fn color(number: u8) -> Rgb565 {
    RawU16::new(number.into()).into()
}

// ---------------------------------------------------------------- pictures

/// The colours that each pixel of an area may have.
struct Picture {
    area: Rectangle,
    pixels: Vec<Colors>,
}

impl Picture {
    fn new(area: Rectangle) -> Self {
        Self {
            area,
            pixels: vec![UNTOUCHED; (area.size.width * area.size.height) as usize],
        }
    }

    fn at(&mut self, x: i32, y: i32) -> &mut Colors {
        let (dx, dy) = (x - self.area.top_left.x, y - self.area.top_left.y);
        let (w, h) = (self.area.size.width as i32, self.area.size.height as i32);
        assert!(
            dx >= 0 && dy >= 0 && dx < w && dy < h,
            "the reference draws at ({x}, {y}), outside of {:?}",
            self.area
        );
        &mut self.pixels[(dy * w + dx) as usize]
    }

    /// The pixel gets one of `colors`; if not `certain`, or stays as it is.
    fn paint(&mut self, x: i32, y: i32, colors: Colors, certain: bool) {
        let pixel = self.at(x, y);
        *pixel = if certain { colors } else { *pixel | colors };
    }

    fn primitive(&mut self, pixels: impl Iterator<Item = Pixel<Rgb565>>, colors: Colors) {
        for Pixel(p, _) in pixels {
            self.paint(p.x, p.y, colors, true);
        }
    }
}

/// What the chart draws on: colour numbers, 0 for an untouched pixel.
#[derive(PartialEq)]
struct Display {
    area: Rectangle,
    pixels: Vec<u8>,
    outside: usize,
}

impl Display {
    fn new(area: Rectangle) -> Self {
        Self {
            area,
            pixels: vec![0; (area.size.width * area.size.height) as usize],
            outside: 0,
        }
    }

    fn index(&self, p: Point) -> Option<usize> {
        let (x, y) = (p.x - self.area.top_left.x, p.y - self.area.top_left.y);
        let (w, h) = (self.area.size.width as i32, self.area.size.height as i32);
        (x >= 0 && y >= 0 && x < w && y < h).then(|| (y * w + x) as usize)
    }

    fn get(&self, p: Point) -> u8 {
        self.pixels[self.index(p).expect("on the display")]
    }

    fn place(&self, index: usize) -> Point {
        let width = self.area.size.width as usize;
        self.area.top_left + Point::new((index % width) as i32, (index / width) as i32)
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
            match self.index(p) {
                Some(i) => self.pixels[i] = RawU16::from(color).into_inner() as u8,
                None => self.outside += 1,
            }
        }
        Ok(())
    }

    /// The same pixels as the default, which is slow in a debug build.
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let inside = area.intersection(&self.area);
        let count = |a: Rectangle| a.size.width as usize * a.size.height as usize;
        self.outside += count(*area) - count(inside);
        for y in inside.rows() {
            if let Some(start) = self.index(Point::new(inside.top_left.x, y)) {
                let end = start + inside.size.width as usize;
                self.pixels[start..end].fill(RawU16::from(color).into_inner() as u8);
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

    /// A number in `low..=high`.
    fn range(&mut self, low: i32, high: i32) -> i32 {
        low + (self.next() % (high - low + 1) as u64) as i32
    }

    fn one_in(&mut self, n: i32) -> bool {
        self.range(1, n) == 1
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.range(0, from.len() as i32 - 1) as usize]
    }
}

/// One direction of the plot.
#[derive(Debug, Clone, Copy)]
struct Scale {
    /// The finite values are `(base + step) * unit`, with steps from 0 to
    /// `span`. Both ends occur in the data. `span` is 0 or a power of two.
    base: i32,
    unit: f32,
    span: i32,
    /// First step and length (0 or a power of two) of the range of the axis.
    axis: Option<(i32, i32)>,
    reversed: bool,
    pixels_per_step: i32,
    /// Pixels of the plot area.
    length: i32,
}

impl Scale {
    fn random(random: &mut Random) -> Self {
        let span = if random.one_in(12) {
            0
        } else {
            1 << random.range(0, 6)
        };
        let axis = random.one_in(2).then(|| {
            let length = match random.range(0, 7) {
                0 => 0,
                1 => (2 * span).max(1),
                2 | 3 => (span / 2).max(1),
                4 => (span / 4).max(1),
                _ => span.max(1),
            };
            (random.range(-2, (span - length).max(0) + 2), length)
        });
        let shown = axis.map_or(span, |(_, length)| length);
        let (pixels_per_step, length) = if shown == 0 {
            // Odd, so that there is a middle.
            (0, 2 * random.range(0, 50) + 1)
        } else {
            let most = (128 / shown).max(1);
            let pixels = match random.range(0, 9) {
                // One pixel for everything.
                0 => 0,
                1 | 2 => random.range(1, most),
                _ => random.range((most / 2).max(1), most),
            };
            (pixels, shown * pixels + 1)
        };
        Self {
            base: random.pick(&[0, 0, 1, -3, -20, 100]),
            unit: random.pick(&[1.0, 1.0, 0.25, 64.0]),
            span,
            axis,
            reversed: axis.is_some() && random.one_in(4),
            pixels_per_step,
            length,
        }
    }

    fn value(&self, step: i32) -> f32 {
        (self.base + step) as f32 * self.unit
    }

    /// First and last step of the range that is shown.
    fn range(&self) -> (i32, i32) {
        let (first, length) = self.axis.unwrap_or((0, self.span));
        (first, first + length)
    }

    fn shows(&self, step: i32) -> bool {
        let (first, last) = self.range();
        self.axis.is_none() || (first..=last).contains(&step)
    }

    /// Pixels from the end of the plot area where the values start: the left or
    /// the bottom.
    fn pixel(&self, step: f64) -> f64 {
        let (first, last) = self.range();
        if first == last {
            return f64::from(self.length / 2);
        }
        let from = if self.reversed { last } else { first };
        (step - f64::from(from)).abs() * f64::from(self.pixels_per_step)
    }

    fn axis(&self, orientation: AxisOrientation) -> Option<LinearAxis<f32, Rgb565>> {
        let (first, length) = self.axis?;
        let mut ends = (self.value(first), self.value(first + length));
        if self.reversed {
            ends = (ends.1, ends.0);
        }
        let position = match orientation {
            AxisOrientation::Horizontal => AxisPosition::Bottom,
            AxisOrientation::Vertical => AxisPosition::Left,
        };
        let axis = LinearAxis::new(ends.0, ends.1, orientation, position);
        Some(axis.show_line(false).show_ticks(false).show_labels(false))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    /// Steps on the two scales.
    At(i32, i32),
    /// A point with a NaN or infinite coordinate.
    Nowhere(f32, f32),
}

#[derive(Debug, Clone, Copy)]
struct Connection {
    width: u32,
    pattern: LinePattern,
}

#[derive(Debug, Clone)]
struct Case {
    x: Scale,
    y: Scale,
    points: Vec<Place>,
    shape: PointShape,
    size: u32,
    border: Option<u32>,
    sizes: Option<SizeMapping>,
    /// Number of colours and strategy.
    colors: Option<(i32, ColorMappingStrategy)>,
    collisions: CollisionSettings,
    connection: Option<Connection>,
    background: bool,
    margins: Margins,
    viewport: Rectangle,
    /// The display that cuts off a part.
    small: Rectangle,
}

const SHAPES: [PointShape; 7] = [
    PointShape::Circle,
    PointShape::Square,
    PointShape::Diamond,
    PointShape::Triangle,
    PointShape::Cross,
    PointShape::X,
    PointShape::Star,
];

impl Case {
    /// A case whose collisions are certain.
    fn random(random: &mut Random) -> Self {
        loop {
            let mut case = Self::candidate(random);
            if case.settle_collisions(random) {
                return case;
            }
        }
    }

    fn candidate(random: &mut Random) -> Self {
        let (x, y) = (Scale::random(random), Scale::random(random));
        let connection = random.one_in(2).then(|| Connection {
            width: match random.range(0, 11) {
                0 => 0,
                1 => random.pick(&[24, 40, 64, 100]),
                2..=6 => 1,
                _ => random.range(2, 8) as u32,
            },
            pattern: random.pick(&[LinePattern::Solid, LinePattern::Dashed, LinePattern::Dotted]),
        });
        let wide = connection.is_some_and(|c| c.width > 8);

        let most = match random.range(0, 24) {
            0 if !wide => 256,
            1..=8 if !wide => 40,
            _ => 8,
        };
        let count = random.range(if most == 256 { 200 } else { 1 }, most);
        let steps = |random: &mut Random, scale: &Scale| random.range(0, scale.span);
        let mut points: Vec<_> = (0..count)
            .map(|_| Place::At(steps(random, &x), steps(random, &y)))
            .collect();
        // Horizontal and vertical lines, on which dashes are exact.
        if random.one_in(3) {
            for i in 1..points.len() {
                let (Place::At(px, py), Place::At(qx, qy)) = (points[i - 1], points[i]) else {
                    continue;
                };
                points[i] = if random.one_in(2) {
                    Place::At(px, qy)
                } else {
                    Place::At(qx, py)
                };
            }
        }
        let mut case = Self {
            x,
            y,
            points,
            shape: random.pick(&SHAPES),
            size: match random.range(0, 9) {
                0 => random.range(1, 4) as u32,
                1..=4 => random.range(5, 12) as u32,
                _ => random.range(1, 40) as u32,
            },
            border: (!random.one_in(2)).then(|| match random.range(0, 7) {
                0 => random.range(6, 24) as u32,
                n => n as u32 / 2,
            }),
            sizes: None,
            colors: random.one_in(2).then(|| {
                let strategy = random.pick(&[
                    ColorMappingStrategy::ValueBased,
                    ColorMappingStrategy::IndexBased,
                    ColorMappingStrategy::DistanceBased,
                ]);
                (random.pick(&[1, 2, 3, 5, 9, 16, 4, 7]), strategy)
            }),
            collisions: CollisionSettings {
                enabled: most <= 40 && random.one_in(2),
                min_distance: match random.range(0, 3) {
                    0 => 0,
                    1 | 2 => random.range(1, 10) as u32,
                    _ => random.range(11, 60) as u32,
                },
                strategy: random.pick(&[
                    CollisionStrategy::Hide,
                    CollisionStrategy::Offset,
                    CollisionStrategy::Merge,
                    CollisionStrategy::None,
                ]),
            },
            connection,
            background: random.one_in(2),
            margins: Margins::all(0),
            viewport: Rectangle::zero(),
            small: Rectangle::zero(),
        };
        // Lines without markers.
        if case.connection.is_some() && random.one_in(4) {
            (case.shape, case.size) = (PointShape::Star, 0);
        }
        if random.one_in(3) {
            case.sizes = Some(case.random_sizes(random));
        }
        if matches!(case.shape, PointShape::Cross | PointShape::X) {
            case.size = case.size.max(2);
            if let Some(sizes) = &mut case.sizes {
                sizes.min_size += 1;
                sizes.max_size += 1;
            }
        }
        case.leave_out_some_points(random);
        case.reach_both_ends(random);
        case.place_the_viewport(random);
        if case.collisions.enabled && random.one_in(2) {
            case.aim_at_the_limit(random);
        }
        case
    }

    fn random_sizes(&self, random: &mut Random) -> SizeMapping {
        let scaling = random.pick(&[
            SizeScaling::Linear,
            SizeScaling::Linear,
            SizeScaling::SquareRoot,
            SizeScaling::Logarithmic,
        ]);
        let min_size = random.range(1, 8) as u32;
        // Often a whole number of pixels per step, so that sizes are exact.
        let whole = 32 / self.y.span.max(2);
        let range = if whole > 0 && !random.one_in(3) {
            random.range(1, whole) * self.y.span.max(2)
        } else {
            random.range(0, 32)
        };
        SizeMapping {
            min_size,
            max_size: min_size + range as u32,
            scaling,
        }
    }

    fn leave_out_some_points(&mut self, random: &mut Random) {
        if random.one_in(3) && self.points.len() > 2 {
            for _ in 0..random.range(1, 3) {
                let i = random.range(0, self.points.len() as i32 - 1) as usize;
                let bad = random.pick(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY]);
                self.points[i] = Place::Nowhere(
                    if random.one_in(2) { 1.0 } else { bad },
                    if random.one_in(2) { bad } else { f32::NAN },
                );
            }
        }
    }

    /// Makes the data reach from step 0 to `span`; without two finite points it
    /// is flat.
    fn reach_both_ends(&mut self, random: &mut Random) {
        let mut finite: Vec<usize> = (0..self.points.len())
            .filter(|&i| matches!(self.points[i], Place::At(..)))
            .collect();
        if finite.is_empty() {
            self.points[0] = Place::At(0, 0);
            finite.push(0);
        }
        if finite.len() < 2 {
            // A single point. Its place in a plot with an even number of pixels
            // is only certain if an axis gives it.
            self.points[finite[0]] = Place::At(0, 0);
            for scale in [&mut self.x, &mut self.y] {
                scale.span = 0;
                if scale.axis.is_none() {
                    scale.pixels_per_step = 0;
                    scale.length |= 1;
                }
            }
            return;
        }
        for horizontal in [true, false] {
            let low = random.range(0, finite.len() as i32 - 1) as usize;
            let high = (low + random.range(1, finite.len() as i32 - 1) as usize) % finite.len();
            for (i, step) in [
                (low, 0),
                (high, if horizontal { self.x.span } else { self.y.span }),
            ] {
                if let Place::At(x, y) = &mut self.points[finite[i]] {
                    *(if horizontal { x } else { y }) = step;
                }
            }
        }
    }

    /// Looks for two points at a distance of a whole number of pixels, and makes
    /// that the one from which points do not collide. The two become the first
    /// ones that are shown, so that no other point can hide them.
    fn aim_at_the_limit(&mut self, random: &mut Random) {
        let shown: Vec<_> = (0..self.points.len())
            .filter(|&i| self.is_shown(i))
            .collect();
        let mut pairs = Vec::new();
        for (n, &i) in shown.iter().enumerate() {
            for &j in &shown[..n] {
                let (Place::At(ax, ay), Place::At(bx, by)) = (self.points[i], self.points[j])
                else {
                    unreachable!();
                };
                let between = self.pixel(ax, ay) - self.pixel(bx, by);
                let distance = f64::from(squared_length(between)).sqrt();
                let sizes = self.size_range(i).0 .0 + self.size_range(j).0 .0;
                let rest = distance as i32 - sizes as i32 / 2;
                if distance.fract() == 0.0 && sizes % 2 == 0 && rest >= 0 {
                    let slanted = between.x != 0 && between.y != 0;
                    pairs.push((slanted, j, i, rest as u32));
                }
            }
        }
        // Most are on one row or column.
        if pairs.iter().any(|pair| pair.0) && !random.one_in(3) {
            pairs.retain(|pair| pair.0);
        }
        if pairs.is_empty() {
            return;
        }
        // `j` comes before `i`, so the second swap does not move it.
        let (_, j, i, rest) = random.pick(&pairs);
        self.points.swap(shown[0], j);
        self.points.swap(shown[1], i);
        self.collisions.min_distance = rest;
    }

    fn place_the_viewport(&mut self, random: &mut Random) {
        let mut margin = || {
            if random.one_in(3) {
                0
            } else {
                random.range(0, 14) as u32
            }
        };
        self.margins = Margins::new(margin(), margin(), margin(), margin());
        let mut size = Size::new(
            self.x.length as u32 + self.margins.horizontal(),
            self.y.length as u32 + self.margins.vertical(),
        );
        // Margins that leave nothing.
        if random.one_in(40) {
            size.width = random.range(0, self.margins.horizontal() as i32) as u32;
        }
        self.viewport = Rectangle::new(
            Point::new(random.range(-60, 60), random.range(-60, 60)),
            size,
        );
        // A part of the large display that shows something of the viewport.
        let mut side = |start: i32, length: u32| {
            let from = random.range(start - 20, start + length as i32);
            (from, random.range(1, length as i32 + 40) as u32)
        };
        let (left, width) = side(self.viewport.top_left.x, size.width);
        let (top, height) = side(self.viewport.top_left.y, size.height);
        self.small = Rectangle::new(Point::new(left, top), Size::new(width, height));
    }

    /// Gives points whose collision is not certain the place of an accepted
    /// one. `false` if that is not possible.
    fn settle_collisions(&mut self, random: &mut Random) -> bool {
        if !self.collisions.enabled {
            return true;
        }
        let certain_sizes = (0..self.points.len()).all(|i| self.size_range(i).1);
        if self.collisions.strategy == CollisionStrategy::None {
            return true;
        }
        if !certain_sizes {
            return false;
        }
        for _ in 0..200 {
            let Err(unclear) = self.accepted() else {
                return true;
            };
            let Place::At(x, y) = self.points[unclear] else {
                unreachable!();
            };
            // Points at an end of the data stay.
            let ends = |v: i32, scale: &Scale| v == 0 || v == scale.span;
            if ends(x, &self.x) || ends(y, &self.y) || unclear == 0 {
                return false;
            }
            self.points[unclear] = self.points[random.range(0, unclear as i32 - 1) as usize];
        }
        false
    }

    // ---- The chart ----

    fn large(&self) -> Rectangle {
        Rectangle::new(
            self.viewport.top_left - Point::new_equal(REACH),
            self.viewport.size + Size::new_equal(2 * REACH as u32),
        )
    }

    fn draw(&self, collisions: CollisionSettings, area: Rectangle) -> Display {
        let mut builder = ScatterChart::builder()
            .point_shape(self.shape)
            .point_size(self.size)
            .point_color(color(MARKER))
            .with_collision_detection(collisions)
            // Not the ones that count.
            .margins(Margins::new(3, 1, 4, 1));
        if let Some(width) = self.border {
            builder = builder.point_border(BorderStyle {
                color: color(BORDER),
                width,
            });
        }
        if let Some(mapping) = self.sizes {
            builder = builder.with_size_mapping(mapping);
        }
        if let Some((count, strategy)) = self.colors {
            builder = builder.with_color_mapping(ColorMapping {
                colors: (0..count as u8).map(|i| color(PALETTE + i)).collect(),
                strategy,
            });
        }
        if let Some(connection) = self.connection {
            builder = builder.with_connections(ConnectionStyle {
                color: color(LINE),
                width: connection.width,
                pattern: connection.pattern,
            });
        }
        if let Some(axis) = self.x.axis(AxisOrientation::Horizontal) {
            builder = builder.with_x_axis(axis);
        }
        if let Some(axis) = self.y.axis(AxisOrientation::Vertical) {
            builder = builder.with_y_axis(axis);
        }
        let chart = builder.build().unwrap();

        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for place in &self.points {
            let (x, y) = match *place {
                Place::At(x, y) => (self.x.value(x), self.y.value(y)),
                Place::Nowhere(x, y) => (x, y),
            };
            data.push(Point2D::new(x, y)).unwrap();
        }
        let config = ChartConfig {
            background_color: self.background.then(|| color(BACKGROUND)),
            margins: self.margins,
            ..ChartConfig::default()
        };
        let mut display = Display::new(area);
        chart
            .draw(&data, &config, self.viewport, &mut display)
            .unwrap();
        display
    }

    // ---- The reference: values ----

    fn plot_is_empty(&self) -> bool {
        self.viewport.size.width <= self.margins.horizontal()
            || self.viewport.size.height <= self.margins.vertical()
    }

    /// Pixel of the left and of the bottom end of the plot area.
    fn corner(&self) -> Point {
        let Rectangle { top_left, size } = self.viewport;
        Point::new(
            top_left.x + self.margins.left as i32,
            top_left.y + size.height as i32 - self.margins.bottom as i32 - 1,
        )
    }

    fn is_shown(&self, index: usize) -> bool {
        matches!(self.points[index], Place::At(x, y) if self.x.shows(x) && self.y.shows(y))
    }

    /// The pixel of a point that is shown.
    fn pixel(&self, x: i32, y: i32) -> Point {
        let along = |scale: &Scale, step: i32| scale.pixel(step.into()) as i32;
        self.corner() + Point::new(along(&self.x, x), -along(&self.y, y))
    }

    /// Smallest and largest size that a point may have, and whether the size is
    /// certain.
    fn size_range(&self, index: usize) -> ((u32, u32), bool) {
        let (Some(mapping), Place::At(_, y)) = (self.sizes, self.points[index]) else {
            return ((self.size, self.size), true);
        };
        let (min, range) = (mapping.min_size, mapping.max_size - mapping.min_size);
        let flat = self.y.span == 0;
        let part = if flat {
            0.5
        } else {
            f64::from(y) / f64::from(self.y.span)
        };
        let scaled = match mapping.scaling {
            SizeScaling::Linear => part,
            SizeScaling::SquareRoot => part.sqrt(),
            SizeScaling::Logarithmic => part.ln_1p() / 2f64.ln(),
        };
        // The smallest and the largest value have the ends of the range.
        let exact = mapping.scaling == SizeScaling::Linear || part == 0.0 || part == 1.0;
        let error = if exact {
            0.0
        } else {
            (0.05 * f64::from(range)).max(1.0)
        };
        let size = scaled * f64::from(range);
        let low = (size - error).floor().max(0.0) as u32;
        let high = (size + error).ceil().min(range.into()) as u32;
        ((min + low, min + high), low == high)
    }

    fn colors(&self, index: usize) -> Colors {
        let Some((count, strategy)) = self.colors else {
            return 1 << MARKER;
        };
        let last = count - 1;
        let palette = |i: i32| 1 << (PALETTE + i as u8);
        let Place::At(x, y) = self.points[index] else {
            unreachable!();
        };
        match strategy {
            ColorMappingStrategy::IndexBased => palette(index as i32 % count),
            ColorMappingStrategy::ValueBased => {
                // In the middle if all values are equal.
                let (part, whole) = if self.y.span == 0 {
                    (1, 2)
                } else {
                    (y, self.y.span)
                };
                palette(part * last / whole)
            }
            ColorMappingStrategy::DistanceBased => {
                let squared = |place: &Place| match *place {
                    Place::At(x, y) => {
                        let (x, y) = (self.x.value(x), self.y.value(y));
                        f64::from(x).powi(2) + f64::from(y).powi(2)
                    }
                    Place::Nowhere(..) => 0.0,
                };
                let farthest = self.points.iter().map(squared).fold(0.0, f64::max);
                let own = squared(&Place::At(x, y));
                // The colours change at equal steps of the distance. All of
                // these numbers are integers times 2^-4.
                let reached = |i: &i32| {
                    own > 0.0 && f64::from(i * i) * farthest <= f64::from(last * last) * own
                };
                palette((1..=last).rev().find(reached).unwrap_or(0))
            }
        }
    }

    // ---- The reference: collisions ----

    /// Index and pixel of each point that has a marker, or the index of the
    /// first point for which that is not certain.
    fn accepted(&self) -> Result<Vec<(usize, Point)>, usize> {
        let settings = self.collisions;
        let mut accepted: Vec<(usize, Point)> = Vec::new();
        for index in (0..self.points.len()).filter(|&i| self.is_shown(i)) {
            let Place::At(x, y) = self.points[index] else {
                unreachable!();
            };
            let mut at = self.pixel(x, y);
            if settings.enabled && settings.strategy != CollisionStrategy::None {
                let answers = accepted.iter().map(|&(other, place)| {
                    self.collide(at - place, self.size_range(index).0 .0, other)
                });
                let answers: Vec<_> = answers.collect();
                if answers.contains(&Some(true)) {
                    if settings.strategy != CollisionStrategy::Offset {
                        continue;
                    }
                    at = self.moved(at);
                } else if answers.contains(&None) {
                    return Err(index);
                }
            }
            accepted.push((index, at));
        }
        Ok(accepted)
    }

    /// Whether a point of `size` collides with the accepted point `other`, if
    /// that is certain; see the head of this file.
    fn collide(&self, distance: Point, size: u32, other: usize) -> Option<bool> {
        let sizes = f64::from(size + self.size_range(other).0 .0);
        let limit = sizes / 2.0 + f64::from(self.collisions.min_distance);
        let (dx, dy) = (distance.x.abs(), distance.y.abs());
        // Square roots of these integers are not close to a limit unless they
        // are equal to it.
        let distance = f64::from(dx * dx + dy * dy).sqrt();
        let error = if APPROXIMATE_ROOT && dx <= SHORT && dy <= SHORT {
            0.07
        } else {
            0.0
        };
        if distance * (1.0 - error) >= limit {
            return Some(false);
        }
        if SHORT_DISTANCES_ARE_WRONG && dx <= SHORT && dy <= SHORT && distance > 0.0 {
            return None;
        }
        (distance * (1.0 + error) < limit.floor()).then_some(true)
    }

    /// A colliding point after `CollisionStrategy::Offset`.
    fn moved(&self, at: Point) -> Point {
        let by = self.collisions.min_distance as i32;
        let along = |v: i32, first: i32, last: i32| {
            if v + by <= last {
                v + by
            } else if v - by >= first {
                v - by
            } else {
                last
            }
        };
        let Point { x: left, y: bottom } = self.corner();
        Point::new(
            along(at.x, left, left + self.x.length - 1),
            along(at.y, bottom - self.y.length + 1, bottom),
        )
    }

    // ---- The reference: drawing ----

    fn reference(&self, seen: &mut Seen) -> Picture {
        let mut picture = Picture::new(self.large());
        if self.background {
            for p in self.viewport.points() {
                picture.paint(p.x, p.y, 1 << BACKGROUND, true);
            }
        }
        if self.plot_is_empty() {
            return picture;
        }
        let accepted = self.accepted().expect("collisions are certain");
        if let Some(connection) = self.connection.filter(|c| c.width > 0) {
            self.paint_connections(connection, &accepted, &mut picture, seen);
        }
        for &(index, at) in &accepted {
            let ((low, high), _) = self.size_range(index);
            self.paint_marker(at, low, high, self.colors(index), &mut picture);
        }
        // The chart is clipped to its viewport.
        for p in self.large().points() {
            if !self.viewport.contains(p) {
                *picture.at(p.x, p.y) = 1 << 0;
            }
        }

        let shown = (0..self.points.len()).filter(|&i| self.is_shown(i)).count();
        seen.hidden += shown - accepted.len();
        seen.left_out += self.points.len() - shown;
        for &(index, at) in &accepted {
            if let Place::At(x, y) = self.points[index] {
                seen.moved += usize::from(at != self.pixel(x, y));
            }
        }
        picture
    }

    fn paint_marker(&self, at: Point, low: u32, high: u32, fill: Colors, picture: &mut Picture) {
        if low == high {
            paint_marker(self.shape, at, low, self.border, fill, picture);
            return;
        }
        // On its own, the marker of each size leaves pixels untouched; together
        // they tell what is possible.
        let reach = high as i32 / 2 + 2 + self.border.unwrap_or(0) as i32;
        let area = Rectangle::with_center(at, Size::new_equal(2 * reach as u32 + 1));
        let mut all = vec![0; (area.size.width * area.size.height) as usize];
        for size in low..=high {
            let mut one = Picture::new(area);
            paint_marker(self.shape, at, size, self.border, fill, &mut one);
            for (all, one) in all.iter_mut().zip(one.pixels) {
                *all |= one;
            }
        }
        for (p, colors) in area.points().zip(all) {
            if colors != UNTOUCHED {
                let certain = colors & UNTOUCHED == 0;
                picture.paint(p.x, p.y, colors & !UNTOUCHED, certain);
            }
        }
    }

    fn paint_connections(
        &self,
        connection: Connection,
        accepted: &[(usize, Point)],
        picture: &mut Picture,
        seen: &mut Seen,
    ) {
        let start = Some(Phase {
            length: 0.0,
            error: 0.0,
        });
        let mut phase = start;
        let mut previous: Option<((i32, i32), Option<Point>)> = None;
        for (index, &place) in self.points.iter().enumerate() {
            let Place::At(x, y) = place else {
                // The line breaks and the pattern starts anew.
                (previous, phase) = (None, start);
                continue;
            };
            let marker = accepted.iter().find(|(i, _)| *i == index).map(|a| a.1);
            if self.is_shown(index) && marker.is_none() {
                continue;
            }
            if let Some((from, from_marker)) = previous {
                if let (Some(a), Some(b)) = (from_marker, marker) {
                    let dash = Dash::new(connection, a, b, phase);
                    for p in line_pixels(a, b, connection.width) {
                        if let Some(certain) = dash.covers(p) {
                            picture.paint(p.x, p.y, 1 << LINE, certain);
                        }
                    }
                    phase = dash.end();
                    seen.exact_dashes += usize::from(
                        connection.pattern != LinePattern::Solid
                            && phase.is_some_and(|p| p.error == 0.0 && p.length > 6.0),
                    );
                } else if let Some(ends) = self.cut(from, (x, y)) {
                    let [a, b] = ends;
                    let a = from_marker.map_or(a, |p| vec![p]);
                    let b = marker.map_or(b, |p| vec![p]);
                    let solid = connection.pattern == LinePattern::Solid;
                    paint_one_of(&a, &b, connection.width, solid, picture);
                    phase = None;
                    seen.cut += 1;
                }
            }
            previous = Some(((x, y), marker));
        }
    }

    /// The pixels where the part of a segment that is inside the axis ranges
    /// may start and end.
    fn cut(&self, from: (i32, i32), to: (i32, i32)) -> Option<[Vec<Point>; 2]> {
        // Parts of the segment as fractions, compared without rounding.
        let less = |a: (i32, i32), b: (i32, i32)| a.0 * b.1 < b.0 * a.1;
        let (mut enter, mut leave) = ((0, 1), (1, 1));
        for (scale, a, b) in [(&self.x, from.0, to.0), (&self.y, from.1, to.1)] {
            if scale.axis.is_none() {
                continue;
            }
            let (first, last) = scale.range();
            if a == b {
                if !scale.shows(a) {
                    return None;
                }
                continue;
            }
            let (near, far) = if b > a { (first, last) } else { (last, first) };
            let part = |limit: i32| ((limit - a) * (b - a).signum(), (b - a).abs());
            if less(enter, part(near)) {
                enter = part(near);
            }
            if less(part(far), leave) {
                leave = part(far);
            }
        }
        if less(leave, enter) {
            return None;
        }
        let pixels = |part: (i32, i32)| {
            // Exact on a step, else one of the pixels around the place.
            let along = |scale: &Scale, a: i32, b: i32| {
                let step = a * part.1 + (b - a) * part.0;
                let at = scale.pixel(f64::from(step) / f64::from(part.1));
                if step % part.1 == 0 || scale.pixels_per_step == 0 {
                    let at = at.round() as i32;
                    return at..=at;
                }
                let last = scale.length - 1;
                // If the place is a whole pixel, rounding must not lose either
                // neighbour.
                const NOISE: f64 = 1e-6;
                let low = (at - 1.0 - NOISE).ceil().max(0.0) as i32;
                low..=((at + 1.0 + NOISE).floor() as i32).min(last)
            };
            let rows = along(&self.y, from.1, to.1);
            let corner = self.corner();
            along(&self.x, from.0, to.0)
                .flat_map(|x| rows.clone().map(move |y| corner + Point::new(x, -y)))
                .collect()
        };
        Some([pixels(enter), pixels(leave)])
    }
}

/// What the cases covered.
#[derive(Debug, Default)]
struct Seen {
    hidden: usize,
    moved: usize,
    left_out: usize,
    cut: usize,
    exact_dashes: usize,
}

// ----------------------------------------------------------- lines, dashes

fn squared_length(p: Point) -> i32 {
    p.x * p.x + p.y * p.y
}

/// The pixels of a solid connection line. It is thinned while
/// `(width + 1) * length` is above what embedded-graphics can stroke.
fn line_pixels(a: Point, b: Point, mut width: u32) -> impl Iterator<Item = Point> {
    let squared = i64::from(squared_length(b - a));
    while width > 1 && squared * (2 * (i64::from(width) + 1)).pow(2) > i64::from(i32::MAX) {
        width -= 1;
    }
    Line::new(a, b)
        .into_styled(PrimitiveStyle::with_stroke(color(LINE), width))
        .pixels()
        .map(|Pixel(p, _)| p)
}

/// Paints a line from one of `starts` to one of `ends`. What all of them cover
/// is certain, unless the line is not solid.
fn paint_one_of(starts: &[Point], ends: &[Point], width: u32, solid: bool, picture: &mut Picture) {
    let area = picture.area;
    let mut covered = vec![0u8; picture.pixels.len()];
    let place = |p: Point| {
        let p = p - area.top_left;
        p.y as usize * area.size.width as usize + p.x as usize
    };
    let mut lines = 0;
    let mut union = Vec::new();
    for &a in starts {
        for &b in ends {
            for p in line_pixels(a, b, width) {
                // The bounds are checked by `paint`.
                if let Some(count) = covered.get_mut(place(p)) {
                    if *count == 0 {
                        union.push(p);
                    }
                    // Lines before this one that did not cover it leave it
                    // behind for good.
                    if *count == lines {
                        *count += 1;
                    } else if *count == 0 {
                        *count = u8::MAX;
                    }
                }
            }
            lines += 1;
        }
    }
    for p in union {
        let certain = solid && covered[place(p)] == lines;
        picture.paint(p.x, p.y, 1 << LINE, certain);
    }
}

/// Length of line since the pattern started, and how far it may be off.
#[derive(Clone, Copy)]
struct Phase {
    length: f64,
    error: f64,
}

/// The pattern on one segment.
struct Dash {
    from: Point,
    delta: Point,
    length: f64,
    /// Lengths of a dash and of a dash with its gap; `None` for a solid line.
    pattern: Option<(f64, f64)>,
    /// `None` if nothing is known.
    phase: Option<Phase>,
}

impl Dash {
    fn new(connection: Connection, a: Point, b: Point, phase: Option<Phase>) -> Self {
        let unit = f64::from(connection.width.max(2));
        let delta = b - a;
        let sloping = delta.x != 0 && delta.y != 0;
        Self {
            from: a,
            delta,
            length: f64::from(squared_length(delta)).sqrt(),
            pattern: match connection.pattern {
                LinePattern::Solid => None,
                LinePattern::Dashed => Some((3.0 * unit, 5.0 * unit)),
                LinePattern::Dotted => Some((unit, 2.0 * unit)),
            },
            phase: phase.map(|p| Phase {
                error: p.error + if sloping { 0.1 } else { 0.0 },
                ..p
            }),
        }
    }

    fn end(&self) -> Option<Phase> {
        self.phase.map(|p| Phase {
            length: p.length + self.length,
            ..p
        })
    }

    /// Whether a pixel of the solid line is drawn: `Some(true)` for yes,
    /// `None` for no, and `Some(false)` if it is not certain.
    fn covers(&self, p: Point) -> Option<bool> {
        let Some((on, period)) = self.pattern else {
            return Some(true);
        };
        let Some(phase) = self.phase else {
            return Some(false);
        };
        let from_start = p - self.from;
        let along = if self.length == 0.0 {
            0.0
        } else {
            let dot = from_start.x * self.delta.x + from_start.y * self.delta.y;
            f64::from(dot) / self.length
        };
        if along < 0.0 || along > self.length {
            return Some(false);
        }
        let place = (phase.length + along).rem_euclid(period);
        let to_change = place.min((place - on).abs()).min(period - place);
        if to_change < phase.error {
            return Some(false);
        }
        (place < on).then_some(true)
    }
}

// ----------------------------------------------------------------- markers

fn paint_marker(
    shape: PointShape,
    at: Point,
    size: u32,
    border: Option<u32>,
    fill: Colors,
    picture: &mut Picture,
) {
    let half = size as i32 / 2;
    let corner = at - Point::new_equal(half);
    let circle = Circle::new(corner, size);
    let square = Rectangle::new(corner, Size::new_equal(size));
    let filled = PrimitiveStyle::with_fill(color(MARKER));
    let border = border.filter(|&width| width > 0);
    match shape {
        PointShape::Circle => picture.primitive(circle.into_styled(filled).pixels(), fill),
        PointShape::Square => picture.primitive(square.into_styled(filled).pixels(), fill),
        PointShape::Cross | PointShape::X => {
            let ends = if shape == PointShape::Cross {
                [Point::new(0, half), Point::new(half, 0)]
            } else {
                [Point::new(half, half), Point::new(half, -half)]
            };
            let stroke = PrimitiveStyle::with_stroke(color(MARKER), 2);
            for end in ends {
                let line = Line::new(at - end, at + end);
                picture.primitive(line.into_styled(stroke).pixels(), fill);
            }
        }
        PointShape::Diamond | PointShape::Triangle => {
            for y in -half..=half {
                for x in -half..=half {
                    // Twice the distance from the slanted edge, along the row;
                    // below 0 outside.
                    let inside = if shape == PointShape::Diamond {
                        2 * (half - x.abs() - y.abs())
                    } else {
                        y + half - 2 * x.abs()
                    };
                    let bottom = shape == PointShape::Triangle && y == half;
                    let certain = (x, y) == (0, 0) || inside > 1 && !bottom;
                    if inside >= -1 {
                        picture.paint(at.x + x, at.y + y, fill, certain);
                    }
                }
            }
        }
        PointShape::Star => {
            // The border is inside. The fill shows if there is room for it.
            let colors = match border {
                Some(width) if size >= 5 * width => fill | 1 << BORDER,
                Some(_) => 1 << BORDER,
                None => fill,
            };
            for (p, certain) in star(size) {
                picture.paint(corner.x + p.x, corner.y + p.y, colors, *certain);
            }
            return;
        }
    }
    if let Some(width) = border {
        let stroke = PrimitiveStyle::with_stroke(color(BORDER), width);
        if shape == PointShape::Square {
            picture.primitive(square.into_styled(stroke).pixels(), 1 << BORDER);
        } else {
            // Around every other shape it is a circle.
            picture.primitive(circle.into_styled(stroke).pixels(), 1 << BORDER);
        }
    }
}

/// The pixels of a star in its box, and whether each is certain.
fn star(size: u32) -> &'static [(Point, bool)] {
    static STARS: std::sync::LazyLock<Vec<Vec<(Point, bool)>>> =
        std::sync::LazyLock::new(|| (0..=48).map(star_pixels).collect());
    &STARS[size as usize]
}

fn star_pixels(n: i32) -> Vec<(Point, bool)> {
    let pixels = Rectangle::new(Point::zero(), Size::new_equal(n as u32)).points();
    if n < 5 {
        // 1 and 2 are squares. 3 and 4 have a tip, a full row for the arms and
        // two feet in the bottom corners.
        let axis = |x: i32| (2 * x - (n - 1)).abs() <= 1;
        let drawn = |p: &Point| match p.y {
            _ if n < 3 => true,
            1 => true,
            y if y == n - 1 => p.x == 0 || p.x == n - 1,
            _ => axis(p.x),
        };
        return pixels.filter(drawn).map(|p| (p, true)).collect();
    }
    let (thin, thick) = (star_outline(n, 0.38), star_outline(n, 0.5));
    let around = |p: Point| {
        [-1.0, 0.0, 1.0].into_iter().flat_map(move |dx| {
            [-1.0, 0.0, 1.0]
                .into_iter()
                .map(move |dy| (f64::from(p.x) + 0.5 + dx, f64::from(p.y) + 0.5 + dy))
        })
    };
    pixels
        .filter(|&p| around(p).any(|q| contains(&thick, q)))
        .map(|p| (p, around(p).all(|q| contains(&thin, q))))
        .collect()
}

/// The ten corners of a star that fills a box of `n` pixels. The inner ones are
/// `inner` times as far from the centre as the tips.
fn star_outline(n: i32, inner: f64) -> Vec<(f64, f64)> {
    let angle = |i: i32| f64::from(i) * std::f64::consts::PI / 5.0;
    let (right, bottom) = (angle(2).sin(), 1.0 - angle(4).cos());
    (0..10)
        .map(|i| {
            let radius = if i % 2 == 0 { 1.0 } else { inner };
            let x = radius * angle(i).sin() / right;
            let y = (1.0 - radius * angle(i).cos()) / bottom;
            ((x + 1.0) / 2.0 * f64::from(n), y * f64::from(n))
        })
        .collect()
}

fn contains(outline: &[(f64, f64)], (x, y): (f64, f64)) -> bool {
    let next = outline.iter().cycle().skip(1);
    let crossed = outline
        .iter()
        .zip(next)
        .filter(|(a, b)| (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
    crossed.count() % 2 == 1
}

// ------------------------------------------------------------------- tests

#[test]
fn random_charts_match_the_reference() {
    let mut random = Random(SEED);
    let mut seen = Seen::default();
    for number in 0..CASES {
        let case = Case::random(&mut random);
        let fail = |what: &str| -> ! {
            panic!("{what}\nseed {SEED:#x}, case {number}: {case:?}");
        };
        let large = case.draw(case.collisions, case.large());
        if large.outside > 0 {
            fail("drawn far outside of the viewport");
        }

        let want = case.reference(&mut seen);
        let both = large.pixels.iter().zip(&want.pixels);
        for (i, (&got, &want)) in both.enumerate() {
            if want & (1 << got) == 0 {
                let allowed: Vec<_> = (0..32).filter(|bit| want & (1 << bit) != 0).collect();
                fail(&format!(
                    "pixel {:?} has colour {got}, allowed are {allowed:?} \
                     (0 untouched, 1 background, 2 line, 3 border, 4 marker, then the palette)",
                    large.place(i)
                ));
            }
        }

        let small = case.draw(case.collisions, case.small);
        for (i, &got) in small.pixels.iter().enumerate() {
            let p = small.place(i);
            if large.index(p).map_or(0, |_| large.get(p)) != got {
                fail(&format!(
                    "pixel {p:?} has colour {got} on the small display"
                ));
            }
        }

        if case.collisions.enabled && case.collisions.strategy == CollisionStrategy::None {
            let disabled = CollisionSettings {
                enabled: false,
                ..case.collisions
            };
            let other = case.draw(disabled, case.large());
            let same = other
                .pixels
                .iter()
                .zip(&large.pixels)
                .position(|(a, b)| a != b);
            if let Some(i) = same {
                fail(&format!(
                    "pixel {:?} differs from the picture without collision detection",
                    large.place(i)
                ));
            }
        }
    }

    // The generator reaches what this test is for.
    println!("{seen:?}");
    let Seen {
        hidden,
        moved,
        left_out,
        cut,
        exact_dashes,
    } = seen;
    for count in [hidden, moved, left_out, cut, exact_dashes] {
        assert!(count >= 200, "{seen:?}");
    }
}

/// What the random pictures leave open about a star, for one star alone.
#[test]
fn stars_fill_their_box_and_are_symmetric() {
    let mut random = Random(SEED);
    let flat = Scale {
        base: 0,
        unit: 1.0,
        span: 0,
        axis: None,
        reversed: false,
        pixels_per_step: 0,
        length: 1,
    };
    for size in 1..=34 {
        for border in [None, Some(0), Some(1), Some(2), Some(7)] {
            let at = Point::new(random.range(-30, 30), random.range(-30, 30));
            let mut case = Case::candidate(&mut random);
            (case.x, case.y, case.points) = (flat, flat, vec![Place::At(0, 0)]);
            (case.shape, case.size, case.border) = (PointShape::Star, size, border);
            (case.sizes, case.colors, case.connection) = (None, None, None);
            case.collisions.enabled = false;
            // A plot of one pixel at `at`, with room for the star around it.
            (case.background, case.margins) = (false, Margins::all(20));
            case.viewport = Rectangle::new(at - Point::new_equal(20), Size::new_equal(41));

            let display = case.draw(case.collisions, case.large());
            let what = format!("seed {SEED:#x}, size {size}, border {border:?}, at {at:?}");
            let drawn = |x: i32, y: i32| display.get(at + Point::new(x, y));
            let half = size as i32 / 2;
            let (first, last) = (-half, size as i32 - 1 - half);
            let (mut fills, mut touched) = (0, [false; 4]);
            for (i, &got) in display.pixels.iter().enumerate() {
                let p = display.place(i) - at;
                if got == 0 {
                    continue;
                }
                assert!(
                    (first..=last).contains(&p.x) && (first..=last).contains(&p.y),
                    "{what}: {p:?} is outside of the box"
                );
                assert_eq!(
                    drawn(first + last - p.x, p.y),
                    got,
                    "{what}: mirror of {p:?}"
                );
                for (side, hit) in
                    touched
                        .iter_mut()
                        .zip([p.x == first, p.x == last, p.y == first, p.y == last])
                {
                    *side |= hit;
                }
                fills += usize::from(got == MARKER);
                // The border has no hole.
                if got == MARKER && border.is_some_and(|w| w > 0) {
                    let sides = [(-1, 0), (1, 0), (0, -1), (0, 1)];
                    assert!(
                        sides.iter().all(|(dx, dy)| drawn(p.x + dx, p.y + dy) != 0),
                        "{what}: open border at {p:?}"
                    );
                }
            }
            assert_eq!(touched, [true; 4], "{what}: does not fill the box");
            let room = border.is_none_or(|width| size >= 5 * width);
            assert_eq!(fills > 0, room, "{what}: fill colour");
        }
    }
}
