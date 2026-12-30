//! Draw-call counts of grids, axes and a line chart with axes, grid and legend.
//!
//! Records the number of `draw_iter`, `fill_contiguous` and `fill_solid` calls
//! (and the pixels they carry) so later changes that draw solid, axis-aligned
//! lines as fills show up as lower counts. The numbers are printed with
//! `--nocapture`; the assertions are upper bounds with a small margin.
//!
//! Grid scenarios hold for every math backend. The axis and chart scenarios
//! need the floating-point backend (the tick step overflows under the
//! fixed-point and cordic backends).

#![allow(dead_code, unused_imports)]

use embedded_charts::grid::{GridSpacing, GridStyle, GridSystem};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Counts calls; draws nothing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

impl Counts {
    fn total_calls(&self) -> usize {
        self.draw_iter_calls + self.fill_contiguous_calls + self.fill_solid_calls
    }
}

struct CountingTarget<C> {
    size: Size,
    counts: Counts,
    _c: core::marker::PhantomData<C>,
}

impl<C> CountingTarget<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            size: Size::new(w, h),
            counts: Counts::default(),
            _c: core::marker::PhantomData,
        }
    }
}

impl<C> OriginDimensions for CountingTarget<C> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<C: PixelColor> DrawTarget for CountingTarget<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        self.counts.draw_iter_calls += 1;
        self.counts.draw_iter_pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_contiguous_calls += 1;
        self.counts.fill_contiguous_pixels += colors
            .into_iter()
            .count()
            .min((area.size.width * area.size.height) as usize);
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

fn report(name: &str, c: &Counts) {
    eprintln!(
        "{name}: total_calls={} draw_iter(calls={}, pixels={}) fill_contiguous(calls={}, pixels={}) fill_solid(calls={}, pixels={})",
        c.total_calls(),
        c.draw_iter_calls,
        c.draw_iter_pixels,
        c.fill_contiguous_calls,
        c.fill_contiguous_pixels,
        c.fill_solid_calls,
        c.fill_solid_pixels,
    );
}

fn full(w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(w, h))
}

/// Asserts `calls <= max_calls` and `draw_iter pixels <= max_px`.
fn check(name: &str, c: &Counts, max_calls: usize, max_px: usize) {
    report(name, c);
    assert!(
        c.total_calls() <= max_calls,
        "{name}: {} calls > {max_calls}",
        c.total_calls()
    );
    assert!(
        c.draw_iter_pixels <= max_px,
        "{name}: {} draw_iter pixels > {max_px}",
        c.draw_iter_pixels
    );
}

fn grid_counts(width: u32, minor: bool) -> Counts {
    use embedded_charts::grid::{types::LinearGrid, GridContainer};
    let mk = || {
        let mut style = GridStyle::<Rgb565>::new();
        style.major.line.line_style.width = width;
        style.minor.line.line_style.width = width;
        style.minor.enabled = minor;
        style.visibility.minor = minor;
        style
    };
    let mut grid = GridSystem::<Rgb565>::new();
    grid.set_horizontal_grid(GridContainer::Linear(
        LinearGrid::horizontal(GridSpacing::Pixels(24)).with_style(mk()),
    ));
    grid.set_vertical_grid(GridContainer::Linear(
        LinearGrid::vertical(GridSpacing::Pixels(32)).with_style(mk()),
    ));
    let mut t = CountingTarget::<Rgb565>::new(128, 96);
    grid.draw(full(128, 96), &mut t).unwrap();
    t.counts
}

#[test]
fn grid_draw_calls() {
    for (name, w, minor, calls, px) in [
        ("grid major w1 128x96", 1, false, 6, 0),
        ("grid major w3 128x96", 3, false, 6, 0),
        // The minor grid is not drawn by `LinearGrid` today: same counts.
        ("grid major+minor w1 128x96", 1, true, 6, 0),
        ("grid major+minor w3 128x96", 3, true, 6, 0),
    ] {
        let c = grid_counts(w, minor);
        check(name, &c, calls, px);
    }
}

#[cfg(feature = "floating-point")]
#[test]
fn axes_draw_calls() {
    use embedded_charts::axes::{linear::LinearAxis, traits::Axis, AxisOrientation, AxisPosition};
    let bottom = LinearAxis::<f32, Rgb565>::new(
        0.0,
        32.0,
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    )
    .show_labels(false);
    let left =
        LinearAxis::<f32, Rgb565>::new(0.0, 40.0, AxisOrientation::Vertical, AxisPosition::Left)
            .show_labels(false);
    let mut t = CountingTarget::<Rgb565>::new(128, 96);
    bottom.draw(full(128, 96), &mut t).unwrap();
    left.draw(full(128, 96), &mut t).unwrap();
    check("axes bottom+left ticks, no labels 128x96", &t.counts, 12, 0);
}

#[cfg(all(feature = "floating-point", feature = "line"))]
#[test]
fn line_axes_grid_legend_draw_calls() {
    use embedded_charts::{
        axes::{linear::LinearAxis, AxisOrientation, AxisPosition},
        chart::{
            traits::{Chart, ChartBuilder, ChartConfig},
            LineChart,
        },
        data::{point::Point2D, series::StaticDataSeries},
        legend::{LegendBuilder, LegendRenderer, StandardLegendBuilder, StandardLegendRenderer},
    };
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for i in 0..32 {
        data.push(Point2D::new(i as f32, 20.0 + (i as f32 * 0.4).sin() * 15.0))
            .unwrap();
    }
    let chart = LineChart::<Rgb565>::builder()
        .line_color(Rgb565::YELLOW)
        .with_x_axis(LinearAxis::new(
            0.0,
            32.0,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        ))
        .with_y_axis(LinearAxis::new(
            0.0,
            40.0,
            AxisOrientation::Vertical,
            AxisPosition::Left,
        ))
        .with_grid(
            GridSystem::<Rgb565>::builder()
                .horizontal_linear(GridSpacing::Pixels(24))
                .vertical_linear(GridSpacing::Pixels(32))
                .build(),
        )
        .build()
        .unwrap();
    let legend = StandardLegendBuilder::<Rgb565>::new()
        .add_line_entry("Temp", Rgb565::RED)
        .unwrap()
        .add_bar_entry("Load", Rgb565::GREEN)
        .unwrap()
        .build()
        .unwrap();
    let mut t = CountingTarget::<Rgb565>::new(128, 96);
    chart
        .draw(&data, &ChartConfig::default(), full(128, 96), &mut t)
        .unwrap();
    report("  (line+axes+grid without legend)", &t.counts);
    StandardLegendRenderer::<Rgb565>::new()
        .render(
            &legend,
            Rectangle::new(Point::new(70, 6), Size::new(54, 30)),
            &mut t,
        )
        .unwrap();
    // Measured: 171 calls and 260 draw_iter pixels, all of the line; labels
    // are fills.
    check("line+axes+grid+legend 128x96 Rgb565", &t.counts, 175, 265);
}
