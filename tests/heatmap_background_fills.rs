//! Heatmap background: the frame equals a fill of the whole viewport followed
//! by the same chart without a background, but the background is not painted
//! where a cell covers it.
//!
//! Run with `--nocapture` for the calls and pixels written on 320x240.

#![cfg(feature = "heatmap")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_charts::error::ChartError;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Used by neither cells nor borders.
const BACKGROUND: Rgb565 = Rgb565::YELLOW;
/// What the target holds before a draw.
const UNTOUCHED: Rgb565 = Rgb565::MAGENTA;

/// Keeps the pixels of a window and counts the calls and the pixels in it.
struct Recorder {
    window: Rectangle,
    frame: Vec<Rgb565>,
    calls: usize,
    background_calls: usize,
    written: u64,
    /// Background pixels written over in another colour.
    covered: u64,
}

impl Recorder {
    fn new(window: Rectangle) -> Self {
        let pixels = window.size.width * window.size.height;
        Self {
            window,
            frame: vec![UNTOUCHED; pixels as usize],
            calls: 0,
            background_calls: 0,
            written: 0,
            covered: 0,
        }
    }

    /// In `i64`, and like the chart without the pixels at `i32::MAX`.
    fn paint(&mut self, area: &Rectangle, color: Rgb565) {
        let span = |start: i32, len: u32, window: i32, window_len: u32| {
            let (start, window) = (i64::from(start), i64::from(window));
            let end = (start + i64::from(len)).min(i64::from(i32::MAX));
            let from = (start - window).max(0);
            from..(end - window).min(i64::from(window_len)).max(from)
        };
        let (at, size) = (self.window.top_left, self.window.size);
        let columns = span(area.top_left.x, area.size.width, at.x, size.width);
        for y in span(area.top_left.y, area.size.height, at.y, size.height) {
            for x in columns.clone() {
                let pixel = &mut self.frame[(y * i64::from(size.width) + x) as usize];
                self.covered += u64::from(*pixel == BACKGROUND && color != BACKGROUND);
                *pixel = color;
                self.written += 1;
            }
        }
    }
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        self.window
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        panic!("a heatmap is drawn with fill_solid only");
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        assert!(!area.is_zero_sized(), "empty fill: {area:?}");
        self.calls += 1;
        self.background_calls += usize::from(color == BACKGROUND);
        self.paint(area, color);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct Config {
    gap: u32,
    border: u32,
    margins: Margins,
    viewport: Rectangle,
}

impl Config {
    fn new(gap: u32, border: u32, w: u32, h: u32) -> Self {
        Self {
            gap,
            border,
            margins: Margins::all(0),
            viewport: rect(0, 0, w, h),
        }
    }

    fn chart(&self, background: bool) -> HeatmapChart<Rgb565> {
        let colors = [Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED, Rgb565::CYAN];
        let mut builder = HeatmapChart::builder()
            .ramp(ColorRamp::from_colors(&colors).unwrap())
            .value_range(0.0, 40.0)
            .cell_gap(self.gap)
            .margins(self.margins)
            .cell_border(Rgb565::WHITE, self.border);
        if background {
            builder = builder.background(BACKGROUND);
        }
        builder.build().unwrap()
    }
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

/// A grid whose cells are missing where `missing(col, row)`.
fn data<const C: usize, const R: usize>(
    missing: impl Fn(usize, usize) -> bool,
) -> HeatmapData<C, R> {
    let mut data = HeatmapData::new();
    for r in 0..R {
        for c in 0..C {
            let value = ((c * 5 + r * 7) % 41) as f32;
            let value = if missing(c, r) { f32::NAN } else { value };
            data.set(c, r, value).unwrap();
        }
    }
    data
}

/// Draws the chart with its background, and the reference: `(new, old)`.
fn both<const C: usize, const R: usize>(
    config: &Config,
    data: &HeatmapData<C, R>,
    window: Rectangle,
) -> (Recorder, Recorder) {
    let viewport = config.viewport;
    let mut old = Recorder::new(window);
    old.paint(&viewport, BACKGROUND);
    old.calls = 1;
    config.chart(false).draw(data, viewport, &mut old).unwrap();
    let mut new = Recorder::new(window);
    config.chart(true).draw(data, viewport, &mut new).unwrap();
    (new, old)
}

/// Compares the frames and checks the calls and the pixels in the window.
fn check<const C: usize, const R: usize>(
    config: &Config,
    data: &HeatmapData<C, R>,
    window: Rectangle,
) -> (Recorder, Recorder) {
    let (new, old) = both(config, data, window);
    assert!(new.frame == old.frame, "pixels differ: {config:?}");
    // Four margins, the gaps and the runs of missing cells, or one fill.
    let missing = |r: usize, c: usize| data.get(c, r).unwrap().is_nan();
    let runs: usize = (0..R)
        .map(|r| {
            let starts = |&c: &usize| missing(r, c) && (c == 0 || !missing(r, c - 1));
            (0..C).filter(starts).count()
        })
        .sum();
    let limit = 4 + (C.max(1) - 1) + (R.max(1) - 1) + runs;
    assert!(
        new.background_calls <= limit.max(1),
        "{} background calls, at most {limit}: {config:?}",
        new.background_calls
    );
    assert!(
        new.covered == 0 || new.background_calls == 1,
        "{} pixels painted under cells: {config:?}",
        new.covered
    );
    // Holds if the window shows the whole viewport.
    if window.intersection(&config.viewport) == config.viewport {
        let added = (new.calls - old.calls.min(new.calls)) as u64;
        assert!(
            new.written + 16 * added <= old.written,
            "{added} more calls, {} pixels instead of {}: {config:?}",
            new.written,
            old.written
        );
    }
    (new, old)
}

const MARGINS: [Margins; 4] = [
    Margins::all(0),
    Margins::new(3, 5, 2, 7),
    Margins::new(0, 0, 4, 0),
    Margins::new(0, 1, 0, 0),
];

/// Every gap, border, margin and pattern of missing cells, with the viewport
/// inside the window, across each of its corners and beside it.
fn sweep<const C: usize, const R: usize>(sizes: &[(u32, u32)]) {
    let grids = [
        data::<C, R>(|_, _| false),
        data(|c, r| (c, r) == (0, 0)),
        data(|c, r| c + 1 == C && r + 1 == R),
        data(|c, r| (c / 2 + r) % 2 == 0),
        data(|c, r| c == C / 2 || r == R / 2),
        data(|_, _| true),
    ];
    for &(w, h) in sizes {
        let (dx, dy) = (w as i32 / 2, h as i32 / 2);
        let window = rect(0, 0, w + 8, h + 4);
        for corner in [(4, 1), (-dx, -dy), (dx, dy), (-dx, dy), (5000, -5000)] {
            for gap in [0, 1, 2, 5] {
                for border in [0, 1, 3, 99] {
                    for margins in MARGINS {
                        let mut config = Config::new(gap, border, w, h);
                        config.viewport.top_left = corner.into();
                        config.margins = margins;
                        for grid in &grids {
                            check(&config, grid, window);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn same_picture_for_wide_grids() {
    sweep::<8, 4>(&[(64, 32), (71, 45), (8, 4), (3, 3)]);
    sweep::<7, 1>(&[(50, 9)]);
}

#[test]
fn same_picture_for_other_grids() {
    sweep::<3, 5>(&[(48, 40), (31, 53)]);
    sweep::<1, 6>(&[(9, 50)]);
    sweep::<1, 1>(&[(21, 20), (1, 1)]);
    sweep::<20, 15>(&[(83, 61)]);
}

#[test]
fn same_picture_at_the_limits_of_i32() {
    let grids = [data::<4, 3>(|_, _| false), data(|c, r| c == 1 && r != 1)];
    let positions = [i32::MIN, -20, i32::MAX - 41, i32::MAX - 40, i32::MAX - 20];
    let lengths = [40, i32::MAX as u32, i32::MAX as u32 + 1, u32::MAX];
    for x in positions {
        for y in positions {
            for width in lengths {
                for height in lengths {
                    for gap in [0, 2] {
                        for margin in [0, 3] {
                            let mut config = Config::new(gap, 1, width, height);
                            config.viewport.top_left = Point::new(x, y);
                            config.margins = Margins::all(margin);
                            // At the start of the viewport, and on it further in.
                            for inside in [0, i32::MAX as u32 / 2] {
                                let at = |v: i32, len: u32| {
                                    let v = i64::from(v) + i64::from(inside.min(len / 2)) - 5;
                                    v.clamp(i32::MIN.into(), (i32::MAX - 50).into()) as i32
                                };
                                let window = rect(at(x, width), at(y, height), 50, 50);
                                for grid in &grids {
                                    let (new, old) = both(&config, grid, window);
                                    assert!(new.frame == old.frame, "{config:?} on {window:?}");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The gap between the cells of a single row or column is not used.
#[test]
fn huge_gap_beside_a_single_cell() {
    let window = rect(0, 0, 30, 30);
    let config = Config::new(u32::MAX, 1, 30, 30);
    let (new, _) = check(&config, &data::<1, 1>(|_, _| false), window);
    assert_eq!(new.background_calls, 0);
    let (new, _) = check(&config, &data::<1, 1>(|_, _| true), window);
    assert_eq!(new.background_calls, 1);
    // No cell fits.
    let (new, _) = check(&config, &data::<2, 1>(|_, _| false), window);
    assert_eq!(new.calls, 1);
}

#[test]
fn cells_without_a_gap_need_no_background() {
    let config = Config::new(0, 0, 320, 240);
    let grid = data::<8, 4>(|_, _| false);
    let (new, old) = check(&config, &grid, config.viewport);
    assert_eq!((old.calls, old.written), (33, 153_600));
    assert_eq!((new.calls, new.background_calls), (32, 0));
    assert_eq!(new.written, 76_800);
}

#[test]
fn gaps_are_lines_across_the_grid() {
    let config = Config::new(2, 0, 320, 240);
    let grid = data::<8, 4>(|_, _| false);
    let (new, old) = check(&config, &grid, config.viewport);
    // Cells of 38x58 pixels.
    assert_eq!((old.calls, old.written), (33, 76_800 + 70_528));
    // 3 + 7 gaps, and two columns and two rows of pixels left over.
    assert_eq!(new.background_calls, 12);
    // The 3 * 7 crossings of 2x2 pixels are written twice.
    assert_eq!(new.written, 76_800 + 84);
}

#[test]
fn only_missing_cells_get_the_background() {
    let config = Config::new(0, 0, 320, 240);
    // Two runs: two neighbours in one row, and one cell.
    let grid = data::<8, 4>(|c, r| matches!((c, r), (2 | 3, 1) | (7, 3)));
    let (new, _) = check(&config, &grid, config.viewport);
    assert_eq!((new.calls, new.background_calls), (29 + 2, 2));
    assert_eq!(new.written, 76_800);
}

/// Lines that would save too few pixels are not worth their calls.
#[test]
fn tiny_cells_with_a_gap_keep_the_full_fill() {
    let grid = data::<32, 24>(|_, _| false);
    // Cells of 1x1 pixel with a gap of 1: 54 lines would save 55 pixels.
    let config = Config::new(1, 0, 63, 47);
    let (new, old) = check(&config, &grid, config.viewport);
    assert_eq!(new.background_calls, 1);
    assert_eq!((new.calls, new.written), (old.calls, old.written));
    // Without a gap there is nothing to fill.
    let config = Config::new(0, 0, 32, 24);
    let (new, _) = check(&config, &grid, config.viewport);
    assert_eq!(new.background_calls, 0);
}

/// Without a finite value the draw fails, after the whole background.
#[test]
fn an_error_leaves_the_whole_background() {
    let chart = HeatmapChart::builder()
        .ramp(ColorRamp::<_, 8>::from_colors(&[Rgb565::BLUE, Rgb565::RED]).unwrap())
        .cell_gap(2)
        .background(BACKGROUND)
        .build()
        .unwrap();
    for value in [f32::NAN, f32::INFINITY] {
        let grid = HeatmapData::from_rows([[value; 3]; 2]);
        let viewport = rect(2, 3, 40, 30);
        let mut target = Recorder::new(rect(0, 0, 50, 40));
        assert_eq!(
            chart.draw(&grid, viewport, &mut target),
            Err(ChartError::InvalidConfiguration)
        );
        assert_eq!((target.calls, target.written), (1, 40 * 30));
    }
}

fn row<const C: usize, const R: usize>(name: &str, config: Config, missing: &[(usize, usize)]) {
    let grid = data::<C, R>(|c, r| missing.contains(&(c, r)));
    let (new, old) = both(&config, &grid, config.viewport);
    eprintln!(
        "| {name} | {} / {} | {} / {} |",
        old.calls, old.written, new.calls, new.written
    );
}

#[test]
fn report() {
    let config = |gap| Config::new(gap, 0, 320, 240);
    let mut margins = config(2);
    margins.margins = Margins::all(10);
    eprintln!("| 320x240 | full fill, calls / pixels | now |");
    row::<8, 4>("8x4, gap 0", config(0), &[]);
    row::<8, 4>("8x4, gap 1", config(1), &[]);
    row::<8, 4>("8x4, gap 2", config(2), &[]);
    row::<8, 4>("8x4, gap 2, margins 10", margins, &[]);
    row::<8, 4>("8x4, gap 0, 1 NaN", config(0), &[(3, 2)]);
    row::<16, 12>("16x12, gap 1", config(1), &[]);
    row::<64, 48>("64x48, gap 1", config(1), &[]);
    row::<64, 48>("64x48, gap 2", config(2), &[]);
    row::<64, 48>("64x48, gap 3", config(3), &[]);
}
