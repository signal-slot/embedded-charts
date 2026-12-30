//! Gaps that mutation testing of the border and background drawing in
//! `src/chart/heatmap.rs` found: when the background is split around the cells,
//! empty viewports, viewports that start before the target, errors of the
//! target, strips of one cell border that overlap, border lines as long as
//! `i32::MAX` and margins or gaps whose sum overflows `u32`.
//!
//! The heatmap draws with integer geometry, so this holds under every maths
//! backend.
#![cfg(feature = "heatmap")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapChartBuilder, HeatmapData};
use embedded_charts::error::ChartError;
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

const CELL: Rgb565 = Rgb565::BLUE;
const BORDER: Rgb565 = Rgb565::WHITE;
const BACKGROUND: Rgb565 = Rgb565::YELLOW;
const MAX: u32 = i32::MAX as u32;

/// A target of 64 x 64 pixels at `origin` that records the fills, and fails
/// the one with the index `fail_at`.
#[derive(Default)]
struct Fills {
    origin: Point,
    fills: Vec<(Rectangle, Rgb565)>,
    fail_at: Option<usize>,
}

impl Dimensions for Fills {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(self.origin, Size::new(64, 64))
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, _: I) -> Result<(), ()> {
        panic!("a heatmap is drawn with fill_solid only");
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), ()> {
        self.fills.push((*area, color));
        if self.fail_at == Some(self.fills.len() - 1) {
            Err(())
        } else {
            Ok(())
        }
    }
}

/// A chart whose cells are all drawn in [`CELL`].
fn builder() -> HeatmapChartBuilder<Rgb565, 2> {
    HeatmapChart::builder()
        .ramp(ColorRamp::from_colors(&[CELL]).unwrap())
        .value_range(0.0, 1.0)
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// A grid whose cells are missing where `missing(col, row)`.
fn grid<const C: usize, const R: usize>(
    missing: impl Fn(usize, usize) -> bool,
) -> HeatmapData<C, R> {
    let mut data = HeatmapData::new();
    for row in 0..R {
        for col in 0..C {
            if missing(col, row) {
                data.set(col, row, f32::NAN).unwrap();
            }
        }
    }
    data
}

// ---- The background ----

/// How often each pixel of a viewport at the origin gets the background if it
/// is painted only where no cell is, and the number of fills for that:
/// the margins and left-over pixels as up to four strips, each gap as one line
/// across the grid, and each run of missing cells in a row. Worked out pixel by
/// pixel and cell by cell.
fn split<const C: usize, const R: usize>(
    data: &HeatmapData<C, R>,
    viewport: Size,
    margins: Margins,
    gap: u32,
    cell: Size,
) -> (Vec<u32>, i64) {
    let missing = |col: u32, row: u32| data.get(col as usize, row as usize).unwrap().is_nan();
    let (cols, rows) = (C as u32, R as u32);
    let right = margins.left + cols * cell.width + (cols - 1) * gap;
    let bottom = margins.top + rows * cell.height + (rows - 1) * gap;
    let mut writes = Vec::new();
    for y in 0..viewport.height {
        for x in 0..viewport.width {
            if x < margins.left || x >= right || y < margins.top || y >= bottom {
                writes.push(1);
                continue;
            }
            let (dx, dy) = (x - margins.left, y - margins.top);
            let (col, row) = (dx / (cell.width + gap), dy / (cell.height + gap));
            let in_vertical_gap = dx % (cell.width + gap) >= cell.width;
            let in_horizontal_gap = dy % (cell.height + gap) >= cell.height;
            writes.push(match (in_vertical_gap, in_horizontal_gap) {
                (true, true) => 2,
                (false, true) => 1,
                // Between two missing cells the run covers the gap again.
                (true, false) => 1 + u32::from(missing(col, row) && missing(col + 1, row)),
                (false, false) => u32::from(missing(col, row)),
            });
        }
    }
    let strips = [
        margins.left,
        margins.top,
        viewport.width - right,
        viewport.height - bottom,
    ];
    let mut calls = strips.iter().filter(|&&side| side > 0).count() as i64;
    if gap > 0 {
        calls += i64::from(cols - 1 + rows - 1);
    }
    for row in 0..rows {
        let starts = |&col: &u32| missing(col, row) && (col == 0 || !missing(col - 1, row));
        calls += (0..cols).filter(starts).count() as i64;
    }
    (writes, calls)
}

/// Draws every small viewport. The background is split if that saves at least
/// 16 pixels for each additional call, and fills the viewport otherwise.
/// `on_limit` counts the splits that save exactly that, and one pixel less.
fn sweep<const C: usize, const R: usize>(on_limit: &mut [u32; 2]) {
    let patterns: [fn(usize, usize) -> bool; 6] = [
        |_, _| false,
        |_, _| true,
        |col, row| (col, row) == (0, 0),
        |col, row| col < 2 && row == 0,
        |col, row| (col + row) % 2 == 0,
        // The end of one row and the start of the next.
        |col, row| col == if row % 2 == 0 { 3 } else { 0 } || (col, row) == (1, 0),
    ];
    let margins = [
        Margins::all(0),
        Margins::new(1, 0, 0, 0),
        Margins::new(0, 2, 0, 3),
        Margins::new(2, 1, 3, 1),
    ];
    for missing in patterns {
        let data = grid::<C, R>(missing);
        for gap in 0..4 {
            for margins in margins {
                let chart = builder()
                    .cell_gap(gap)
                    .margins(margins)
                    .background(BACKGROUND)
                    .build()
                    .unwrap();
                for width in 0..=20 {
                    for height in 0..=20 {
                        let viewport = rect(0, 0, width, height);
                        let area = width * height;
                        // The whole viewport, or nothing if it is empty.
                        let mut want = vec![1; area as usize];
                        let mut want_calls = i64::from(area > 0);
                        if let Some(cell) = chart.cell_size::<C, R>(viewport) {
                            let (writes, calls) = split(&data, viewport.size, margins, gap, cell);
                            let saved =
                                i64::from(area) - writes.iter().map(|&n| i64::from(n)).sum::<i64>();
                            let needed = 16 * (calls - 1).max(0);
                            if calls > 1 {
                                on_limit[0] += u32::from(saved == needed);
                                on_limit[1] += u32::from(saved == needed - 1);
                            }
                            if saved >= needed {
                                (want, want_calls) = (writes, calls);
                            }
                        }

                        let mut target = Fills::default();
                        chart.draw(&data, viewport, &mut target).unwrap();
                        let mut got = vec![0; area as usize];
                        let mut got_calls = 0;
                        for (fill, color) in &target.fills {
                            assert!(!fill.is_zero_sized(), "empty fill: {fill:?}");
                            if *color == BACKGROUND {
                                got_calls += 1;
                                for p in fill.points() {
                                    assert!(viewport.contains(p), "{p:?} outside {viewport:?}");
                                    got[(p.y as u32 * width + p.x as u32) as usize] += 1;
                                }
                            }
                        }
                        assert!(
                            got == want && got_calls == want_calls,
                            "{C}x{R}, gap {gap}, {margins:?}, {width}x{height}, {data:?}: \
                             {got_calls} fills, expected {want_calls}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_background_is_split_only_if_it_saves_16_pixels_per_additional_call() {
    let mut on_limit = [0; 2];
    sweep::<1, 1>(&mut on_limit);
    sweep::<2, 1>(&mut on_limit);
    sweep::<1, 2>(&mut on_limit);
    sweep::<4, 1>(&mut on_limit);
    sweep::<2, 2>(&mut on_limit);
    sweep::<3, 2>(&mut on_limit);
    sweep::<2, 3>(&mut on_limit);
    sweep::<4, 3>(&mut on_limit);
    assert!(on_limit[0] > 0 && on_limit[1] > 0, "{on_limit:?}");
}

// ---- Viewports that start before the target ----

/// Only a side longer than `i32::MAX` is cut off at the target's corner: other
/// viewports get the same fills wherever they are.
#[test]
fn a_viewport_that_starts_before_the_target_is_not_cut_off() {
    let chart = builder()
        .cell_gap(2)
        .margins(Margins::all(3))
        .background(BACKGROUND)
        .build()
        .unwrap();
    let data = HeatmapData::<2, 2>::new();
    let shift = Point::new(-7, -9);
    for size in [Size::new(40, 30), Size::new(MAX, 30), Size::new(40, MAX)] {
        let fills = |corner| {
            let mut target = Fills::default();
            let viewport = Rectangle::new(corner, size);
            chart.draw(&data, viewport, &mut target).unwrap();
            target.fills
        };
        let moved: Vec<_> = fills(Point::zero())
            .into_iter()
            .map(|(fill, color)| (fill.translate(shift), color))
            .collect();
        assert_eq!(fills(shift), moved, "{size:?}");
    }
}

#[test]
fn a_long_viewport_that_ends_before_the_target_gets_no_fill() {
    let chart = builder().background(BACKGROUND).build().unwrap();
    // One side ends at 0, before the target that starts at (10, 10).
    for viewport in [
        rect(i32::MIN, 10, MAX + 1, 30),
        rect(10, i32::MIN, 30, MAX + 1),
    ] {
        let mut target = Fills {
            origin: Point::new(10, 10),
            ..Fills::default()
        };
        let data = HeatmapData::<1, 1>::new();
        chart.draw(&data, viewport, &mut target).unwrap();
        assert_eq!(target.fills, [], "{viewport:?}");
    }
}

// ---- Cell borders ----

/// A `MockDisplay` panics if a pixel is written twice.
#[test]
fn the_strips_of_a_cell_border_do_not_overlap() {
    let chart = builder()
        .cell_gap(1)
        .cell_border(BORDER, 2)
        .build()
        .unwrap();
    let mut display = MockDisplay::new();
    let data = HeatmapData::<3, 2>::new();
    chart.draw(&data, rect(0, 0, 32, 21), &mut display).unwrap();
}

// ---- Errors of the target ----

/// Fails each fill of a draw in turn: the draw returns the error at once.
fn each_fill_can_fail<const C: usize, const R: usize>(
    chart: HeatmapChartBuilder<Rgb565, 2>,
    data: &HeatmapData<C, R>,
    viewport: Rectangle,
    fills: usize,
) {
    let chart = chart.build().unwrap();
    let mut target = Fills::default();
    chart.draw(data, viewport, &mut target).unwrap();
    assert_eq!(target.fills.len(), fills);
    for index in 0..fills {
        let mut target = Fills {
            fail_at: Some(index),
            ..Fills::default()
        };
        let result = chart.draw(data, viewport, &mut target);
        assert_eq!(result, Err(ChartError::RenderingError), "fill {index}");
        assert_eq!(target.fills.len(), index + 1, "drawn after fill {index}");
    }
}

#[test]
fn an_error_of_any_fill_ends_the_draw() {
    let full = grid::<3, 2>(|_, _| false);
    // A run inside a row and one at the end of a row.
    let holes = grid::<3, 2>(|col, row| (col, row) == (0, 0) || (col, row) == (2, 1));
    let viewport = rect(0, 0, 50, 40);
    let margins = Margins::new(2, 3, 4, 5);
    let background = || builder().background(BACKGROUND).margins(margins);
    // Four strips, three gaps, two runs, and four cells of five fills each.
    let gapped = background().cell_gap(2).cell_border(BORDER, 1);
    each_fill_can_fail(gapped, &holes, viewport, 4 + 3 + 2 + 4 * 5);
    // Six inner fills, then three horizontal and four vertical lines.
    let lines = builder().cell_border(BORDER, 1);
    each_fill_can_fail(lines, &full, viewport, 6 + 3 + 4);
    // A border that covers the cell, and no border.
    let covering = builder().cell_border(BORDER, 100);
    each_fill_can_fail(covering, &full, viewport, 6);
    each_fill_can_fail(builder(), &full, viewport, 6);
    // Cells of one pixel: the whole background in one fill.
    let tiny = builder().background(BACKGROUND).cell_gap(1);
    each_fill_can_fail(tiny, &full, rect(0, 0, 5, 3), 1 + 6);
}

// ---- Border lines at the limits ----

/// Draws a 1x2 or 2x1 grid with a border of 3 pixels, checks the pixels near
/// the origin against the distance to the cell edges and returns the fills.
fn bordered<const C: usize, const R: usize>(viewport: Rectangle) -> Vec<(Rectangle, Rgb565)> {
    let chart = builder().cell_border(BORDER, 3).build().unwrap();
    let cell = chart.cell_size::<C, R>(viewport).unwrap();
    let mut target = Fills::default();
    let data = HeatmapData::<C, R>::new();
    chart.draw(&data, viewport, &mut target).unwrap();
    for y in 0..40u32 {
        for x in 0..40u32 {
            let (dx, dy) = (x % cell.width, y % cell.height);
            let edge = dx
                .min(cell.width - 1 - dx)
                .min(dy.min(cell.height - 1 - dy));
            let want = if edge < 3 { BORDER } else { CELL };
            let point = Point::new(x as i32, y as i32);
            let got = target.fills.iter().rev().find(|f| f.0.contains(point));
            assert_eq!(got.map(|f| f.1), Some(want), "{point:?} of {viewport:?}");
        }
    }
    target.fills
}

#[test]
fn lines_as_long_as_i32_max_are_drawn_as_lines() {
    // Two inner fills, then the lines: three across the two cells and two
    // along them.
    assert_eq!(bordered::<1, 2>(rect(0, 0, MAX, 40)).len(), 2 + 3 + 2);
    assert_eq!(bordered::<2, 1>(rect(0, 0, 40, MAX)).len(), 2 + 2 + 3);
}

// ---- Sums that overflow ----

#[test]
fn margins_and_gaps_that_overflow_u32_leave_no_room_for_cells() {
    let viewport = rect(0, 0, 30, 30);
    for margins in [
        Margins::new(0, u32::MAX, 0, 1),
        Margins::new(u32::MAX, 0, 1, 0),
    ] {
        let chart = builder().margins(margins).build().unwrap();
        assert_eq!(chart.cell_size::<1, 1>(viewport), None, "{margins:?}");
    }
    // Two gaps of 2^31 pixels.
    let chart = builder().cell_gap(1 << 31).build().unwrap();
    assert_eq!(chart.cell_size::<3, 1>(viewport), None);
    assert_eq!(chart.cell_size::<1, 3>(viewport), None);
}
