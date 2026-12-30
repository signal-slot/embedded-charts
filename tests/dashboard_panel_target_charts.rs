//! `PanelTarget` in dashboard panels with curve, scatter and stacked line
//! charts: the frame is the same as when the chart is drawn to the display
//! directly, and no axis-aligned pixel run of the chart reaches the display
//! through `draw_iter`. Run with `--nocapture` for the counts.
//!
//! A *run* is two or more pixels of one colour that follow each other in one
//! `draw_iter` call, each the row or column neighbour of the one before. Only
//! runs are rejected. A display may still get single pixels through
//! `draw_iter`: 45 degree strokes (and so X markers), isolated pixels and text
//! glyph dots have no such neighbour to share an address window with, so
//! filling them would save nothing, and a wrapper is free to leave them there.
//! The flatter and steeper parts of a sloped line are runs, so they count.
//!
//! No counts are pinned: they differ with the math backend.

#![cfg(any(
    feature = "line",
    feature = "scatter",
    feature = "stacked-bars",
    feature = "stacked-lines"
))]

use embedded_charts::dashboard::{GridPosition, PanelTarget, SimpleDashboard};
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PointsIter, Rectangle},
};

const W: u32 = 320;
const H: u32 = 240;

/// Records the frame, each `draw_iter` call and the number of fills.
struct Display {
    frame: Vec<Rgb565>,
    draw_iter: Vec<Vec<Pixel<Rgb565>>>,
    fill_solid: usize,
    fill_contiguous: usize,
    clears: usize,
}

impl Display {
    fn new() -> Self {
        Self {
            frame: vec![Rgb565::BLACK; (W * H) as usize],
            draw_iter: Vec::new(),
            fill_solid: 0,
            fill_contiguous: 0,
            clears: 0,
        }
    }

    fn set(&mut self, p: Point, color: Rgb565) {
        if self.bounding_box().contains(p) {
            self.frame[(p.y as u32 * W + p.x as u32) as usize] = color;
        }
    }

    fn draw_iter_pixels(&self) -> usize {
        self.draw_iter.iter().map(Vec::len).sum()
    }

    fn calls(&self) -> usize {
        self.draw_iter.len() + self.fill_solid + self.fill_contiguous + self.clears
    }

    /// Address windows set up: one per call, and one more per `draw_iter` pixel.
    fn transactions(&self) -> usize {
        self.calls() + self.draw_iter_pixels()
    }

    /// Pairs of pixels that belong to a run, over all `draw_iter` calls.
    fn run_pairs(&self) -> Vec<(Point, Point)> {
        self.draw_iter
            .iter()
            .flat_map(|call| call.windows(2))
            .filter(|pair| {
                let step = pair[1].0 - pair[0].0;
                pair[0].1 == pair[1].1 && step.x.abs() + step.y.abs() == 1
            })
            .map(|pair| (pair[0].0, pair[1].0))
            .collect()
    }
}

impl OriginDimensions for Display {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let call: Vec<_> = pixels.into_iter().collect();
        for &Pixel(p, color) in &call {
            self.set(p, color);
        }
        self.draw_iter.push(call);
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.fill_contiguous += 1;
        for (p, color) in area.points().zip(colors) {
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fill_solid += 1;
        for p in area.intersection(&self.bounding_box()).points() {
            self.set(p, color);
        }
        Ok(())
    }

    fn clear(&mut self, color: Rgb565) -> Result<(), Self::Error> {
        self.clears += 1;
        self.frame.fill(color);
        Ok(())
    }
}

/// The lower right panel of a 2x2 dashboard, so both offsets are non-zero.
fn panel() -> Rectangle {
    SimpleDashboard::new(2, 2, 8).get_viewport(
        GridPosition::new(1, 1),
        Rectangle::new(Point::zero(), Size::new(W, H)),
    )
}

/// Draw one case into a panel, directly and through a `PanelTarget`, print the
/// counts and compare.
///
/// The two targets have different types, which one closure cannot take, so
/// each caller passes the same draw call twice.
fn compare(
    name: &str,
    draw_direct: impl FnOnce(Rectangle, &mut Display),
    draw_wrapped: impl FnOnce(Rectangle, &mut PanelTarget<'_, Display>),
) {
    let mut direct = Display::new();
    draw_direct(panel(), &mut direct);

    let mut wrapped = Display::new();
    let mut target = PanelTarget::new(&mut wrapped);
    draw_wrapped(panel(), &mut target);
    target.finish().unwrap();

    println!(
        "{name} | {} {} {} {} | {} {} {} {}",
        direct.calls(),
        direct.draw_iter_pixels(),
        direct.fill_solid,
        direct.transactions(),
        wrapped.calls(),
        wrapped.draw_iter_pixels(),
        wrapped.fill_solid,
        wrapped.transactions(),
    );

    // Without runs to remove, the case would not test anything.
    assert!(
        !direct.run_pairs().is_empty(),
        "{name}: the chart sends no run through draw_iter"
    );
    let different: Vec<_> = (0..direct.frame.len())
        .filter(|&i| direct.frame[i] != wrapped.frame[i])
        .map(|i| {
            (
                i as u32 % W,
                i as u32 / W,
                direct.frame[i],
                wrapped.frame[i],
            )
        })
        .collect();
    assert!(
        different.is_empty(),
        "{name}: {} pixels differ (x, y, direct, wrapped), first {:?}",
        different.len(),
        different.first()
    );
    let left = wrapped.run_pairs();
    assert!(
        left.is_empty(),
        "{name}: {} run pixel pairs still go through draw_iter, first {:?}",
        left.len(),
        left.first()
    );
}

const HEADER: &str = "case | direct: calls draw_iter_px fill_solid transactions \
                      | PanelTarget: calls draw_iter_px fill_solid transactions";

#[test]
fn run_detector() {
    let pixel = |x, y| Pixel(Point::new(x, y), Rgb565::RED);
    let mut display = Display::new();
    // Isolated pixels, a 45 degree stroke, neighbours of two colours, and
    // neighbours in two different calls are all allowed.
    display
        .draw_iter([pixel(0, 0), pixel(5, 0), pixel(6, 1), pixel(7, 2)])
        .unwrap();
    display
        .draw_iter([pixel(20, 0), Pixel(Point::new(21, 0), Rgb565::BLUE)])
        .unwrap();
    display.draw_iter([pixel(30, 0)]).unwrap();
    display.draw_iter([pixel(31, 0)]).unwrap();
    assert!(display.run_pairs().is_empty());

    // A row and a column run, in either direction.
    display.draw_iter([pixel(1, 9), pixel(0, 9)]).unwrap();
    display.draw_iter([pixel(9, 1), pixel(9, 2)]).unwrap();
    assert_eq!(display.run_pairs().len(), 2);
}

/// Data for the charts that take `(x, y)` points.
#[cfg(any(feature = "line", feature = "scatter"))]
mod xy {
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};

    pub const SHAPES: [(&str, &[(f32, f32)]); 3] = [
        (
            "flat",
            &[(0.0, 5.0), (1.0, 5.0), (2.0, 5.0), (3.0, 5.0), (4.0, 5.0)],
        ),
        // A repeated x gives the vertical risers.
        (
            "step",
            &[
                (0.0, 10.0),
                (1.0, 10.0),
                (1.0, 40.0),
                (2.0, 40.0),
                (2.0, 20.0),
                (3.0, 20.0),
            ],
        ),
        ("vertical", &[(3.0, 0.0), (3.0, 10.0), (3.0, 40.0)]),
    ];

    pub fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
        let mut series = StaticDataSeries::new();
        for &(x, y) in points {
            series.push(Point2D::new(x, y)).unwrap();
        }
        series
    }
}

#[cfg(feature = "line")]
#[test]
fn curve_panels() {
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartConfig},
            CurveChart,
        },
        math::interpolation::InterpolationType,
    };

    println!("{HEADER}");
    for (shape, points) in xy::SHAPES {
        for (kind, interpolation) in [
            ("spline", InterpolationType::CubicSpline),
            ("linear", InterpolationType::Linear),
        ] {
            for width in [1, 2] {
                let chart = CurveChart::<Rgb565>::builder()
                    .line_color(Rgb565::YELLOW)
                    .line_width(width)
                    .fill_area(Rgb565::BLUE)
                    .interpolation_type(interpolation)
                    .build()
                    .unwrap();
                let data = xy::series(points);
                let config = ChartConfig::default();
                compare(
                    &format!("curve {kind} {shape}, width {width}"),
                    |viewport, target| chart.draw(&data, &config, viewport, target).unwrap(),
                    |viewport, target| chart.draw(&data, &config, viewport, target).unwrap(),
                );
            }
        }
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartConfig},
        ConnectionStyle, LinePattern, PointShape, ScatterChart,
    };

    fn case(name: &str, chart: &ScatterChart<Rgb565>, points: &[(f32, f32)]) {
        let data = xy::series(points);
        let config = ChartConfig::default();
        compare(
            name,
            |viewport, target| chart.draw(&data, &config, viewport, target).unwrap(),
            |viewport, target| chart.draw(&data, &config, viewport, target).unwrap(),
        );
    }

    #[test]
    fn cross_markers() {
        println!("{HEADER}");
        for (shape, points) in xy::SHAPES {
            for size in [6, 12] {
                let chart = ScatterChart::<Rgb565>::builder()
                    .point_shape(PointShape::Cross)
                    .point_size(size)
                    .point_color(Rgb565::YELLOW)
                    .build()
                    .unwrap();
                case(
                    &format!("scatter Cross {shape}, size {size}"),
                    &chart,
                    points,
                );
            }
        }
    }

    fn connections(pattern: LinePattern) {
        println!("{HEADER}");
        for (shape, points) in xy::SHAPES {
            for width in [1, 2] {
                let chart = ScatterChart::<Rgb565>::builder()
                    .point_color(Rgb565::YELLOW)
                    .with_connections(ConnectionStyle {
                        color: Rgb565::GREEN,
                        width,
                        pattern,
                    })
                    .build()
                    .unwrap();
                case(
                    &format!("scatter {pattern:?} connections {shape}, width {width}"),
                    &chart,
                    points,
                );
            }
        }
    }

    #[test]
    fn solid_connections() {
        connections(LinePattern::Solid);
    }

    #[test]
    fn dashed_connections() {
        connections(LinePattern::Dashed);
    }

    #[test]
    fn dotted_connections() {
        connections(LinePattern::Dotted);
    }
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
#[test]
fn stacked_line_panels() {
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartConfig},
            AnimatedStackedLineChart, StackedData,
        },
        data::{point::Point2D, series::StaticDataSeries},
    };

    // Stacked lines place points evenly by index and ignore x. A segment is
    // vertical only when two neighbouring points share a column, so the
    // vertical case has more points than the panel has columns and jumps
    // between the points 127 and 128, which do.
    let flat = [20.0; 6];
    let step = [10.0, 10.0, 10.0, 30.0, 30.0, 30.0];
    let vertical: Vec<f32> = (0..256)
        .map(|i| if i < 128 { 10.0 } else { 30.0 })
        .collect();
    let shapes: [(&str, &[f32]); 3] = [("flat", &flat), ("step", &step), ("vertical", &vertical)];

    println!("{HEADER}");
    for (shape, values) in shapes {
        for width in [1, 2] {
            let mut data = StackedData::<Point2D, 256>::new();
            for (label, color) in [("a", Rgb565::GREEN), ("b", Rgb565::RED)] {
                let mut layer = StaticDataSeries::new();
                for (i, &y) in values.iter().enumerate() {
                    layer.push(Point2D::new(i as f32, y)).unwrap();
                }
                data.add_layer(layer, label, color).unwrap();
            }
            let mut chart = AnimatedStackedLineChart::<Rgb565>::new();
            chart.set_line_width(width);
            let config = ChartConfig::default();
            compare(
                &format!("stacked lines {shape}, width {width}"),
                |viewport, target| chart.draw(&data, &config, viewport, target).unwrap(),
                |viewport, target| chart.draw(&data, &config, viewport, target).unwrap(),
            );
        }
    }
}
