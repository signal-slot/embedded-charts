//! `ConnectionStyle::pattern`: dashed and dotted connection lines.
//!
//! Everything compared here is placed with `f32` and integer arithmetic only,
//! so the tests hold for every math backend.
#![cfg(feature = "scatter")]

use embedded_charts::chart::traits::{Chart, Margins};
use embedded_charts::chart::{
    CollisionSettings, CollisionStrategy, ConnectionStyle, LinePattern, ScatterChart,
};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
    Pixel,
};

const N: usize = 100;
const LINE: Rgb565 = Rgb565::GREEN;

#[derive(PartialEq)]
struct Fb {
    px: [bool; N * N],
}

impl Fb {
    fn at(&self, x: i32, y: i32) -> bool {
        self.px[y as usize * N + x as usize]
    }

    fn count(&self) -> usize {
        self.px.iter().filter(|p| **p).count()
    }

    fn is_subset_of(&self, other: &Fb) -> bool {
        self.px.iter().zip(other.px.iter()).all(|(a, b)| !a || *b)
    }
}

impl core::fmt::Debug for Fb {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        writeln!(f, "Fb, {} pixels", self.count())?;
        for row in self.px.chunks(N) {
            if row.iter().any(|p| *p) {
                for p in row {
                    f.write_str(if *p { "#" } else { "." })?;
                }
                writeln!(f)?;
            }
        }
        Ok(())
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(N as u32, N as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in it {
            if c == LINE && p.x >= 0 && p.y >= 0 && (p.x as usize) < N && (p.y as usize) < N {
                self.px[p.y as usize * N + p.x as usize] = true;
            }
        }
        Ok(())
    }
}

/// The connection lines alone: markers of size 0, no axes, no margins.
fn draw(points: &[(f32, f32)], pattern: LinePattern, width: u32, collisions: bool) -> Fb {
    let mut builder = ScatterChart::<Rgb565>::builder()
        .point_size(0)
        .with_connections(ConnectionStyle {
            color: LINE,
            width,
            pattern,
        });
    if collisions {
        builder = builder.with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: 0,
            strategy: CollisionStrategy::Hide,
        });
    }
    let chart = builder.build().unwrap();
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (x, y) in points {
        data.push(Point2D::new(*x, *y)).unwrap();
    }
    let mut config = chart.config().clone();
    config.margins = Margins::all(0);
    config.background_color = None;
    let mut fb = Fb { px: [false; N * N] };
    chart
        .draw(
            &data,
            &config,
            Rectangle::new(Point::zero(), Size::new(N as u32, N as u32)),
            &mut fb,
        )
        .unwrap();
    fb
}

/// Whether the pixel `d` pixels along a line is part of a dash or a dot, for
/// widths up to 2: dashes of 6 with gaps of 4, dots of 2 with gaps of 2.
fn on(pattern: LinePattern, d: i32) -> bool {
    match pattern {
        LinePattern::Solid => true,
        LinePattern::Dashed => d % 10 < 6,
        LinePattern::Dotted => d % 4 < 2,
    }
}

const PATTERNS: [LinePattern; 3] = [LinePattern::Solid, LinePattern::Dashed, LinePattern::Dotted];

/// The three pictures differ, and the dashed and dotted ones are the solid
/// line with pixels left out.
fn assert_three_patterns(points: &[(f32, f32)], width: u32) -> [Fb; 3] {
    let [solid, dashed, dotted] = PATTERNS.map(|p| draw(points, p, width, false));
    assert_ne!(solid, dashed);
    assert_ne!(solid, dotted);
    assert_ne!(dashed, dotted);
    for patterned in [&dashed, &dotted] {
        assert!(patterned.is_subset_of(&solid), "{patterned:?}{solid:?}");
        // Gaps, but not an empty or nearly empty line.
        assert!(
            patterned.count() * 10 >= solid.count() * 3,
            "{patterned:?}{solid:?}"
        );
        assert!(
            patterned.count() * 10 <= solid.count() * 8,
            "{patterned:?}{solid:?}"
        );
    }
    [solid, dashed, dotted]
}

/// `count` points from 0 to 99, `step` apart.
fn ramp(step: usize, point: impl Fn(f32) -> (f32, f32)) -> Vec<(f32, f32)> {
    (0..100).step_by(step).map(|v| point(v as f32)).collect()
}

#[test]
fn horizontal_line() {
    let pictures = assert_three_patterns(&[(0.0, 1.0), (99.0, 1.0)], 1);
    for (pattern, fb) in PATTERNS.iter().zip(pictures.iter()) {
        let y = (0..N as i32).find(|y| fb.at(0, *y)).unwrap();
        for x in 0..100 {
            assert_eq!(fb.at(x, y), on(*pattern, x), "{pattern:?} x={x}");
        }
    }
}

#[test]
fn vertical_line() {
    let pictures = assert_three_patterns(&[(1.0, 0.0), (1.0, 99.0)], 1);
    for (pattern, fb) in PATTERNS.iter().zip(pictures.iter()) {
        let x = (0..N as i32).find(|x| fb.at(*x, 99)).unwrap();
        for y in 0..100 {
            // The line starts at the first point, at the bottom.
            assert_eq!(fb.at(x, y), on(*pattern, 99 - y), "{pattern:?} y={y}");
        }
    }
}

#[test]
fn diagonal_line() {
    let [_, dashed, dotted] = assert_three_patterns(&[(0.0, 0.0), (99.0, 99.0)], 1);
    // Lengths are measured along the line: 1.414 per diagonal pixel.
    for i in 0..100 {
        let d = (i as f32 * core::f32::consts::SQRT_2 * 16.0) as i32;
        assert_eq!(dashed.at(i, 99 - i), d % 160 < 96, "i={i}");
        assert_eq!(dotted.at(i, 99 - i), d % 64 < 32, "i={i}");
    }
}

#[test]
fn short_segments_do_not_restart_the_pattern() {
    // Segments of 3 pixels, all shorter than a dash.
    let horizontal = ramp(3, |v| (v, 1.0));
    let pictures = assert_three_patterns(&horizontal, 1);
    for (pattern, fb) in PATTERNS.iter().zip(pictures.iter()) {
        assert_eq!(*fb, draw(&[(0.0, 1.0), (99.0, 1.0)], *pattern, 1, false));
    }
    // Segments of one pixel.
    assert_three_patterns(&ramp(1, |v| (v, 1.0)), 1);
    // A zigzag of short sloped segments.
    let zigzag: Vec<_> = (0..34)
        .map(|i| (i as f32 * 3.0, (i % 2) as f32))
        .chain([(99.0, 40.0)])
        .collect();
    assert_three_patterns(&zigzag, 1);
}

#[test]
fn lengths_grow_with_the_width() {
    let ends = [(0.0, 1.0), (99.0, 1.0)];
    let [solid, dashed, dotted] = assert_three_patterns(&ends, 4);
    let y = (0..N as i32).find(|y| solid.at(0, *y)).unwrap();
    for x in 0..100 {
        assert_eq!(dashed.at(x, y), x % 20 < 12, "x={x}");
        assert_eq!(dotted.at(x, y), x % 8 < 4, "x={x}");
    }
}

#[test]
fn pattern_restarts_after_a_break() {
    // Two pieces of line, the second from x = 33 to 99.
    let points = [(0.0, 1.0), (13.0, 1.0), (f32::NAN, 1.0), (33.0, 1.0)];
    let mut points = points.to_vec();
    points.push((99.0, 1.0));
    let dashed = draw(&points, LinePattern::Dashed, 1, false);
    let solid = draw(&points, LinePattern::Solid, 1, false);
    let y = (0..N as i32).find(|y| solid.at(0, *y)).unwrap();
    let start = (20..N as i32).find(|x| solid.at(*x, y)).unwrap();
    for x in start..100 {
        assert_eq!(dashed.at(x, y), on(LinePattern::Dashed, x - start), "x={x}");
    }
}

#[test]
fn same_pattern_with_collision_detection() {
    let points = ramp(3, |v| (v, v));
    for pattern in PATTERNS {
        assert_eq!(
            draw(&points, pattern, 1, true),
            draw(&points, pattern, 1, false),
            "{pattern:?}"
        );
    }
}

#[test]
fn extreme_widths_draw_without_panic() {
    for width in [0, 1, 511, 512, u32::MAX] {
        for pattern in PATTERNS {
            draw(
                &[(0.0, 0.0), (50.0, 99.0), (99.0, 0.0)],
                pattern,
                width,
                false,
            );
        }
    }
    assert_eq!(
        draw(&[(0.0, 1.0), (99.0, 1.0)], LinePattern::Dashed, 0, false).count(),
        0
    );
}
