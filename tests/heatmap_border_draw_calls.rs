//! Heatmap cell borders: the frame equals the one of per-cell styled
//! `Rectangle`s with an inside stroke, with few `fill_solid` calls.
//!
//! Run with `--nocapture` for the calls and pixels written on 320x240.

#![cfg(feature = "heatmap")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_charts::error::ChartError;
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyleBuilder, Rectangle, StrokeAlignment},
};

const BORDER: Rgb565 = Rgb565::WHITE;
const BACKGROUND: Rgb565 = Rgb565::YELLOW;
/// What the target holds before a draw.
const UNTOUCHED: Rgb565 = Rgb565::MAGENTA;

/// Keeps the pixels of a window at the origin, and counts the calls.
#[derive(Debug, Clone)]
struct Recorder {
    size: Size,
    frame: Vec<Rgb565>,
    calls: usize,
    empty_calls: usize,
    /// Pixels inside the window, one per write.
    written: u64,
    /// `draw_iter` and `fill_contiguous` calls.
    other_calls: usize,
}

impl Recorder {
    fn new(w: u32, h: u32) -> Self {
        Self {
            size: Size::new(w, h),
            frame: vec![UNTOUCHED; (w * h) as usize],
            calls: 0,
            empty_calls: 0,
            written: 0,
            other_calls: 0,
        }
    }

    fn set(&mut self, x: i64, y: i64, color: Rgb565) {
        let (w, h) = (i64::from(self.size.width), i64::from(self.size.height));
        if (0..w).contains(&x) && (0..h).contains(&y) {
            self.frame[(y * w + x) as usize] = color;
            self.written += 1;
        }
    }

    fn paint(&mut self, area: &Rectangle, color: Rgb565) {
        // In `i64`: the tests at the limits of `i32` use huge areas.
        let span = |start: i32, len: u32, window: u32| {
            let start = i64::from(start);
            start.max(0)..(start + i64::from(len)).min(i64::from(window))
        };
        for y in span(area.top_left.y, area.size.height, self.size.height) {
            for x in span(area.top_left.x, area.size.width, self.size.width) {
                self.set(x, y, color);
            }
        }
    }
}

impl OriginDimensions for Recorder {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.other_calls += 1;
        for Pixel(p, c) in pixels {
            self.set(i64::from(p.x), i64::from(p.y), c);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.other_calls += 1;
        for (p, c) in area.points().zip(colors) {
            self.set(i64::from(p.x), i64::from(p.y), c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.calls += 1;
        if area.size.width == 0 || area.size.height == 0 {
            self.empty_calls += 1;
        }
        self.paint(area, color);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct Config {
    width: u32,
    gap: u32,
    margins: Margins,
    background: bool,
    viewport: Rectangle,
}

impl Config {
    fn new(width: u32, gap: u32, w: u32, h: u32) -> Self {
        Self {
            width,
            gap,
            margins: Margins::all(0),
            background: false,
            viewport: Rectangle::new(Point::zero(), Size::new(w, h)),
        }
    }

    fn chart(&self) -> HeatmapChart<Rgb565> {
        let ramp =
            ColorRamp::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED, Rgb565::CYAN])
                .unwrap();
        let mut builder = HeatmapChart::builder()
            .ramp(ramp)
            .value_range(0.0, 40.0)
            .cell_gap(self.gap)
            .margins(self.margins)
            .cell_border(BORDER, self.width);
        if self.background {
            builder = builder.background(BACKGROUND);
        }
        builder.build().unwrap()
    }
}

fn data<const C: usize, const R: usize>(missing: &[(usize, usize)]) -> HeatmapData<C, R> {
    let mut data = HeatmapData::new();
    for r in 0..R {
        for c in 0..C {
            data.set(c, r, ((c * 5 + r * 7) % 41) as f32).unwrap();
        }
    }
    for &(c, r) in missing {
        data.set(c, r, f32::NAN).unwrap();
    }
    data
}

/// Draws one styled `Rectangle` per present cell that fits the `i32` plane.
/// Returns the frame and the number of cells drawn.
fn reference<const C: usize, const R: usize>(
    config: &Config,
    data: &HeatmapData<C, R>,
    window: Size,
) -> (Recorder, usize) {
    let chart = config.chart();
    let mut target = Recorder::new(window.width, window.height);
    if config.background {
        target.paint(&config.viewport, BACKGROUND);
    }
    let mut drawn = 0;
    let Some(cell) = chart.cell_size::<C, R>(config.viewport) else {
        return (target, drawn);
    };
    let corner = config.viewport.top_left;
    for r in 0..R {
        for c in 0..C {
            let value = data.get(c, r).unwrap();
            if value.is_nan() {
                continue;
            }
            let x = i64::from(corner.x)
                + i64::from(config.margins.left)
                + c as i64 * (i64::from(cell.width) + i64::from(config.gap));
            let y = i64::from(corner.y)
                + i64::from(config.margins.top)
                + r as i64 * (i64::from(cell.height) + i64::from(config.gap));
            let max = i64::from(i32::MAX);
            if x + i64::from(cell.width) > max || y + i64::from(cell.height) > max {
                continue;
            }
            let t = HeatmapChart::<Rgb565>::normalize(value, 0.0, 40.0);
            let style = PrimitiveStyleBuilder::new()
                .fill_color(chart.ramp().color_at(t).unwrap())
                .stroke_color(BORDER)
                .stroke_width(config.width)
                .stroke_alignment(StrokeAlignment::Inside)
                .build();
            Rectangle::new(Point::new(x as i32, y as i32), cell)
                .into_styled(style)
                .draw(&mut target)
                .unwrap();
            drawn += 1;
        }
    }
    (target, drawn)
}

/// The most calls that the background takes: one for the whole viewport, or
/// the margins, the gaps and the cells that are not drawn.
fn background_limit<const C: usize, const R: usize>(config: &Config, drawn: usize) -> usize {
    let gaps = if config.gap == 0 { 0 } else { C + R - 2 };
    usize::from(config.background) * (4 + gaps + C * R - drawn)
}

/// The most calls a draw of `drawn` cells may take, the background included.
fn call_limit<const C: usize, const R: usize>(config: &Config, drawn: usize) -> usize {
    let Some(cell) = config.chart().cell_size::<C, R>(config.viewport) else {
        return usize::from(config.background);
    };
    let side = u64::from(cell.width.min(cell.height));
    let covered = 2 * u64::from(config.width) >= side;
    let longer_than_i32 = |cell: Size| {
        C as u64 * u64::from(cell.width) > i32::MAX as u64
            || R as u64 * u64::from(cell.height) > i32::MAX as u64
    };
    let cells = if config.width == 0 || covered {
        drawn
    } else if config.gap == 0 && drawn == C * R && !longer_than_i32(cell) {
        drawn + (R + 1) + (C + 1)
    } else {
        5 * drawn
    };
    cells + background_limit::<C, R>(config, drawn)
}

fn check<const C: usize, const R: usize>(
    config: &Config,
    data: &HeatmapData<C, R>,
    window: Size,
) -> Recorder {
    let (expected, drawn) = reference(config, data, window);
    let mut target = Recorder::new(window.width, window.height);
    config
        .chart()
        .draw(data, config.viewport, &mut target)
        .unwrap();
    assert!(target.frame == expected.frame, "pixels differ: {config:?}");
    let limit = call_limit::<C, R>(config, drawn);
    assert!(
        target.calls <= limit,
        "{} calls, at most {limit}: {config:?}",
        target.calls
    );
    assert_eq!(target.empty_calls, 0, "zero-area fill: {config:?}");
    assert_eq!(target.other_calls, 0, "{config:?}");
    target
}

/// The widths around half of the smaller cell side, and the fixed ones.
fn widths(side: u32) -> [u32; 10] {
    [
        0,
        1,
        3,
        (side - 1) / 2,
        side / 2,
        side.div_ceil(2),
        side,
        side + 1,
        1 << 31,
        u32::MAX,
    ]
}

/// All widths and gaps, with and without margins and a background.
fn sweep<const C: usize, const R: usize>(w: u32, h: u32, missing: &[(usize, usize)]) {
    let data = data::<C, R>(missing);
    for gap in [0, 2] {
        for margins in [Margins::all(0), Margins::new(3, 5, 2, 7)] {
            for background in [false, true] {
                let mut config = Config::new(0, gap, w, h);
                config.margins = margins;
                config.background = background;
                config.viewport.top_left = Point::new(4, 1);
                let Some(cell) = config.chart().cell_size::<C, R>(config.viewport) else {
                    panic!("no cells: {config:?}");
                };
                for width in widths(cell.width.min(cell.height)) {
                    config.width = width;
                    check(&config, &data, Size::new(w + 8, h + 4));
                }
            }
        }
    }
}

#[test]
fn even_cells() {
    sweep::<8, 6>(320, 240, &[]);
}

#[test]
fn odd_cells() {
    sweep::<7, 5>(101, 83, &[]);
    sweep::<3, 4>(100, 45, &[]);
}

#[test]
fn small_grids() {
    sweep::<1, 1>(21, 20, &[]);
    sweep::<6, 1>(64, 19, &[]);
    sweep::<1, 6>(19, 64, &[]);
    // Cells of one to five pixels.
    sweep::<8, 4>(41, 25, &[]);
}

#[test]
fn missing_cells() {
    sweep::<8, 6>(320, 240, &[(0, 0), (3, 2), (4, 2), (7, 5)]);
    sweep::<3, 3>(50, 41, &[(1, 1)]);
}

#[test]
fn eight_by_six_takes_at_most_64_calls() {
    let data = data::<8, 6>(&[]);
    for width in [1, 3, 19] {
        let target = check(&Config::new(width, 0, 320, 240), &data, Size::new(320, 240));
        assert!(target.calls <= 64, "width {width}: {}", target.calls);
    }
}

#[test]
fn one_row_writes_every_pixel_once() {
    let data = data::<8, 1>(&[]);
    for width in [1, 3, 19, 20] {
        let target = check(&Config::new(width, 0, 320, 40), &data, Size::new(320, 40));
        assert_eq!(target.written, 320 * 40, "width {width}");
    }
}

#[test]
fn covering_border_takes_one_fill_per_cell() {
    let data = data::<8, 6>(&[]);
    for gap in [0, 2] {
        for width in [20, 40, u32::MAX] {
            let target = check(
                &Config::new(width, gap, 320, 240),
                &data,
                Size::new(320, 240),
            );
            assert_eq!((target.calls, target.empty_calls), (48, 0));
        }
    }
}

#[test]
fn cells_at_the_limits_of_i32() {
    let data = data::<4, 3>(&[]);
    let window = Size::new(64, 64);
    for width in [1, 3, 20] {
        // The grid ends at i32::MAX exactly, and one pixel past it, where the
        // last column and row are left out.
        for past in [0, 1] {
            let mut config = Config::new(width, 0, 40, 30);
            config.viewport.top_left = Point::new(i32::MAX - 40 + past, i32::MAX - 30 + past);
            check(&config, &data, window);
        }
        // The grid starts at i32::MIN.
        let mut config = Config::new(width, 0, 40, 30);
        config.viewport.top_left = Point::new(i32::MIN, i32::MIN);
        check(&config, &data, window);
    }
}

#[test]
fn grid_longer_than_i32_max() {
    // Four columns of 10^9 pixels: every cell fits, a full-length line does not.
    let data = data::<4, 2>(&[]);
    let mut config = Config::new(3, 0, 4_000_000_000, 40);
    config.viewport.top_left = Point::new(-1_999_999_990, 0);
    check(&config, &data, Size::new(64, 40));
    let mut config = Config::new(3, 0, 40, 4_000_000_000);
    config.viewport.top_left = Point::new(0, -999_999_990);
    check(&config, &data, Size::new(40, 64));
}

#[test]
fn all_nan_without_a_range_fails_after_the_background() {
    let chart = HeatmapChart::builder()
        .ramp(ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE]).unwrap())
        .cell_border(BORDER, 1)
        .background(BACKGROUND)
        .build()
        .unwrap();
    let data = HeatmapData::from_rows([[f32::NAN; 2]; 2]);
    let mut target = Recorder::new(10, 10);
    let viewport = target.bounding_box();
    assert_eq!(
        chart.draw(&data, viewport, &mut target),
        Err(ChartError::InvalidConfiguration)
    );
    assert_eq!(target.calls, 1);
    assert!(target.frame.iter().all(|&c| c == BACKGROUND));
}

#[test]
fn report() {
    let full = data::<8, 6>(&[]);
    let nan = data::<8, 6>(&[(3, 2)]);
    for (name, data, gap) in [
        ("gap 0", &full, 0),
        ("gap 2", &full, 2),
        ("gap 0, one NaN", &nan, 0),
    ] {
        for width in [0, 1, 3, 19, 20, 40] {
            let mut target = Recorder::new(320, 240);
            let config = Config::new(width, gap, 320, 240);
            config
                .chart()
                .draw(data, config.viewport, &mut target)
                .unwrap();
            eprintln!(
                "{name}, width {width}: calls={} empty={} pixels={}",
                target.calls, target.empty_calls, target.written
            );
        }
    }
}
