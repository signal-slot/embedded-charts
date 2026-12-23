//! An anti-aliased `LineChart` line over its own area fill: an edge pixel
//! that lies on the fill is blended with the fill colour, every other one
//! with the colour given to `anti_alias`.
//!
//! No golden hashes: the references are the same line without a fill, drawn
//! once over the background colour and once over the fill colour, and the
//! pixels the fill paints when the line is not anti-aliased.

#![cfg(all(feature = "line", feature = "anti-aliasing"))]

use std::collections::BTreeSet;

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        LineChart, LineChartBuilder,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: i32 = 128;
const H: i32 = 64;

const BACKGROUND: Rgb565 = Rgb565::WHITE;
const LINE: Rgb565 = Rgb565::BLUE;
const FILL: Rgb565 = Rgb565::CSS_LIGHT_GREEN;

type Builder = LineChartBuilder<Rgb565>;
type Data = [(f32, f32)];
/// Sets the shape of the line on a builder.
type Shape = fn(Builder) -> Builder;

/// The reported chart.
const PEAK: [(f32, f32); 3] = [(0.0, 20.0), (1.0, 70.0), (2.0, 40.0)];

/// Nearly vertical segments in both directions, and a vertical one.
const STEEP: [(f32, f32); 7] = [
    (0.0, 0.0),
    (0.3, 9.0),
    (0.7, 1.0),
    (5.0, 2.0),
    (5.0, 10.0),
    (5.4, 0.0),
    (9.0, 6.0),
];

/// x goes back and forth: some segments lie wholly on the fill, others
/// wholly above it.
const BACK_AND_FORTH: [(f32, f32); 6] = [
    (0.0, 2.0),
    (4.0, 9.0),
    (2.0, 0.0),
    (6.0, 10.0),
    (5.0, 1.0),
    (9.0, 6.0),
];

/// Two runs that overlap in x: the fill under a pixel can be the other run's.
const GAP: [(f32, f32); 7] = [
    (0.0, 8.0),
    (3.0, 10.0),
    (6.0, 7.0),
    (f32::NAN, 0.0),
    (2.0, 1.0),
    (5.0, 4.0),
    (9.0, 0.0),
];

/// Dense, so that a wide line reaches over many segments.
fn wave() -> Vec<(f32, f32)> {
    (0..40)
        .map(|i| (i as f32, ((i * 7) % 11) as f32 + (i / 8) as f32))
        .collect()
}

/// Frame buffer that also records every pixel write and draw call.
struct Fb {
    picture: Vec<Rgb565>,
    written: Vec<(i32, i32)>,
    calls: usize,
    /// Pixels painted in exactly the fill colour.
    fill: BTreeSet<(i32, i32)>,
}

impl Fb {
    fn new(clear: Rgb565) -> Self {
        Fb {
            picture: vec![clear; (W * H) as usize],
            written: Vec::new(),
            calls: 0,
            fill: BTreeSet::new(),
        }
    }
    fn at(&self, x: i32, y: i32) -> Rgb565 {
        self.picture[(y * W + x) as usize]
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
        self.calls += 1;
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && p.x < W && p.y < H {
                self.picture[(p.y * W + p.x) as usize] = c;
                self.written.push((p.x, p.y));
                if c == FILL {
                    self.fill.insert((p.x, p.y));
                }
            }
        }
        Ok(())
    }
}

fn render(
    points: &Data,
    clear: Rgb565,
    margins: Margins,
    options: impl FnOnce(Builder) -> Builder,
) -> Fb {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let chart = options(LineChart::builder().line_color(LINE).margins(margins))
        .build()
        .unwrap();
    let config = ChartConfig {
        margins,
        background_color: None,
        ..ChartConfig::default()
    };
    let mut fb = Fb::new(clear);
    let area = Rectangle::new(Point::zero(), fb.size());
    chart.draw(&data, &config, area, &mut fb).unwrap();
    fb
}

/// Compare the filled, anti-aliased chart with the references.
fn check(name: &str, points: &Data, margins: Margins, shape: Shape) {
    let actual = render(points, BACKGROUND, margins, |b| {
        shape(b).fill_area(FILL).anti_alias(BACKGROUND)
    });
    // The hard line is drawn over the fill, which is recorded as painted.
    let filled = render(points, BACKGROUND, margins, |b| shape(b).fill_area(FILL));
    let hard = render(points, BACKGROUND, margins, shape);
    let over_background = render(points, BACKGROUND, margins, |b| {
        shape(b).anti_alias(BACKGROUND)
    });
    let over_fill = render(points, FILL, margins, |b| shape(b).anti_alias(FILL));

    let line: BTreeSet<_> = over_background.written.iter().copied().collect();
    let (mut edges_on_fill, mut edges_on_background) = (0, 0);
    let (mut wrong_on_fill, mut wrong_elsewhere) = (Vec::new(), Vec::new());
    for y in 0..H {
        for x in 0..W {
            let on_fill = filled.fill.contains(&(x, y));
            let on_line = line.contains(&(x, y));
            let want = match (on_line, on_fill) {
                (true, true) => over_fill.at(x, y),
                (true, false) => over_background.at(x, y),
                (false, true) => FILL,
                (false, false) => BACKGROUND,
            };
            if on_line && over_background.at(x, y) != LINE {
                *(if on_fill {
                    &mut edges_on_fill
                } else {
                    &mut edges_on_background
                }) += 1;
            }
            if actual.at(x, y) != want {
                (if on_fill {
                    &mut wrong_on_fill
                } else {
                    &mut wrong_elsewhere
                })
                .push((x, y));
            }
        }
    }
    assert!(
        edges_on_fill > 20 && edges_on_background > 20,
        "{name}: the line must have edge pixels on both sides: \
         {edges_on_fill} on the fill, {edges_on_background} beside it"
    );
    assert!(
        wrong_on_fill.is_empty() && wrong_elsewhere.is_empty(),
        "{name}: {} of {edges_on_fill} edge pixels on the fill are not blended with the fill \
         colour (first: {:?}); {} wrong pixels beside the fill (first: {:?})",
        wrong_on_fill.len(),
        wrong_on_fill.first(),
        wrong_elsewhere.len(),
        wrong_elsewhere.first(),
    );
    // Same work for the display as the fill and the line drawn separately.
    assert_eq!(
        actual.calls,
        filled.calls - hard.calls + over_background.calls,
        "{name}: draw calls"
    );
    assert_eq!(
        actual.written.len(),
        filled.written.len() - hard.written.len() + over_background.written.len(),
        "{name}: written pixels"
    );
}

/// Straight and smoothed, each with line widths 1 to 9.
fn check_shapes(name: &str, points: &Data) {
    let shapes: [(&str, Shape); 8] = [
        ("width 1", |b| b),
        ("width 2", |b| b.line_width(2)),
        ("width 3", |b| b.line_width(3)),
        ("width 9", |b| b.line_width(9)),
        ("smooth", |b| b.smooth(true).smooth_subdivisions(4)),
        ("smooth, width 2", |b| {
            b.smooth(true).smooth_subdivisions(4).line_width(2)
        }),
        ("smooth, width 3", |b| {
            b.smooth(true).smooth_subdivisions(4).line_width(3)
        }),
        ("smooth, width 9", |b| {
            b.smooth(true).smooth_subdivisions(4).line_width(9)
        }),
    ];
    for (shape_name, shape) in shapes {
        check(
            &format!("{name}, {shape_name}"),
            points,
            Margins::all(10),
            shape,
        );
    }
}

#[test]
fn reported_chart() {
    check("peak", &PEAK, Margins::all(10), |b| b);
}

#[test]
fn reported_chart_smoothed() {
    check("peak, smooth", &PEAK, Margins::all(10), |b| b.smooth(true));
}

#[test]
fn thick_lines() {
    for width in [2, 3, 5, 9] {
        let shape: Shape = match width {
            2 => |b| b.line_width(2),
            3 => |b| b.line_width(3),
            5 => |b| b.line_width(5),
            _ => |b| b.line_width(9),
        };
        check(
            &format!("peak, width {width}"),
            &PEAK,
            Margins::all(10),
            shape,
        );
    }
}

#[test]
fn steep_segments() {
    check_shapes("steep", &STEEP);
}

#[test]
fn x_back_and_forth() {
    check_shapes("back and forth", &BACK_AND_FORTH);
}

#[test]
fn runs_that_overlap() {
    check_shapes("gap", &GAP);
}

#[test]
fn many_segments() {
    check_shapes("wave", &wave());
}

/// Without margins the line's edges reach past the plot area on every side.
#[test]
fn no_margins() {
    check("peak, no margins", &PEAK, Margins::all(0), |b| {
        b.line_width(3)
    });
    check("steep, no margins", &STEEP, Margins::all(0), |b| {
        b.line_width(3)
    });
}

/// A line in the colour of the background: every line pixel looks the same
/// over the background, but not over the fill.
#[test]
fn line_in_the_background_colour() {
    let shape: Shape = |b| b.line_color(BACKGROUND).line_width(2);
    let margins = Margins::all(10);
    let actual = render(&PEAK, BACKGROUND, margins, |b| {
        shape(b).fill_area(FILL).anti_alias(BACKGROUND)
    });
    let filled = render(&PEAK, BACKGROUND, margins, |b| shape(b).fill_area(FILL));
    let over_fill = render(&PEAK, FILL, margins, |b| shape(b).anti_alias(FILL));
    for &(x, y) in &filled.fill {
        assert_eq!(actual.at(x, y), over_fill.at(x, y), "({x}, {y})");
    }
}
