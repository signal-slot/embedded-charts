//! `PanelTarget` writes the pixel runs of charts in dashboard panels as solid
//! fills: no pixel reaches the display through `draw_iter`, and the frame is
//! the same as when the chart is drawn to the display directly.

use embedded_charts::dashboard::PanelTarget;
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PointsIter, Rectangle},
};

const W: u32 = 320;
const H: u32 = 240;

/// Records pixels and counts what reaches it.
struct Display {
    pixels: Vec<Rgb565>,
    draw_iter_pixels: usize,
    fill_solid_calls: usize,
    fill_contiguous_calls: usize,
}

impl Display {
    fn new() -> Self {
        Self {
            pixels: vec![Rgb565::BLACK; (W * H) as usize],
            draw_iter_pixels: 0,
            fill_solid_calls: 0,
            fill_contiguous_calls: 0,
        }
    }

    fn set(&mut self, p: Point, color: Rgb565) {
        if self.bounding_box().contains(p) {
            self.pixels[(p.y as u32 * W + p.x as u32) as usize] = color;
        }
    }

    #[cfg(any(
        feature = "line",
        feature = "bar",
        feature = "gauge",
        feature = "heatmap",
        feature = "error-bars"
    ))]
    fn drawn(&self) -> usize {
        self.pixels.iter().filter(|&&c| c != Rgb565::BLACK).count()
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
        for Pixel(p, color) in pixels {
            self.draw_iter_pixels += 1;
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.fill_contiguous_calls += 1;
        for (p, color) in area.points().zip(colors) {
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fill_solid_calls += 1;
        for p in area.points() {
            self.set(p, color);
        }
        Ok(())
    }
}

#[cfg(any(
    feature = "line",
    feature = "bar",
    feature = "gauge",
    feature = "heatmap",
    feature = "error-bars"
))]
/// A chart that can be drawn into a viewport of any target.
trait Panel {
    fn draw<D: DrawTarget<Color = Rgb565>>(&self, viewport: Rectangle, target: &mut D)
    where
        D::Error: core::fmt::Debug;
}

/// Draw `panel` into each panel of a 2x2 dashboard, directly and through a
/// `PanelTarget`, and compare the displays.
#[cfg(any(
    feature = "line",
    feature = "bar",
    feature = "gauge",
    feature = "heatmap",
    feature = "error-bars"
))]
fn check(name: &str, panel: &impl Panel) {
    use embedded_charts::dashboard::{GridPosition, SimpleDashboard};

    let dashboard = SimpleDashboard::new(2, 2, 8);
    let screen = Rectangle::new(Point::zero(), Size::new(W, H));
    let mut direct = Display::new();
    let mut wrapped = Display::new();
    let mut target = PanelTarget::new(&mut wrapped);
    for (row, col) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let viewport = dashboard.get_viewport(GridPosition::new(row, col), screen);
        panel.draw(viewport, &mut direct);
        panel.draw(viewport, &mut target);
    }
    target.finish().unwrap();

    println!(
        "{name}: direct draw_iter pixels={} fills={}; PanelTarget draw_iter pixels={} fills={}",
        direct.draw_iter_pixels,
        direct.fill_solid_calls + direct.fill_contiguous_calls,
        wrapped.draw_iter_pixels,
        wrapped.fill_solid_calls + wrapped.fill_contiguous_calls,
    );
    assert!(direct.drawn() > 0, "{name}: nothing drawn");
    assert_eq!(wrapped.draw_iter_pixels, 0, "{name}: draw_iter pixels");
    let different = direct
        .pixels
        .iter()
        .zip(&wrapped.pixels)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(different, 0, "{name}: pixels differ");
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartBuilder, ChartConfig},
            LineChart,
        },
        data::{point::Point2D, series::StaticDataSeries},
    };

    const FLAT: [f32; 6] = [5.0; 6];
    const VARYING: [f32; 8] = [10.0, 80.0, 35.0, 36.0, 90.0, 5.0, 55.0, 54.0];

    struct Line {
        chart: LineChart<Rgb565>,
        data: StaticDataSeries<Point2D, 256>,
    }

    impl Panel for Line {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, viewport: Rectangle, target: &mut D)
        where
            D::Error: core::fmt::Debug,
        {
            self.chart
                .draw(&self.data, &ChartConfig::default(), viewport, target)
                .unwrap();
        }
    }

    fn line(values: &[f32], width: u32, area: bool) -> Line {
        let mut builder = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::YELLOW)
            .line_width(width);
        if area {
            builder = builder.fill_area(Rgb565::BLUE);
        }
        let mut data = StaticDataSeries::new();
        for (i, &y) in values.iter().enumerate() {
            data.push(Point2D::new(i as f32, y)).unwrap();
        }
        Line {
            chart: builder.build().unwrap(),
            data,
        }
    }

    #[test]
    fn flat_lines() {
        for width in [1, 2, 3] {
            check(
                &format!("flat line, width {width}"),
                &line(&FLAT, width, false),
            );
        }
    }

    #[test]
    fn varying_lines() {
        for width in [1, 2, 3] {
            check(
                &format!("varying line, width {width}"),
                &line(&VARYING, width, false),
            );
        }
    }

    #[test]
    fn area_fills() {
        for width in [1, 3] {
            check(
                &format!("flat area, width {width}"),
                &line(&FLAT, width, true),
            );
            check(
                &format!("varying area, width {width}"),
                &line(&VARYING, width, true),
            );
        }
    }
}

#[cfg(feature = "bar")]
#[test]
fn bar_panels() {
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartBuilder, ChartConfig},
            BarChart,
        },
        data::{point::Point2D, series::StaticDataSeries},
    };

    struct Bars;
    impl Panel for Bars {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, viewport: Rectangle, target: &mut D)
        where
            D::Error: core::fmt::Debug,
        {
            let chart = BarChart::<Rgb565>::builder()
                .colors(&[Rgb565::GREEN])
                .build()
                .unwrap();
            let mut data = StaticDataSeries::<Point2D, 256>::new();
            for (i, y) in [10.0, 25.0, 15.0, 30.0].into_iter().enumerate() {
                data.push(Point2D::new(i as f32, y)).unwrap();
            }
            chart
                .draw(&data, &ChartConfig::default(), viewport, target)
                .unwrap();
        }
    }
    check("bar", &Bars);
}

#[cfg(feature = "gauge")]
#[test]
fn gauge_panels() {
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartConfig},
            GaugeChart,
        },
        data::{point::Point2D, series::StaticDataSeries},
    };

    struct Gauge;
    impl Panel for Gauge {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, viewport: Rectangle, target: &mut D)
        where
            D::Error: core::fmt::Debug,
        {
            let chart = GaugeChart::<Rgb565>::builder()
                .value_range(0.0, 100.0)
                .radius(40)
                .add_threshold_zone(0.0, 60.0, Rgb565::GREEN)
                .add_threshold_zone(60.0, 100.0, Rgb565::RED)
                .build()
                .unwrap();
            let mut data = StaticDataSeries::<Point2D, 1>::new();
            data.push(Point2D::new(0.0, 75.0)).unwrap();
            chart
                .draw(&data, &ChartConfig::default(), viewport, target)
                .unwrap();
        }
    }
    check("gauge", &Gauge);
}

#[cfg(feature = "heatmap")]
#[test]
fn heatmap_panels() {
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    struct Heatmap;
    impl Panel for Heatmap {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, viewport: Rectangle, target: &mut D)
        where
            D::Error: core::fmt::Debug,
        {
            let ramp = ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE, Rgb565::RED]).unwrap();
            let chart = HeatmapChart::<Rgb565, 8>::builder()
                .ramp(ramp)
                .build()
                .unwrap();
            let mut data = HeatmapData::<8, 4>::new();
            for row in 0..4 {
                for col in 0..8 {
                    data.set(col, row, (col * 4 + row) as f32).unwrap();
                }
            }
            chart.draw(&data, viewport, target).unwrap();
        }
    }
    check("heatmap", &Heatmap);
}

#[cfg(feature = "error-bars")]
#[test]
fn error_bar_panels() {
    use embedded_charts::{
        chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue},
        data::point::Point2D,
    };

    struct ErrorBars;
    impl Panel for ErrorBars {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, viewport: Rectangle, target: &mut D)
        where
            D::Error: core::fmt::Debug,
        {
            let renderer = ErrorBarRenderer::<Rgb565>::builder()
                .color(Rgb565::WHITE)
                .build();
            let mut data = ErrorBarData::<8>::new();
            for (i, y) in [10.0, 25.0, 15.0, 30.0].into_iter().enumerate() {
                data.push(ErrorPoint::new(
                    Point2D::new(i as f32, y),
                    ErrorValue::symmetric(3.0),
                ))
                .unwrap();
            }
            renderer.draw(&data, viewport, target).unwrap();
        }
    }
    check("error bars", &ErrorBars);
}

/// Fails every write and names the method that failed.
struct Broken;

impl OriginDimensions for Broken {
    fn size(&self) -> Size {
        Size::new(8, 8)
    }
}

impl DrawTarget for Broken {
    type Color = Rgb565;
    type Error = &'static str;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        Err("draw_iter")
    }

    fn fill_contiguous<I>(&mut self, _: &Rectangle, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        Err("fill_contiguous")
    }

    fn fill_solid(&mut self, _: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        Err("fill_solid")
    }

    fn clear(&mut self, _: Rgb565) -> Result<(), Self::Error> {
        Err("clear")
    }
}

#[test]
fn display_errors_are_passed_on() {
    let pixel = |x| Pixel(Point::new(x, 0), Rgb565::RED);
    let area = Rectangle::new(Point::zero(), Size::new(2, 2));
    let mut display = Broken;

    // A pending run has not reached the display yet; `finish` writes it.
    let mut target = PanelTarget::new(&mut display);
    assert_eq!(target.draw_iter([pixel(0), pixel(1)]), Ok(()));
    assert_eq!(target.finish(), Err("fill_solid"));

    // A pixel that ends the run writes it.
    let mut target = PanelTarget::new(&mut display);
    assert_eq!(target.draw_iter([pixel(0), pixel(5)]), Err("fill_solid"));
    drop(target);

    // Without a pending run, the other calls return their own errors.
    let mut target = PanelTarget::new(&mut display);
    assert_eq!(target.fill_solid(&area, Rgb565::RED), Err("fill_solid"));
    assert_eq!(
        target.fill_contiguous(&area, [Rgb565::RED; 4]),
        Err("fill_contiguous")
    );
    assert_eq!(target.clear(Rgb565::RED), Err("clear"));
    assert_eq!(target.finish(), Ok(()));
}

#[test]
fn keeps_the_bounding_box_and_drop_writes_the_last_run() {
    let mut display = Display::new();
    {
        let mut target = PanelTarget::new(&mut display);
        assert_eq!(
            target.bounding_box(),
            Rectangle::new(Point::zero(), Size::new(W, H))
        );
        target
            .draw_iter([Pixel(Point::new(3, 2), Rgb565::RED)])
            .unwrap();
    }
    assert_eq!(display.fill_solid_calls, 1);
    assert_eq!(display.pixels[(2 * W + 3) as usize], Rgb565::RED);
}
