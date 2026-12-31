//! Log-scaled bubble sizes and distance colours of a scatter chart, on every
//! math backend. The expected values are computed here with `std` floats.

#![cfg(feature = "scatter")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        ColorMapping, ColorMappingStrategy, PointShape, ScatterChart, SizeMapping, SizeScaling,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: u32 = 2048;

/// Records the filled rectangles, which is what square markers are drawn as.
#[derive(Default)]
struct Squares(Vec<(Rectangle, Rgb565)>);

impl OriginDimensions for Squares {
    fn size(&self) -> Size {
        Size::new(SIDE, SIDE)
    }
}

impl DrawTarget for Squares {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        assert_eq!(pixels.into_iter().count(), 0, "only filled squares");
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.0.push((*area, color));
        Ok(())
    }
}

/// The squares of `points`, one per point and in data order.
fn draw(chart: &ScatterChart<Rgb565>, points: &[(f32, f32)]) -> Vec<(Rectangle, Rgb565)> {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let mut target = Squares::default();
    let viewport = Rectangle::new(Point::zero(), Size::new(SIDE, SIDE));
    // Room for half of the largest marker: the chart is clipped to `viewport`.
    let config = ChartConfig {
        margins: Margins::all(256),
        ..ChartConfig::default()
    };
    chart.draw(&data, &config, viewport, &mut target).unwrap();
    assert_eq!(target.0.len(), points.len());
    target.0
}

/// Sizes of log-scaled bubbles whose Y values, from 0 to 1, are `values`.
fn log_sizes(min_size: u32, max_size: u32, values: &[f32]) -> Vec<u32> {
    let chart = ScatterChart::builder()
        .point_shape(PointShape::Square)
        .with_size_mapping(SizeMapping {
            min_size,
            max_size,
            scaling: SizeScaling::Logarithmic,
        })
        .build()
        .unwrap();
    let points: Vec<_> = values
        .iter()
        .enumerate()
        .map(|(i, &v)| (i as f32, v))
        .collect();
    draw(&chart, &points)
        .iter()
        .map(|(area, _)| area.size.width)
        .collect()
}

#[test]
fn log_sizes_agree_with_f32_within_one_pixel() {
    // The default-like range, and the largest marker that is drawn.
    for (min, max) in [(4, 40), (1, 512)] {
        // 0 and 1 fix the data bounds, so that Y is the normalised value.
        for offset in 0..16 {
            let mut values = vec![0.0f32, 1.0];
            values.extend((0..254).map(|i| (i * 16 + offset) as f32 / (254.0 * 16.0)));
            let sizes = log_sizes(min, max, &values);
            assert_eq!((sizes[0], sizes[1]), (min, max));
            for (&v, &got) in values.iter().zip(&sizes) {
                let want = min + (v.ln_1p() / core::f32::consts::LN_2 * (max - min) as f32) as u32;
                assert!(
                    got.abs_diff(want) <= 1,
                    "range {min}..{max}, value {v}: size {got}, f32 gives {want}"
                );
            }
        }
    }
}

/// Palette index of each point under `DistanceBased` colours.
fn distance_colors(colors: u8, points: &[(f32, f32)]) -> Vec<u8> {
    let mut palette = heapless::Vec::new();
    for i in 0..colors {
        palette.push(Rgb565::new(i, 0, 0)).unwrap();
    }
    let chart = ScatterChart::builder()
        .point_shape(PointShape::Square)
        .with_color_mapping(ColorMapping {
            colors: palette,
            strategy: ColorMappingStrategy::DistanceBased,
        })
        .build()
        .unwrap();
    draw(&chart, points)
        .iter()
        .map(|(_, color)| color.r())
        .collect()
}

/// Points in the unit square; the last one is the corner that sets the bounds.
fn unit_points() -> Vec<(f32, f32)> {
    let mut points: Vec<_> = (0..255u32)
        .map(|i| {
            let x = (i * 97 % 256) as f32 / 256.0;
            let y = (i * 41 % 255) as f32 / 255.0;
            (x, y)
        })
        .collect();
    points.push((1.0, 1.0));
    points
}

/// Distance relative to the corner (1, 1), in `f64`.
fn ratio((x, y): (f32, f32)) -> f64 {
    (x as f64).hypot(y as f64) / 2f64.sqrt()
}

/// Whether the distance ratio is within `margin` of a colour boundary.
fn near_boundary(ratio: f64, colors: u8, margin: f64) -> bool {
    let steps = (colors - 1) as f64;
    let nearest = (ratio * steps).round() / steps;
    (ratio - nearest).abs() <= margin
}

/// Units of the data: tiny, ordinary and large.
const UNITS: [f32; 3] = [1e-4, 1.0, 1e4];

fn scaled(unit: f32) -> Vec<(f32, f32)> {
    unit_points()
        .iter()
        .map(|&(x, y)| (x * unit, y * unit))
        .collect()
}

#[test]
fn distance_colors_do_not_depend_on_the_unit() {
    // Rounding the scaled coordinates differs between units, by less than
    // this much of the distance ratio.
    const MARGIN: f64 = 0.001;
    let [tiny, one, large] = UNITS.map(|unit| distance_colors(16, &scaled(unit)));
    for (i, &p) in unit_points().iter().enumerate() {
        if near_boundary(ratio(p), 16, MARGIN) {
            continue;
        }
        assert_eq!(
            [tiny[i], large[i]],
            [one[i], one[i]],
            "point {p:?}, ratio {}",
            ratio(p)
        );
    }
    for colors in [tiny, one, large] {
        let mut used = colors.clone();
        used.sort_unstable();
        used.dedup();
        assert!(used.len() >= 15, "colours used: {used:?}");
    }
}

#[test]
fn distance_colors_agree_with_f64() {
    // The square root of `floating-point` (micromath) is up to 4.3 % off, so
    // its boundaries are moved by up to that much of the distance ratio.
    let margin = if cfg!(feature = "floating-point") {
        0.045
    } else {
        0.001
    };
    for unit in UNITS {
        let got = distance_colors(4, &scaled(unit));
        for (i, &p) in unit_points().iter().enumerate() {
            let want = (ratio(p) * 3.0) as u8;
            let tolerance = u8::from(near_boundary(ratio(p), 4, margin));
            assert!(
                got[i].abs_diff(want) <= tolerance,
                "unit {unit}, point {p:?}: colour {}, f64 gives {want}",
                got[i]
            );
        }
    }
}
