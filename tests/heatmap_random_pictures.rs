//! Random small heatmaps, compared pixel by pixel with a reference written from
//! the documentation, and drawn again at the limits of `i32` on a display that
//! clips.
//!
//! The values are small integers times a power of two, so the colour of a cell
//! follows from integer arithmetic. The heatmap uses only `f32` and integer
//! arithmetic of its own, so the pictures are the same for every math backend.
//!
//! A failure prints the seed and the settings of its chart.
#![cfg(feature = "heatmap")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_charts::error::ChartError;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const CHARTS: u64 = 5000;
const MAX: i64 = i32::MAX as i64;
const MIN: i64 = i32::MIN as i64;

const STOPS: [Rgb565; 8] = [
    Rgb565::new(1, 0, 0),
    Rgb565::new(2, 0, 0),
    Rgb565::new(3, 0, 0),
    Rgb565::new(4, 0, 0),
    Rgb565::new(5, 0, 0),
    Rgb565::new(6, 0, 0),
    Rgb565::new(7, 0, 0),
    Rgb565::new(8, 0, 0),
];
const BORDER: Rgb565 = Rgb565::GREEN;
const BACKGROUND: Rgb565 = Rgb565::BLUE;

/// SplitMix64.
struct Random(u64);

impl Random {
    /// A number in `low..=high`.
    fn range(&mut self, low: i64, high: i64) -> i64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        low + (z % (high - low + 1) as u64) as i64
    }

    fn one_in(&mut self, n: i64) -> bool {
        self.range(1, n) == 1
    }
}

#[derive(Debug, Clone, Copy)]
enum Cell {
    Missing,
    Infinite(bool),
    /// This times `Case::unit`.
    Finite(i64),
}

/// The settings of one chart.
#[derive(Debug)]
struct Case {
    cols: usize,
    rows: usize,
    /// Row by row, `cols * rows` of them.
    cells: Vec<Cell>,
    unit: f32,
    fixed_range: Option<(i64, i64)>,
    /// Ramp stops from `from_colors` (this many colours, evenly spaced) ...
    spread: usize,
    /// ... and then from `add_stop`, in eighths, also outside 0..=8.
    added: Vec<i64>,
    gap: u32,
    border: Option<u32>,
    background: bool,
    margins: Margins,
    corner: (i64, i64),
    size: (u32, u32),
}

impl Case {
    fn random(random: &mut Random) -> Self {
        const GRIDS: [(usize, usize); 8] = [
            (0, 3),
            (1, 1),
            (1, 4),
            (5, 1),
            (2, 2),
            (3, 2),
            (4, 4),
            (6, 5),
        ];
        let (cols, rows) = GRIDS[random.range(0, 7) as usize];
        // Some grids are constant, some have no finite value at all.
        let (low, high) = if random.one_in(8) { (3, 3) } else { (-8, 8) };
        let no_finite = random.one_in(16);
        let cells = (0..cols * rows)
            .map(|_| match random.range(0, 11) {
                0 | 1 => Cell::Missing,
                2 => Cell::Infinite(random.one_in(2)),
                _ if no_finite => Cell::Missing,
                _ => Cell::Finite(random.range(low, high)),
            })
            .collect();
        // With 2^124 the difference of two values can overflow `f32`.
        let unit = [1.0, 1.0, 0.25, 2.0_f32.powi(124)][random.range(0, 3) as usize];
        let fixed_range = random.one_in(3).then(|| {
            let (a, b) = (random.range(-8, 8), random.range(-8, 8));
            (a.min(b), a.max(b))
        });
        let spread = random.range(0, 4) as usize;
        let added = (0..random.range(i64::from(spread == 0), 3))
            .map(|_| random.range(-2, 10))
            .collect();
        let mut pixels = |high| random.range(0, high) as u32;
        let margins = Margins::new(pixels(4), pixels(4), pixels(4), pixels(4));
        let size = (pixels(40), pixels(32));
        Self {
            cols,
            rows,
            cells,
            unit,
            fixed_range,
            spread,
            added,
            gap: random.range(0, 3) as u32,
            border: random.one_in(2).then(|| random.range(0, 5) as u32),
            background: random.one_in(2),
            margins,
            corner: (random.range(-20, 20), random.range(-20, 20)),
            size,
        }
    }

    fn chart(&self) -> HeatmapChart<Rgb565> {
        let mut colors = STOPS.into_iter();
        let mut ramp = if self.spread == 0 {
            ColorRamp::new()
        } else {
            let spread: Vec<_> = colors.by_ref().take(self.spread).collect();
            ColorRamp::from_colors(&spread).unwrap()
        };
        for &eighths in &self.added {
            let color = colors.next().unwrap();
            ramp.add_stop(eighths as f32 / 8.0, color).unwrap();
        }
        let mut builder = HeatmapChart::builder()
            .ramp(ramp)
            .cell_gap(self.gap)
            .margins(self.margins);
        if let Some((low, high)) = self.fixed_range {
            builder = builder.value_range(low as f32 * self.unit, high as f32 * self.unit);
        }
        if let Some(width) = self.border {
            builder = builder.cell_border(BORDER, width);
        }
        if self.background {
            builder = builder.background(BACKGROUND);
        }
        builder.build().unwrap()
    }

    // ---- The reference ----

    /// The width and height of a cell: all cells are equal, and as large as the
    /// margins and the gaps between them allow.
    fn cell_size(&self) -> Option<(i64, i64)> {
        let side = |len: u32, margins: u32, count: usize| {
            let count = count as i64;
            let free = i64::from(len) - i64::from(margins);
            let side = (free - i64::from(self.gap) * (count - 1)).max(0) / count;
            (side > 0).then_some(side)
        };
        if self.cols == 0 || self.rows == 0 {
            return None;
        }
        let m = self.margins;
        Some((
            side(self.size.0, m.left + m.right, self.cols)?,
            side(self.size.1, m.top + m.bottom, self.rows)?,
        ))
    }

    /// The lowest and highest value of the colour scale, in units.
    fn range(&self) -> Option<(i64, i64)> {
        let finite = self.cells.iter().filter_map(|c| match c {
            Cell::Finite(v) => Some(*v),
            _ => None,
        });
        self.fixed_range
            .or_else(|| Some((finite.clone().min()?, finite.max()?)))
    }

    /// The colour of a cell with a value: that of the last stop at or below it,
    /// or of the first stop if there is none.
    fn color(&self, cell: Cell, (low, high): (i64, i64)) -> Rgb565 {
        // The place of the value in the range, as `place / whole`.
        let (place, whole) = match cell {
            _ if low == high => (1, 2),
            Cell::Infinite(positive) => (i64::from(positive), 1),
            Cell::Finite(v) => (v.clamp(low, high) - low, high - low),
            Cell::Missing => unreachable!(),
        };
        // Stops as (position in 24ths, order of addition).
        let spread = (0..self.spread).map(|i| 24 * i as i64 / (self.spread as i64 - 1).max(1));
        let added = self.added.iter().map(|&eighths| 3 * eighths.clamp(0, 8));
        let stops = spread.chain(added).zip(0..);
        let below = stops.clone().filter(|s| s.0 * whole <= place * 24).max();
        let (_, index): (i64, usize) = below.or_else(|| stops.min()).unwrap();
        STOPS[index]
    }

    /// What the pixel at `(x, y)` shows if the viewport has this corner.
    fn pixel(&self, corner: (i64, i64), x: i64, y: i64) -> Option<Rgb565> {
        let inside = (corner.0..corner.0 + i64::from(self.size.0)).contains(&x)
            && (corner.1..corner.1 + i64::from(self.size.1)).contains(&y);
        // Nothing is drawn at or past `i32::MAX`.
        let background = (self.background && inside && x < MAX && y < MAX).then_some(BACKGROUND);
        let Some((width, height)) = self.cell_size() else {
            return background;
        };
        // The cell that holds a coordinate: its first pixel and its number.
        let find = |v: i64, start: i64, len: i64, count: usize| {
            (0..count)
                .map(|i| (start + i as i64 * (len + i64::from(self.gap)), i))
                .find(|&(first, _)| first <= v && v < first + len)
        };
        let start_x = corner.0 + i64::from(self.margins.left);
        let start_y = corner.1 + i64::from(self.margins.top);
        let (Some((left, col)), Some((top, row))) = (
            find(x, start_x, width, self.cols),
            find(y, start_y, height, self.rows),
        ) else {
            return background;
        };
        let cell = self.cells[row * self.cols + col];
        // A cell that reaches past `i32::MAX` is left out as a whole.
        if matches!(cell, Cell::Missing) || left + width > MAX || top + height > MAX {
            return background;
        }
        // Without a range, `draw` fails before it draws any cell.
        let Some(range) = self.range() else {
            return background;
        };
        let to_edge = (x - left)
            .min(left + width - 1 - x)
            .min(y - top)
            .min(top + height - 1 - y);
        match self.border {
            Some(border) if to_edge < i64::from(border) => Some(BORDER),
            _ => Some(self.color(cell, range)),
        }
    }

    // ---- Drawing ----

    /// Draws with the viewport at `corner` on a display around it.
    fn draw(&self, corner: (i64, i64)) -> Display {
        fn grid<const C: usize, const R: usize>(
            case: &Case,
            viewport: Rectangle,
            display: &mut Display,
        ) {
            let mut data = HeatmapData::<C, R>::new();
            for (i, &cell) in case.cells.iter().enumerate() {
                let value = match cell {
                    Cell::Missing => f32::NAN,
                    Cell::Infinite(true) => f32::INFINITY,
                    Cell::Infinite(false) => f32::NEG_INFINITY,
                    Cell::Finite(v) => v as f32 * case.unit,
                };
                data.set(i % C, i / C, value).unwrap();
            }
            let chart = case.chart();
            let size = chart.cell_size::<C, R>(viewport);
            let size = size.map(|s| (i64::from(s.width), i64::from(s.height)));
            assert_eq!(size, case.cell_size(), "cell_size");
            let want = match case.cell_size() {
                Some(_) if case.range().is_none() => Err(ChartError::InvalidConfiguration),
                _ => Ok(()),
            };
            assert_eq!(chart.draw(&data, viewport, display), want, "draw");
        }

        let top_left = Point::new(corner.0 as i32, corner.1 as i32);
        let viewport = Rectangle::new(top_left, Size::new(self.size.0, self.size.1));
        let mut display = Display::around(corner, self.size);
        match (self.cols, self.rows) {
            (0, 3) => grid::<0, 3>(self, viewport, &mut display),
            (1, 1) => grid::<1, 1>(self, viewport, &mut display),
            (1, 4) => grid::<1, 4>(self, viewport, &mut display),
            (5, 1) => grid::<5, 1>(self, viewport, &mut display),
            (2, 2) => grid::<2, 2>(self, viewport, &mut display),
            (3, 2) => grid::<3, 2>(self, viewport, &mut display),
            (4, 4) => grid::<4, 4>(self, viewport, &mut display),
            (6, 5) => grid::<6, 5>(self, viewport, &mut display),
            other => unreachable!("{other:?}"),
        }
        display
    }

    /// Compares every pixel of a display with the reference.
    fn check(&self, corner: (i64, i64), display: &Display) {
        for (i, &got) in display.pixels.iter().enumerate() {
            let x = display.origin.0 + (i % display.width) as i64;
            let y = display.origin.1 + (i / display.width) as i64;
            let want = self.pixel(corner, x, y);
            assert_eq!(got, want, "pixel ({x}, {y}), viewport at {corner:?}");
        }
    }
}

/// The part of the plane around a viewport. Like many display drivers, it
/// fills the part of a rectangle that lies on it.
struct Display {
    origin: (i64, i64),
    width: usize,
    height: usize,
    pixels: Vec<Option<Rgb565>>,
}

impl Display {
    /// The viewport and 3 pixels on each side, as far as `i32` reaches.
    fn around(corner: (i64, i64), size: (u32, u32)) -> Self {
        let side = |start: i64, len: u32| {
            let first = (start - 3).max(MIN);
            let end = (start + i64::from(len) + 3).min(MAX + 1);
            (first, (end - first) as usize)
        };
        let (x, width) = side(corner.0, size.0);
        let (y, height) = side(corner.1, size.1);
        Self {
            origin: (x, y),
            width,
            height,
            pixels: vec![None; width * height],
        }
    }

    fn put(&mut self, x: i64, y: i64, color: Rgb565) {
        let (dx, dy) = (x - self.origin.0, y - self.origin.1);
        assert!(
            (0..self.width as i64).contains(&dx) && (0..self.height as i64).contains(&dy),
            "drawn far outside the viewport, at ({x}, {y})"
        );
        self.pixels[dy as usize * self.width + dx as usize] = Some(color);
    }
}

impl Dimensions for Display {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(
            Point::new(self.origin.0 as i32, self.origin.1 as i32),
            Size::new(self.width as u32, self.height as u32),
        )
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            self.put(p.x.into(), p.y.into(), color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let (x, y) = (i64::from(area.top_left.x), i64::from(area.top_left.y));
        for y in y..y + i64::from(area.size.height) {
            for x in x..x + i64::from(area.size.width) {
                self.put(x, y, color);
            }
        }
        Ok(())
    }
}

/// Prints the chart if the test fails or panics while it exists.
struct Report<'a>(u64, &'a Case);

impl Drop for Report<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("failed with seed {}: {:#?}", self.0, self.1);
        }
    }
}

#[test]
fn random_heatmaps_match_the_reference() {
    for seed in 0..CHARTS {
        let case = Case::random(&mut Random(seed));
        let _report = Report(seed, &case);
        case.check(case.corner, &case.draw(case.corner));
    }
}

/// A moved chart has the same picture, moved, unless a part of it ends past
/// `i32::MAX`: cells there are left out and the background is cut off.
#[test]
fn random_heatmaps_at_the_limits_of_i32() {
    for seed in 0..CHARTS {
        let random = &mut Random(seed);
        let case = Case::random(random);
        let _report = Report(seed, &case);
        // A corner at or near `i32::MIN`, a viewport that ends near
        // `i32::MAX`, on either side of it, or the place of the chart.
        let mut place = |near: i64, len: u32| match random.range(0, 4) {
            0 => MIN + random.range(0, 1) * random.range(0, 8),
            1 => MAX - i64::from(len) - random.range(0, 2),
            2 | 3 => (MAX - random.range(0, i64::from(len))).min(MAX),
            _ => near,
        };
        let far = (
            place(case.corner.0, case.size.0),
            place(case.corner.1, case.size.1),
        );
        let moved = case.draw(far);
        case.check(far, &moved);

        let fits = |start: i64, len: u32| start + i64::from(len) <= MAX;
        if fits(far.0, case.size.0) && fits(far.1, case.size.1) {
            let unmoved = case.draw(case.corner);
            let (dx, dy) = (far.0 - case.corner.0, far.1 - case.corner.1);
            for (i, &color) in moved.pixels.iter().enumerate() {
                let x = moved.origin.0 + (i % moved.width) as i64 - dx;
                let y = moved.origin.1 + (i / moved.width) as i64 - dy;
                let column = (x - unmoved.origin.0) as usize;
                let row = (y - unmoved.origin.1) as usize;
                let same = unmoved.pixels[row * unmoved.width + column];
                assert_eq!(color, same, "pixel ({x}, {y}) moved to {far:?}");
            }
        }
    }
}
