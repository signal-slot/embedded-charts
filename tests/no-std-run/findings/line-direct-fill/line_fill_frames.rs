//! Prints one hash per frame of `LineChart` and `CurveChart`, for
//! `check.sh` of this finding, which compares the lines of two builds of the
//! library. It is not a test of the repository: `check.sh` copies it into the
//! `tests/` folder of a scratch copy.
//!
//! `FRAME <case> <hash> <lit pixels> <draw result>` for every frame, then
//! `CALLS <draw_iter pixels> <fill_solid calls>` over all frames, which tells
//! whether the two builds draw differently at all, and
//! `PANEL <case> <draw_iter pixels>` for every chart drawn in a dashboard panel.
//!
//! The `ranged` cases have fixed axes, 0 to 4 and 0 to 10, and data that leaves
//! them, so that the line is cut at the plot area.

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        CurveChart, LineChart,
    },
    dashboard::{GridPosition, SimpleDashboard},
    data::{point::Point2D, series::StaticDataSeries},
    math::interpolation::InterpolationType,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::convert::Infallible;

const W: u32 = 96;
const H: u32 = 64;

/// A frame buffer, which clips like a display, and counts the calls.
struct Frame {
    pixels: Vec<u16>,
    iter_pixels: u64,
    fills: u64,
}

impl Frame {
    fn set(&mut self, p: Point, color: Rgb565) {
        if Rectangle::new(Point::zero(), Size::new(W, H)).contains(p) {
            self.pixels[(p.y as u32 * W + p.x as u32) as usize] = color.into_storage();
        }
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, color) in pixels {
            self.iter_pixels += 1;
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        self.fills += 1;
        let area = area.intersection(&Rectangle::new(Point::zero(), Size::new(W, H)));
        for p in area.points() {
            self.set(p, color);
        }
        Ok(())
    }
}

const DATA: [(&str, &[(f32, f32)]); 6] = [
    (
        "flat",
        &[(0.0, 5.0), (1.0, 5.0), (2.0, 5.0), (3.0, 5.0), (4.0, 5.0)],
    ),
    ("vertical", &[(3.0, 0.0), (3.0, 10.0), (3.0, 4.0)]),
    (
        "vertical-sloped",
        &[(0.0, 0.0), (0.0, 10.0), (5.0, 2.0), (5.0, 9.0)],
    ),
    (
        "sloped",
        &[(0.0, 0.0), (1.0, 7.0), (2.0, 3.0), (3.0, 11.0), (4.0, 5.0)],
    ),
    (
        "stepped",
        &[
            (0.0, 1.0),
            (2.0, 1.0),
            (2.0, 8.0),
            (4.0, 8.0),
            (4.0, 3.0),
            (6.0, 3.0),
        ],
    ),
    (
        "unsorted",
        &[(4.0, 2.0), (0.0, 2.0), (3.0, 9.0), (1.0, 9.0), (2.0, 0.0)],
    ),
];

/// Data that leaves the axis ranges of the `ranged` cases.
const OUTSIDE: [(&str, &[(f32, f32)]); 8] = [
    // Flat, past the left and the right end.
    (
        "left-right",
        &[(-3.0, 5.0), (1.0, 5.0), (3.0, 5.0), (7.0, 5.0)],
    ),
    // Vertical, past the top and the bottom end.
    ("top-bottom", &[(2.0, -6.0), (2.0, 4.0), (2.0, 17.0)]),
    // One segment of each direction leaves on each side and comes back.
    (
        "left",
        &[(2.0, 2.0), (-2.0, 2.0), (-2.0, 8.0), (2.0, 8.0), (3.0, 4.0)],
    ),
    (
        "right",
        &[(2.0, 2.0), (6.0, 2.0), (6.0, 8.0), (2.0, 8.0), (1.0, 4.0)],
    ),
    (
        "top",
        &[(0.0, 3.0), (1.0, 3.0), (1.0, 14.0), (3.0, 14.0), (3.0, 6.0)],
    ),
    (
        "bottom",
        &[(0.0, 6.0), (1.0, 6.0), (1.0, -4.0), (3.0, -4.0), (3.0, 3.0)],
    ),
    // Sloped, through every side.
    (
        "sloped",
        &[
            (-1.0, 5.0),
            (1.0, 13.0),
            (5.0, 6.0),
            (3.0, -3.0),
            (1.0, 2.0),
        ],
    ),
    // Wholly outside, and along the limits.
    (
        "limits",
        &[
            (0.0, 12.0),
            (4.0, 12.0),
            (4.0, 10.0),
            (0.0, 10.0),
            (0.0, 0.0),
            (4.0, 0.0),
        ],
    ),
];

const WIDTHS: [u32; 8] = [0, 1, 2, 3, 4, 5, 8, 16];

/// The whole display, and the same size pushed over two of its corners.
const VIEWPORTS: [(&str, i32, i32); 3] = [
    ("full", 0, 0),
    ("cut-top-left", -30, -20),
    ("cut-bottom-right", 40, 25),
];

#[derive(Default)]
struct Totals {
    iter_pixels: u64,
    fills: u64,
}

fn draw<T>(chart: &T, series: &StaticDataSeries<Point2D, 256>, area: Rectangle) -> (Frame, String)
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let mut frame = Frame {
        pixels: vec![0; (W * H) as usize],
        iter_pixels: 0,
        fills: 0,
    };
    let result = chart.draw(series, &ChartConfig::default(), area, &mut frame);
    (frame, format!("{result:?}"))
}

fn frames<T>(name: &str, data: &[(f32, f32)], chart: &T, totals: &mut Totals)
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let mut series = StaticDataSeries::new();
    for &(x, y) in data {
        series.push(Point2D::new(x, y)).unwrap();
    }
    // The second panel of a 2x2 dashboard: away from the display's origin.
    let panel = SimpleDashboard::new(2, 2, 2).get_viewport(
        GridPosition::new(0, 1),
        Rectangle::new(Point::zero(), Size::new(W, H)),
    );
    let full = Size::new(W, H);
    let mut areas = VIEWPORTS
        .map(|(viewport, x, y)| (viewport, Rectangle::new(Point::new(x, y), full)))
        .to_vec();
    areas.push(("panel", panel));
    for (viewport, area) in areas {
        let (frame, result) = draw(chart, &series, area);
        // FNV-1a
        let hash = frame
            .pixels
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            });
        let lit = frame.pixels.iter().filter(|&&v| v != 0).count();
        println!("FRAME {name},{viewport} {hash:016x} {lit} {result}");
        if viewport == "panel" {
            println!("PANEL {name} {}", frame.iter_pixels);
        }
        totals.iter_pixels += frame.iter_pixels;
        totals.fills += frame.fills;
    }
}

#[test]
fn line_fill_frames() {
    let mut totals = Totals::default();
    // The library's default margins, and none, so that strokes reach the edge.
    let margins = [("margins", Margins::default()), ("bare", Margins::all(0))];
    let anti_alias: &[bool] = if cfg!(feature = "anti-aliasing") {
        &[false, true]
    } else {
        &[false]
    };
    let shapes = DATA
        .iter()
        .map(|&(shape, data)| (shape, data, false))
        .chain(OUTSIDE.iter().map(|&(shape, data)| (shape, data, true)));
    for (shape, data, ranged) in shapes {
        // The case name says which data and whether the axes are fixed.
        let shape = format!("{}{shape}", if ranged { "ranged-" } else { "" });
        let x_axis = || {
            LinearAxis::new(0.0, 4.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
                .show_labels(false)
        };
        let y_axis = || {
            LinearAxis::new(0.0, 10.0, AxisOrientation::Vertical, AxisPosition::Left)
                .show_labels(false)
        };
        for width in WIDTHS {
            for fill in [false, true] {
                for (margin, m) in margins {
                    for smooth in [false, true] {
                        for &aa in anti_alias {
                            let mut b = LineChart::<Rgb565>::builder()
                                .line_color(Rgb565::YELLOW)
                                .line_width(width)
                                .margins(m)
                                .smooth(smooth);
                            if fill {
                                b = b.fill_area(Rgb565::BLUE);
                            }
                            if ranged {
                                b = b.with_x_axis(x_axis()).with_y_axis(y_axis());
                            }
                            #[cfg(feature = "anti-aliasing")]
                            if aa {
                                b = b.anti_alias(Rgb565::BLACK);
                            }
                            let name = format!(
                                "line,{shape},w{width},fill={fill},{margin},smooth={smooth},aa={aa}"
                            );
                            match b.build() {
                                Ok(chart) => frames(&name, data, &chart, &mut totals),
                                Err(e) => println!("FRAME {name} - 0 {e:?}"),
                            }
                        }
                    }
                    // Linear is a curve chart without smoothing.
                    for (kind, interpolation) in [
                        ("linear", InterpolationType::Linear),
                        ("spline", InterpolationType::CubicSpline),
                        ("catmull-rom", InterpolationType::CatmullRom),
                    ] {
                        let mut b = CurveChart::<Rgb565>::builder()
                            .line_color(Rgb565::YELLOW)
                            .line_width(width)
                            .margins(m)
                            .interpolation_type(interpolation);
                        if fill {
                            b = b.fill_area(Rgb565::BLUE);
                        }
                        if ranged {
                            b = b.with_x_axis(x_axis()).with_y_axis(y_axis());
                        }
                        let name = format!("{kind},{shape},w{width},fill={fill},{margin}");
                        match b.build() {
                            Ok(chart) => frames(&name, data, &chart, &mut totals),
                            Err(e) => println!("FRAME {name} - 0 {e:?}"),
                        }
                    }
                }
            }
        }
    }
    println!("CALLS {} {}", totals.iter_pixels, totals.fills);
}
