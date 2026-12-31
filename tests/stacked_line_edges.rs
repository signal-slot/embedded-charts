//! Edges of the stacked line chart's plot area: nothing is filled below the
//! last plot row, and the fill reaches the last plot column.
//!
//! The plot is 41x41 pixels (or 1x41) and the values are chosen so that every
//! screen coordinate is exact, on every math backend.

#![cfg(feature = "stacked-lines")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        AnimatedStackedLineChart, StackedData,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::BTreeMap;

const SIDE: i32 = 41;
const COLORS: [Rgb565; 3] = [Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN];
const MARGINS: [u32; 2] = [0, 10];
const WIDTHS: [u32; 2] = [1, 2];

/// Keeps every pixel, also those outside the viewport.
#[derive(Default)]
struct PixelMap(BTreeMap<(i32, i32), Rgb565>);

impl OriginDimensions for PixelMap {
    fn size(&self) -> Size {
        Size::new(SIDE as u32 + 20, SIDE as u32 + 20)
    }
}

impl DrawTarget for PixelMap {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            self.0.insert((p.x, p.y), c);
        }
        Ok(())
    }
}

fn data(layers: &[&[f32]]) -> StackedData<Point2D, 256> {
    let mut data = StackedData::new();
    for (i, values) in layers.iter().enumerate() {
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        for (x, &y) in values.iter().enumerate() {
            series.push(Point2D::new(x as f32, y)).unwrap();
        }
        data.add_layer(series, "layer", COLORS[i]).unwrap();
    }
    data
}

/// Draw into a plot of `plot_width` x 41 pixels, `margin` pixels inside the
/// viewport. Returned coordinates are relative to the plot's top left corner.
fn draw(
    layers: &[&[f32]],
    plot_width: i32,
    margin: u32,
    line_width: u32,
    smooth: bool,
) -> BTreeMap<(i32, i32), Rgb565> {
    let chart = AnimatedStackedLineChart::<Rgb565>::builder()
        .line_width(line_width)
        .smooth_lines(smooth)
        .build()
        .unwrap();
    let config = ChartConfig::<Rgb565> {
        margins: Margins {
            top: margin,
            right: margin,
            bottom: margin,
            left: margin,
        },
        background_color: None,
        ..ChartConfig::default()
    };
    let viewport = Rectangle::new(
        Point::zero(),
        Size::new(plot_width as u32 + 2 * margin, SIDE as u32 + 2 * margin),
    );
    let mut target = PixelMap::default();
    chart
        .draw(&data(layers), &config, viewport, &mut target)
        .unwrap();
    let m = margin as i32;
    target
        .0
        .into_iter()
        .map(|((x, y), c)| ((x - m, y - m), c))
        .collect()
}

fn cases() -> impl Iterator<Item = (u32, u32, bool)> {
    MARGINS.into_iter().flat_map(|m| {
        WIDTHS
            .into_iter()
            .flat_map(move |w| [false, true].into_iter().map(move |s| (m, w, s)))
    })
}

/// Tops of the flat layers are at rows 30, 20 and 0.
const FLAT: [&[f32]; 3] = [&[10.0; 5], &[10.0; 5], &[20.0; 5]];
/// Rising and falling segments, ending in a flat one; the total reaches 40.
const SLOPED: [&[f32]; 3] = [
    &[10.0, 20.0, 5.0, 10.0, 10.0],
    &[5.0, 10.0, 5.0, 20.0, 20.0],
    &[10.0, 10.0, 5.0, 10.0, 10.0],
];

#[test]
fn nothing_is_drawn_below_the_plot() {
    for (margin, line_width, smooth) in cases() {
        for layers in [FLAT, SLOPED] {
            let pixels = draw(&layers, SIDE, margin, line_width, smooth);
            let below = pixels.keys().filter(|&&(_, y)| y >= SIDE).count();
            assert_eq!(
                below, 0,
                "margin {margin}, line width {line_width}, smooth {smooth}"
            );
        }
    }
}

#[test]
fn the_last_column_is_filled_like_its_neighbour() {
    for (margin, line_width, smooth) in cases() {
        for layers in [FLAT, SLOPED] {
            let pixels = draw(&layers, SIDE, margin, line_width, smooth);
            for y in 0..SIDE {
                assert_eq!(
                    pixels.get(&(SIDE - 1, y)),
                    pixels.get(&(SIDE - 2, y)),
                    "row {y}, margin {margin}, line width {line_width}, smooth {smooth}"
                );
            }
        }
    }
}

#[test]
fn every_column_is_filled_from_its_top_to_the_baseline() {
    for (margin, line_width, smooth) in cases() {
        let pixels = draw(&SLOPED, SIDE, margin, line_width, smooth);
        for x in 0..SIDE {
            let top = (0..SIDE)
                .find(|&y| pixels.contains_key(&(x, y)))
                .unwrap_or_else(|| panic!("column {x} is empty"));
            for y in top..SIDE {
                assert!(
                    pixels.contains_key(&(x, y)),
                    "gap at ({x}, {y}), margin {margin}, line width {line_width}, smooth {smooth}"
                );
            }
        }
    }
}

/// With 1-pixel outlines the whole picture of flat layers is known: a shared
/// boundary row has the colour of the lower layer.
#[test]
fn flat_layers_fill_exactly_the_plot() {
    for (margin, _, smooth) in cases() {
        let pixels = draw(&FLAT, SIDE, margin, 1, smooth);
        let expected: BTreeMap<_, _> = (0..SIDE)
            .flat_map(|y| {
                let color = match y {
                    30.. => COLORS[0],
                    20.. => COLORS[1],
                    _ => COLORS[2],
                };
                (0..SIDE).map(move |x| ((x, y), color))
            })
            .collect();
        assert_eq!(pixels, expected, "margin {margin}, smooth {smooth}");
    }
}

#[test]
fn a_layer_of_zeros_stays_on_the_baseline_row() {
    for (margin, _, smooth) in cases() {
        let pixels = draw(&[&[0.0; 5]], SIDE, margin, 1, smooth);
        let expected: BTreeMap<_, _> = (0..SIDE).map(|x| ((x, SIDE - 1), COLORS[0])).collect();
        assert_eq!(pixels, expected, "margin {margin}, smooth {smooth}");
    }
}

#[test]
fn a_layer_of_zeros_between_others_is_hidden() {
    for (margin, line_width, smooth) in cases() {
        let with = draw(
            &[&[10.0; 5], &[0.0; 5], &[30.0; 5]],
            SIDE,
            margin,
            line_width,
            smooth,
        );
        assert!(
            with.values().all(|&c| c != COLORS[1]),
            "margin {margin}, line width {line_width}, smooth {smooth}"
        );
    }
}

#[test]
fn a_single_point_is_a_dot_per_layer() {
    for (margin, line_width, smooth) in cases() {
        let pixels = draw(&[&[10.0], &[30.0]], SIDE, margin, line_width, smooth);
        // The upper layer's dot is on the top row, so it loses the rows above.
        let columns = 20 - line_width as i32 / 2..=20;
        let expected: BTreeMap<_, _> = columns
            .flat_map(|x| {
                let lower = (31 - line_width as i32..=30).map(move |y| ((x, y), COLORS[0]));
                lower.chain([((x, 0), COLORS[1])])
            })
            .collect();
        assert_eq!(pixels, expected, "margin {margin}, line width {line_width}");
    }
}

#[test]
fn a_one_pixel_wide_plot_is_filled() {
    for (margin, _, smooth) in cases() {
        let pixels = draw(&[&[10.0; 3], &[30.0; 3]], 1, margin, 1, smooth);
        let expected: BTreeMap<_, _> = (0..SIDE)
            .map(|y| ((0, y), if y >= 30 { COLORS[0] } else { COLORS[1] }))
            .collect();
        assert_eq!(pixels, expected, "margin {margin}, smooth {smooth}");
    }
}
