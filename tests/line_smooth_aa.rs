//! `LineChart` with both `smooth(true)` and `anti_alias(..)`: the
//! anti-aliased line follows the Catmull-Rom curve of the smoothed line.
//!
//! No golden hashes: the references are the same chart without anti-aliasing
//! and the public anti-aliased polyline helper.

#![cfg(all(feature = "line", feature = "anti-aliasing"))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        LineChart, LineChartBuilder,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::ChartError,
    math::interpolation::{CurveInterpolator, InterpolationConfig, InterpolationType},
    render::aa::{draw_aa_polyline, AntiAlias},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 160;
const H: usize = 120;
/// The default margins of `ChartConfig`.
const MARGIN: i32 = 10;

const BACKGROUND: Rgb565 = Rgb565::new(0, 0, 0);
const LINE: Rgb565 = Rgb565::new(31, 63, 31);

/// Data with sharp bends, where the curve leaves the straight segments.
const BENT: [(f32, f32); 6] = [
    (0.0, 0.0),
    (1.0, 8.0),
    (2.0, 9.0),
    (3.0, 1.0),
    (4.0, 0.0),
    (5.0, 10.0),
];

#[derive(Clone, PartialEq)]
struct Fb(Vec<Rgb565>);

impl Fb {
    fn new() -> Self {
        Fb(vec![BACKGROUND; W * H])
    }
    /// Pixels at least `level` (of 63 green steps) bright.
    fn pixels(&self, level: u8) -> Vec<Point> {
        (0..W * H)
            .filter(|&i| self.0[i].g() >= level)
            .map(|i| Point::new((i % W) as i32, (i / W) as i32))
            .collect()
    }
    /// Number of pixels that differ; keeps failure messages short.
    fn diff(&self, other: &Fb) -> usize {
        self.0.iter().zip(&other.0).filter(|(a, b)| a != b).count()
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.0[p.y as usize * W + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for &(x, y) in points {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

/// `n` points zig-zagging upwards.
fn zigzag(n: usize) -> Vec<(f32, f32)> {
    (0..n)
        .map(|i| (i as f32, (i % 2) as f32 * 5.0 + i as f32 * 0.1))
        .collect()
}

type Builder = LineChartBuilder<Rgb565>;

fn render(
    points: &[(f32, f32)],
    options: impl FnOnce(Builder) -> Builder,
) -> Result<Fb, ChartError> {
    let chart = options(LineChart::builder().line_color(LINE))
        .build()
        .unwrap();
    let mut fb = Fb::new();
    chart.draw(
        &series(points),
        &ChartConfig::default(),
        Rectangle::new(Point::zero(), fb.size()),
        &mut fb,
    )?;
    Ok(fb)
}

fn smooth(b: Builder) -> Builder {
    b.smooth(true)
}
fn aa(b: Builder) -> Builder {
    b.anti_alias(BACKGROUND)
}
fn both(b: Builder) -> Builder {
    aa(smooth(b))
}

/// Every pixel of `of` has one of `near` at most 1 pixel away.
fn assert_within_one_pixel(of: &[Point], near: &[Point], what: &str) {
    let far: Vec<&Point> = of
        .iter()
        .filter(|p| {
            !near
                .iter()
                .any(|q| (p.x - q.x).abs() <= 1 && (p.y - q.y).abs() <= 1)
        })
        .collect();
    assert!(far.is_empty(), "{what}: {} pixels: {far:?}", far.len());
}

/// `points` placed in the default plot area, scaled to the bounds of `data`.
fn screen(data: &[(f32, f32)], points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let range = |values: &mut dyn Iterator<Item = f32>| {
        values.fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let (min_x, max_x) = range(&mut data.iter().map(|p| p.0));
    let (min_y, max_y) = range(&mut data.iter().map(|p| p.1));
    let plot_w = W as i32 - 2 * MARGIN;
    let plot_h = H as i32 - 2 * MARGIN;
    points
        .iter()
        .map(|&(x, y)| {
            let norm_x = (x - min_x) / (max_x - min_x);
            let norm_y = (y - min_y) / (max_y - min_y);
            (
                MARGIN as f32 + norm_x * (plot_w as f32 - 1.0),
                (MARGIN + plot_h - 1) as f32 - norm_y * (plot_h as f32 - 1.0),
            )
        })
        .collect()
}

/// What `draw_aa_polyline` draws for `points` placed by [`screen`].
fn reference(data: &[(f32, f32)], points: &[(f32, f32)], width: f32) -> Fb {
    let mut fb = Fb::new();
    draw_aa_polyline(
        &screen(data, points),
        width,
        LINE,
        &AntiAlias::over(BACKGROUND),
        &mut fb,
    )
    .unwrap();
    fb
}

fn curve(data: &[(f32, f32)], subdivisions: u32) -> Vec<(f32, f32)> {
    let points: Vec<Point2D> = data.iter().map(|&(x, y)| Point2D::new(x, y)).collect();
    let config =
        InterpolationConfig::new(InterpolationType::CatmullRom).with_subdivisions(subdivisions);
    CurveInterpolator::interpolate(&points, &config)
        .unwrap()
        .iter()
        .map(|p| (p.x, p.y))
        .collect()
}

#[test]
fn line_follows_the_smoothed_curve() {
    for width in [1, 3] {
        let hard = render(&BENT, |b| smooth(b).line_width(width)).unwrap();
        let soft = render(&BENT, |b| both(b).line_width(width)).unwrap();
        // Nothing of the hard curve is missing, and nothing at least half
        // covered lies off it.
        assert_within_one_pixel(&hard.pixels(1), &soft.pixels(1), "curve without line");
        assert_within_one_pixel(&soft.pixels(32), &hard.pixels(1), "line off the curve");
    }
}

#[test]
fn line_is_not_the_straight_one() {
    let straight = render(&BENT, aa).unwrap();
    let soft = render(&BENT, both).unwrap();
    assert!(soft.diff(&straight) > 50, "{}", soft.diff(&straight));
}

#[test]
fn line_is_the_anti_aliased_polyline_through_the_curve_points() {
    for subdivisions in [2, 8, 16] {
        let soft = render(&BENT, |b| both(b).smooth_subdivisions(subdivisions)).unwrap();
        let want = reference(&BENT, &curve(&BENT, subdivisions), 1.0);
        assert_eq!(soft.diff(&want), 0, "{subdivisions} subdivisions");
    }
}

/// The brightest each pixel gets from any one segment of `screen` drawn
/// alone.
fn max_over_segments(screen: &[(f32, f32)], width: f32) -> Fb {
    let mut max = Fb::new();
    for segment in screen.windows(2) {
        let mut one = Fb::new();
        draw_aa_polyline(segment, width, LINE, &AntiAlias::over(BACKGROUND), &mut one).unwrap();
        for (m, p) in max.0.iter_mut().zip(&one.0) {
            // White on black: every channel grows with the coverage.
            *m = Rgb565::new(m.r().max(p.r()), m.g().max(p.g()), m.b().max(p.b()));
        }
    }
    max
}

/// Curve points under a pixel apart, many segments near one another: a
/// segment several steps away must not dim what another one covers more.
#[test]
fn dense_noisy_curve_keeps_the_highest_coverage_of_any_segment() {
    let noisy = |n: usize, step: usize, modulus: usize| -> Vec<(f32, f32)> {
        (0..n)
            .map(|i| (i as f32, ((i * step) % modulus) as f32))
            .collect()
    };
    for (data, subdivisions) in [(noisy(50, 37, 11), 5), (noisy(32, 7, 5), 8)] {
        for width in [1, 3, 8] {
            let soft = render(&data, |b| {
                both(b).smooth_subdivisions(subdivisions).line_width(width)
            })
            .unwrap();
            let screen = screen(&data, &curve(&data, subdivisions));
            let want = max_over_segments(&screen, width as f32);
            assert_eq!(
                soft.diff(&want),
                0,
                "width {width}, {subdivisions} subdivisions"
            );
        }
    }
}

/// Counts the writes of each pixel and the `draw_iter` calls.
struct Writes {
    per_pixel: Vec<u32>,
    draw_iter: usize,
}

impl OriginDimensions for Writes {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Writes {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.draw_iter += 1;
        for Pixel(p, _) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.per_pixel[p.y as usize * W + p.x as usize] += 1;
            }
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        for (p, _) in area.points().zip(colors) {
            self.per_pixel[p.y as usize * W + p.x as usize] += 1;
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fill_contiguous(area, core::iter::repeat(color))
    }
}

#[test]
fn dense_curve_is_sent_as_spans_writing_each_pixel_once() {
    let data: Vec<(f32, f32)> = (0..50)
        .map(|i| (i as f32, ((i * 37) % 11) as f32))
        .collect();
    let chart = LineChart::builder()
        .line_color(LINE)
        .smooth(true)
        .smooth_subdivisions(5)
        .anti_alias(BACKGROUND)
        .line_width(3)
        .build()
        .unwrap();
    let mut writes = Writes {
        per_pixel: vec![0; W * H],
        draw_iter: 0,
    };
    chart
        .draw(
            &series(&data),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), writes.size()),
            &mut writes,
        )
        .unwrap();
    assert_eq!(writes.draw_iter, 0);
    assert_eq!(writes.per_pixel.iter().max(), Some(&1));
}

#[test]
fn two_points_are_not_smoothed() {
    let data = [(0.0, 1.0), (4.0, 9.0)];
    let soft = render(&data, both).unwrap();
    assert_eq!(soft.diff(&render(&data, aa).unwrap()), 0);
    assert_eq!(soft.diff(&reference(&data, &data, 1.0)), 0);
}

#[test]
fn smoothing_is_limited_to_256_curve_points() {
    // 51 segments of 5 points and the last point: exactly 256.
    let at_limit = zigzag(52);
    let over = zigzag(53);
    let options = |b: Builder| both(b).smooth_subdivisions(5);
    assert!(render(&at_limit, options).is_ok());
    assert_eq!(render(&over, options).err(), Some(ChartError::MemoryFull));
    // Without smoothing there is no such limit.
    let straight = render(&over, |b| aa(b).smooth_subdivisions(5)).unwrap();
    assert_eq!(straight.diff(&reference(&over, &over, 1.0)), 0);
}

#[test]
fn one_option_alone_is_unchanged() {
    // Anti-aliasing alone: straight segments between the data points.
    let straight = render(&BENT, aa).unwrap();
    assert_eq!(straight.diff(&reference(&BENT, &BENT, 1.0)), 0);
    // Smoothing alone: hard pixels only.
    let hard = render(&BENT, smooth).unwrap();
    assert_eq!(hard.pixels(1), hard.pixels(63));
}

/// Counts the pixels written inside and outside `area`, on a display larger
/// than it.
struct Outside {
    area: Rectangle,
    inside: usize,
    outside: usize,
}

impl Outside {
    fn count(&mut self, p: Point) {
        if self.area.contains(p) {
            self.inside += 1;
        } else {
            self.outside += 1;
        }
    }
}

impl OriginDimensions for Outside {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Outside {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            self.count(p);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        for p in area.points() {
            self.count(p);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, _colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.fill_solid(area, LINE)
    }
}

/// The curve swings far past steep data, further than the margins: the line
/// is cut at the edge of the viewport.
#[test]
fn curve_overshooting_the_data_stays_inside_the_viewport() {
    const HIGH: f32 = 413_119.38;
    // Overshoot below, above, and both after swapping x and y.
    let below = [(0.0, 0.0), (0.0, 0.0), (0.0, HIGH)];
    let above = [(0.0, HIGH), (0.0, HIGH), (0.0, 0.0)];
    let swapped = |d: [(f32, f32); 3]| d.map(|(x, y)| (y, x));
    // A small viewport in the middle of the display, so that all four sides
    // can be left.
    let area = Rectangle::new(Point::new(40, 30), Size::new(40, 60));
    for data in [below, above, swapped(below), swapped(above)] {
        for width in [1, 3, 7, 8] {
            let chart = LineChart::builder()
                .line_color(LINE)
                .smooth(true)
                .smooth_subdivisions(4)
                .anti_alias(BACKGROUND)
                .line_width(width)
                .margins(Margins::all(1))
                .build()
                .unwrap();
            let mut target = Outside {
                area,
                inside: 0,
                outside: 0,
            };
            chart
                .draw(&series(&data), chart.config(), area, &mut target)
                .unwrap();
            assert!(target.inside > 0, "nothing drawn: {data:?}, width {width}");
            assert_eq!(target.outside, 0, "{data:?}, width {width}");
        }
    }
}
