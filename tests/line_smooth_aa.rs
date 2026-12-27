//! `LineChart` with both `smooth(true)` and `anti_alias(..)`: the
//! anti-aliased line follows the Catmull-Rom curve of the smoothed line.
//!
//! No golden hashes: the references are the same chart without anti-aliasing
//! and the public anti-aliased polyline helper.

#![cfg(all(feature = "line", feature = "anti-aliasing"))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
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

/// What `draw_aa_polyline` draws for `points` placed in the default plot
/// area, scaled to the bounds of `data`.
fn reference(data: &[(f32, f32)], points: &[(f32, f32)], width: f32) -> Fb {
    let range = |values: &mut dyn Iterator<Item = f32>| {
        values.fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    let (min_x, max_x) = range(&mut data.iter().map(|p| p.0));
    let (min_y, max_y) = range(&mut data.iter().map(|p| p.1));
    let plot_w = W as i32 - 2 * MARGIN;
    let plot_h = H as i32 - 2 * MARGIN;
    let screen: Vec<(f32, f32)> = points
        .iter()
        .map(|&(x, y)| {
            let norm_x = (x - min_x) / (max_x - min_x);
            let norm_y = (y - min_y) / (max_y - min_y);
            (
                MARGIN as f32 + norm_x * (plot_w as f32 - 1.0),
                (MARGIN + plot_h - 1) as f32 - norm_y * (plot_h as f32 - 1.0),
            )
        })
        .collect();
    let mut fb = Fb::new();
    draw_aa_polyline(&screen, width, LINE, &AntiAlias::over(BACKGROUND), &mut fb).unwrap();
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

/// Every segment of `points` drawn alone, keeping the brightest value of
/// each pixel: what the line should look like, however its segments overlap.
fn union_of_segments(data: &[(f32, f32)], points: &[(f32, f32)], width: f32) -> Fb {
    let mut union = Fb::new();
    for segment in points.windows(2) {
        let alone = reference(data, segment, width);
        for (u, a) in union.0.iter_mut().zip(&alone.0) {
            *u = Rgb565::new(u.r().max(a.r()), u.g().max(a.g()), u.b().max(a.b()));
        }
    }
    union
}

/// With dense data the curve is made of segments shorter than the stroke is
/// wide, so many of them, not only neighbours, reach the same pixel. None
/// may dim what another one covers: no holes and no notches in the line.
#[test]
fn dense_data_leaves_no_holes_in_the_line() {
    let data: Vec<(f32, f32)> = (0..30)
        .map(|i| (i as f32, [0.0, 8.0, 9.0, 1.0, 0.0, 10.0][i % 6]))
        .collect();
    let points = curve(&data, 8);
    let mut wrong = Vec::new();
    for width in [1, 2, 3, 5] {
        let soft = render(&data, |b| both(b).line_width(width)).unwrap();
        let want = union_of_segments(&data, &points, width as f32);
        if soft != want {
            wrong.push((width, soft.diff(&want)));
        }
    }
    assert!(wrong.is_empty(), "(width, wrong pixels): {wrong:?}");
}

/// A curve that doubles back and crosses itself: segments from far apart in
/// it meet in the same pixels.
#[test]
fn a_curve_crossing_itself_keeps_the_stronger_coverage() {
    let data = [(0.0, 0.0), (8.0, 9.0), (9.0, 1.0), (1.0, 8.0), (7.0, 0.0)];
    let points = curve(&data, 16);
    for width in [1, 4] {
        let soft = render(&data, |b| both(b).line_width(width).smooth_subdivisions(16)).unwrap();
        let want = union_of_segments(&data, &points, width as f32);
        assert_eq!(soft.diff(&want), 0, "width {width}");
    }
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
