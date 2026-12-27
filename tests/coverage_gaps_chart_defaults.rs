//! `Default` of the box plot and error bar types: the same value as their
//! `new`/`builder` constructors give.

#![cfg(all(feature = "box-plot", feature = "error-bars"))]

use embedded_charts::chart::{
    BoxPlotChart, BoxPlotChartBuilder, BoxPlotData, BoxPlotStats, ErrorBarData, ErrorBarRenderer,
    ErrorBarRendererBuilder, ErrorPoint, ErrorValue,
};
use embedded_charts::data::Point2D;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Records the drawn pixels of a 64 x 64 display.
struct Screen(Vec<Option<Rgb565>>);

impl Screen {
    fn new() -> Self {
        Self(vec![None; 64 * 64])
    }
}

impl OriginDimensions for Screen {
    fn size(&self) -> Size {
        Size::new(64, 64)
    }
}

impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if (0..64).contains(&p.x) && (0..64).contains(&p.y) {
                self.0[(p.y * 64 + p.x) as usize] = Some(c);
            }
        }
        Ok(())
    }
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(64, 64))
}

#[test]
fn box_plot_defaults_draw_what_the_builder_draws() {
    let mut data = BoxPlotData::<2>::new();
    data.push(BoxPlotStats::from_samples(&mut [1.0, 2.0, 3.0, 4.0, 9.0]).unwrap())
        .unwrap();
    let draw = |chart: BoxPlotChart<Rgb565>| {
        let mut screen = Screen::new();
        chart.draw(&data, viewport(), &mut screen).unwrap();
        screen.0
    };
    let built = draw(BoxPlotChart::<Rgb565>::builder().build().unwrap());
    assert!(built.iter().any(Option::is_some));
    assert_eq!(draw(BoxPlotChart::default()), built);
    assert_eq!(draw(BoxPlotChartBuilder::default().build().unwrap()), built);
}

fn point(x: f32, y: f32, error: f32) -> ErrorPoint {
    ErrorPoint::new(Point2D::new(x, y), ErrorValue::symmetric(error))
}

#[test]
fn error_bar_defaults_draw_what_the_builder_draws() {
    let mut data = ErrorBarData::<2>::default();
    assert!(data.is_empty());
    assert_eq!(data.len(), 0);
    data.push(point(0.0, 5.0, 2.0)).unwrap();
    data.push(point(1.0, 8.0, 1.0)).unwrap();
    let draw = |renderer: ErrorBarRenderer<Rgb565>| {
        let mut screen = Screen::new();
        renderer.draw(&data, viewport(), &mut screen).unwrap();
        screen.0
    };
    let built = draw(ErrorBarRenderer::<Rgb565>::builder().build());
    assert!(built.iter().any(Option::is_some));
    assert_eq!(draw(ErrorBarRenderer::default()), built);
    assert_eq!(draw(ErrorBarRendererBuilder::default().build()), built);
}
