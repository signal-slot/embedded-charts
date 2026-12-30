//! What a curve chart promises on its draw paths, in places where a mutation
//! run found that no other test noticed a changed `src/chart/curve.rs`.
//!
//! A plain curve (no axes, grid, area fill or markers) is drawn by its own
//! copy of the drawing code, through a target that forwards every call. The
//! expected results follow from the documentation or from a `LineChart` over
//! the interpolated points, so they hold for every math backend.
#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use std::collections::BTreeMap;

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        CurveChart, LineChart, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::ChartError,
    math::interpolation::CurveInterpolator,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const BACKGROUND: Rgb565 = Rgb565::new(0, 0, 8);
const SIZE: Size = Size::new(120, 90);

/// The largest coordinate a viewport may reach to still be drawn.
const LIMIT: i32 = 1 << 20;

/// One call made to the target.
#[derive(Debug, PartialEq)]
enum Call {
    Pixels(Vec<(Point, Rgb565)>),
    Contiguous(Rectangle, Vec<Rgb565>),
    Solid(Rectangle, Rgb565),
}

/// Records the calls as they arrive.
#[derive(Default)]
struct Log(Vec<Call>);

impl Dimensions for Log {
    fn bounding_box(&self) -> Rectangle {
        // Large enough for viewports at the limits.
        Rectangle::new(
            Point::new(-2 * LIMIT, -2 * LIMIT),
            Size::new(4 * LIMIT as u32, 4 * LIMIT as u32),
        )
    }
}

impl DrawTarget for Log {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let pixels = pixels.into_iter().map(|Pixel(p, c)| (p, c)).collect();
        self.0.push(Call::Pixels(pixels));
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let colors = colors.into_iter().collect();
        self.0.push(Call::Contiguous(*area, colors));
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.0.push(Call::Solid(*area, color));
        Ok(())
    }
}

impl Log {
    /// The picture the calls leave, relative to `origin`.
    fn picture(&self, origin: Point) -> BTreeMap<(i32, i32), u16> {
        let mut picture = BTreeMap::new();
        let mut set = |p: Point, c: Rgb565| {
            let p = p - origin;
            picture.insert((p.x, p.y), c.into_storage());
        };
        for call in &self.0 {
            match call {
                Call::Pixels(pixels) => pixels.iter().for_each(|&(p, c)| set(p, c)),
                Call::Contiguous(area, colors) => {
                    area.points().zip(colors).for_each(|(p, &c)| set(p, c))
                }
                Call::Solid(area, color) => area.points().for_each(|p| set(p, *color)),
            }
        }
        picture
    }
}

/// A target that cannot be drawn to.
struct Broken;

impl OriginDimensions for Broken {
    fn size(&self) -> Size {
        SIZE
    }
}

impl DrawTarget for Broken {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I>(&mut self, _: I) -> Result<(), ()>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        Err(())
    }
}

fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

const ZIGZAG: [(f32, f32); 4] = [(0.0, 0.0), (1.0, 8.0), (2.0, 1.0), (3.0, 6.0)];

/// A plain curve with a background.
fn plain() -> CurveChart<Rgb565> {
    CurveChart::builder()
        .line_color(LINE)
        .background_color(BACKGROUND)
        .build()
        .unwrap()
}

fn draw<T>(chart: &T, data: &StaticDataSeries<Point2D, 256>, top_left: Point) -> Log
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let mut log = Log::default();
    let config = ChartConfig {
        background_color: Some(BACKGROUND),
        ..ChartConfig::default()
    };
    chart
        .draw(data, &config, Rectangle::new(top_left, SIZE), &mut log)
        .unwrap();
    log
}

/// The points a default curve chart draws its line through.
fn interpolated(chart: &CurveChart<Rgb565>) -> StaticDataSeries<Point2D, 256> {
    let points =
        CurveInterpolator::interpolate(series(&ZIGZAG).as_slice(), chart.interpolation_config())
            .unwrap();
    let mut data = StaticDataSeries::new();
    for &point in &points {
        data.push(point).unwrap();
    }
    data
}

/// The viewport reaching to +2^20 on both axes is still a display, as for a
/// line chart.
#[test]
fn viewport_ending_at_the_limit_is_drawn() {
    let corner = Point::new(LIMIT - SIZE.width as i32, LIMIT - SIZE.height as i32);
    let near = draw(&plain(), &series(&ZIGZAG), Point::zero()).picture(Point::zero());
    let far = draw(&plain(), &series(&ZIGZAG), corner).picture(corner);
    assert!(near.values().any(|&c| c == LINE.into_storage()));
    assert_eq!(far, near);
}

/// The same for a viewport starting at -2^20.
#[test]
fn viewport_starting_at_the_limit_is_drawn() {
    let corner = Point::new(-LIMIT, -LIMIT);
    let near = draw(&plain(), &series(&ZIGZAG), Point::zero()).picture(Point::zero());
    let far = draw(&plain(), &series(&ZIGZAG), corner).picture(corner);
    assert!(near.values().any(|&c| c == LINE.into_storage()));
    assert_eq!(far, near);
}

/// A plain curve is placed with the margins passed to `draw`, not those stored
/// in the chart.
#[test]
fn plain_curve_uses_the_passed_margins() {
    let chart: CurveChart<Rgb565> = CurveChart::builder()
        .line_color(LINE)
        .margins(Margins::all(30))
        .build()
        .unwrap();
    let config = ChartConfig {
        margins: Margins::new(3, 5, 7, 11),
        ..ChartConfig::default()
    };
    let viewport = Rectangle::new(Point::zero(), SIZE);
    let mut log = Log::default();
    // A straight line from the lower left to the upper right of the plot area.
    chart
        .draw(
            &series(&[(0.0, 0.0), (1.0, 1.0)]),
            &config,
            viewport,
            &mut log,
        )
        .unwrap();

    let picture = log.picture(Point::zero());
    let xs = picture.keys().map(|&(x, _)| x);
    let ys = picture.keys().map(|&(_, y)| y);
    let plot = config.margins.apply_to(viewport);
    let end = plot.bottom_right().unwrap();
    assert_eq!(
        (xs.clone().min(), xs.max(), ys.clone().min(), ys.max()),
        (
            Some(plot.top_left.x),
            Some(end.x),
            Some(plot.top_left.y),
            Some(end.y)
        )
    );
}

/// The background of a plain curve reaches the display as the fill a line
/// chart makes, not as single pixels or a stream of colours.
#[test]
fn plain_curve_passes_solid_fills_on() {
    let curve = plain();
    let line: LineChart<Rgb565> = LineChart::builder().line_color(LINE).build().unwrap();

    let expected = draw(&line, &interpolated(&curve), Point::zero());
    assert_eq!(
        expected.0.first(),
        Some(&Call::Solid(
            Rectangle::new(Point::zero(), SIZE),
            BACKGROUND
        ))
    );
    assert_eq!(draw(&curve, &series(&ZIGZAG), Point::zero()).0, expected.0);
}

/// The anti-aliased runs of a plain curve reach the display as the calls a
/// line chart makes.
#[cfg(feature = "anti-aliasing")]
#[test]
fn plain_anti_aliased_curve_passes_contiguous_fills_on() {
    use embedded_charts::render::aa::AntiAlias;

    let mut curve = plain();
    let mut style = curve.style().clone();
    style.line_width = 3;
    style.anti_alias = Some(AntiAlias::over(BACKGROUND));
    curve.set_style(style);
    let line: LineChart<Rgb565> = LineChart::builder()
        .line_color(LINE)
        .line_width(3)
        .anti_alias(BACKGROUND)
        .build()
        .unwrap();

    let expected = draw(&line, &interpolated(&curve), Point::zero());
    assert!(expected
        .0
        .iter()
        .any(|call| matches!(call, Call::Contiguous(..))));
    assert_eq!(draw(&curve, &series(&ZIGZAG), Point::zero()).0, expected.0);
}

fn draw_broken(chart: &CurveChart<Rgb565>) -> Result<(), ChartError> {
    chart.draw(
        &series(&ZIGZAG),
        chart.config(),
        Rectangle::new(Point::zero(), SIZE),
        &mut Broken,
    )
}

#[test]
fn plain_curve_reports_a_failing_target() {
    let chart: CurveChart<Rgb565> = CurveChart::new();
    assert_eq!(draw_broken(&chart), Err(ChartError::RenderingError));
}

#[test]
fn curve_with_markers_reports_a_failing_target() {
    let chart: CurveChart<Rgb565> = CurveChart::builder()
        .with_markers(MarkerStyle::default())
        .build()
        .unwrap();
    assert_eq!(draw_broken(&chart), Err(ChartError::RenderingError));
}
