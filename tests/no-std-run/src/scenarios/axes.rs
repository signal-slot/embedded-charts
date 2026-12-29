//! Axis, grid and legend scenarios.
//!
//! The library draws tick labels, and by default legend text, in black, which
//! would leave no trace in a black frame. Those scenarios draw through
//! [`ShowBlack`], which turns black into [`TEXT`], so the label pixels are part
//! of the checksum and of the lit count.

use crate::{DataSum, FrameBuffer, Scenario};
use core::hint::black_box;
use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, LinearAxis, LinearTickGenerator, TickGenerator,
};
use embedded_charts::grid::{
    GridContainer, GridOrientation, GridSpacing, GridStyle, GridSystem, LinearGrid,
};
use embedded_charts::legend::{
    LegendBuilder, LegendOrientation, LegendRenderer, StandardLegendBuilder, StandardLegendRenderer,
};
use embedded_charts::prelude::*;
use embedded_charts::style::LinePattern;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Dimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
    Pixel,
};

/// The scenarios of this family.
pub static SCENARIOS: &[Scenario] = &[
    Scenario::draw("axes_line_chart", axes_line_chart),
    Scenario::draw("axes_fraction_labels", axes_fraction_labels),
    Scenario::draw("axes_negative_range", axes_negative_range),
    Scenario::draw("grid_solid", grid_solid),
    Scenario::draw("grid_dashed", grid_dashed),
    Scenario::draw("grid_dotted", grid_dotted),
    Scenario::draw("legend_vertical", legend_vertical),
    Scenario::draw("legend_horizontal", legend_horizontal),
    Scenario::draw("legend_right_of_chart", legend_right_of_chart),
    Scenario::draw("legend_below_chart", legend_below_chart),
    Scenario::data("axis_ticks_and_labels", axis_ticks_and_labels),
];

/// What black turns into.
const TEXT: Rgb565 = Rgb565::YELLOW;

/// A frame on which black drawing shows.
struct ShowBlack<'a>(&'a mut FrameBuffer);

impl Dimensions for ShowBlack<'_> {
    fn bounding_box(&self) -> Rectangle {
        self.0.bounding_box()
    }
}

impl DrawTarget for ShowBlack<'_> {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0.draw_iter(
            pixels
                .into_iter()
                .map(|Pixel(p, c)| Pixel(p, if c == Rgb565::BLACK { TEXT } else { c })),
        )
    }
}

/// Y values as fractions of the y range, at evenly spaced x.
const SHAPE: [f32; 6] = [0.1, 0.6, 0.35, 0.9, 0.5, 0.75];

/// A line chart of [`SHAPE`] stretched over the given ranges, in `area`, with
/// the given axes and grid.
fn line_chart(
    target: &mut ShowBlack<'_>,
    area: Rectangle,
    x: (f32, f32),
    y: (f32, f32),
    axes: bool,
    grid: Option<GridSystem<Rgb565>>,
) -> bool {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    let step = (x.1 - x.0) / (SHAPE.len() - 1) as f32;
    let mut at = x.0;
    for f in black_box(SHAPE) {
        if data.push(Point2D::new(at, y.0 + f * (y.1 - y.0))).is_err() {
            return false;
        }
        at += step;
    }
    let mut builder = LineChart::builder().line_color(Rgb565::GREEN);
    if axes {
        builder = builder
            .with_x_axis(LinearAxis::new(
                x.0,
                x.1,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ))
            .with_y_axis(LinearAxis::new(
                y.0,
                y.1,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            ));
    }
    if let Some(grid) = grid {
        builder = builder.with_grid(grid);
    }
    let Ok(chart) = builder.build() else {
        return false;
    };
    chart.draw(&data, chart.config(), area, target).is_ok()
}

/// A line chart with both axes over the whole frame.
fn axes_chart(fb: &mut FrameBuffer, x: (f32, f32), y: (f32, f32)) -> bool {
    let area = black_box(fb.bounding_box());
    line_chart(
        &mut ShowBlack(fb),
        area,
        black_box(x),
        black_box(y),
        true,
        None,
    )
}

#[inline(never)]
fn axes_line_chart(fb: &mut FrameBuffer) -> bool {
    axes_chart(fb, (0.0, 10.0), (0.0, 100.0))
}

/// Ranges that call for tick steps below one. The library takes 1, 2 or 5 as
/// the step there, so this draws one x label and no y tick.
#[inline(never)]
fn axes_fraction_labels(fb: &mut FrameBuffer) -> bool {
    axes_chart(fb, (0.0, 1.0), (0.5, 2.5))
}

#[inline(never)]
fn axes_negative_range(fb: &mut FrameBuffer) -> bool {
    axes_chart(fb, (-5.0, 5.0), (-75.0, 50.0))
}

/// A line chart over horizontal and vertical grid lines of one pattern.
fn grid_chart(fb: &mut FrameBuffer, pattern: LinePattern) -> bool {
    let mut style = GridStyle::<Rgb565>::default();
    style.major.line.line_style.pattern = black_box(pattern);
    let mut grid = GridSystem::new();
    grid.set_horizontal_grid(GridContainer::Linear(
        LinearGrid::new(
            GridOrientation::Horizontal,
            GridSpacing::Pixels(black_box(11)),
        )
        .with_style(style.clone()),
    ));
    grid.set_vertical_grid(GridContainer::Linear(
        LinearGrid::new(
            GridOrientation::Vertical,
            GridSpacing::Pixels(black_box(18)),
        )
        .with_style(style),
    ));
    let area = black_box(fb.bounding_box());
    line_chart(
        &mut ShowBlack(fb),
        area,
        black_box((0.0, 5.0)),
        black_box((0.0, 10.0)),
        false,
        Some(grid),
    )
}

#[inline(never)]
fn grid_solid(fb: &mut FrameBuffer) -> bool {
    grid_chart(fb, LinePattern::Solid)
}

#[inline(never)]
fn grid_dashed(fb: &mut FrameBuffer) -> bool {
    grid_chart(fb, LinePattern::Dashed)
}

#[inline(never)]
fn grid_dotted(fb: &mut FrameBuffer) -> bool {
    grid_chart(fb, LinePattern::Dotted)
}

/// A compact legend with a line, a bar and a pie entry, drawn into `area`.
fn legend(target: &mut ShowBlack<'_>, area: Rectangle, orientation: LegendOrientation) -> bool {
    let builder = StandardLegendBuilder::<Rgb565>::new()
        .orientation(black_box(orientation))
        .compact_style()
        .add_line_entry(black_box("A"), Rgb565::GREEN)
        .and_then(|b| b.add_bar_entry(black_box("B"), Rgb565::RED))
        .and_then(|b| b.add_pie_entry(black_box("C"), Rgb565::BLUE));
    let Ok(Ok(legend)) = builder.map(LegendBuilder::build) else {
        return false;
    };
    StandardLegendRenderer::new()
        .render(&legend, black_box(area), target)
        .is_ok()
}

#[inline(never)]
fn legend_vertical(fb: &mut FrameBuffer) -> bool {
    let area = fb.bounding_box();
    legend(&mut ShowBlack(fb), area, LegendOrientation::Vertical)
}

#[inline(never)]
fn legend_horizontal(fb: &mut FrameBuffer) -> bool {
    let area = fb.bounding_box();
    legend(&mut ShowBlack(fb), area, LegendOrientation::Horizontal)
}

/// A line chart with axes on the left, a vertical legend on the right.
#[inline(never)]
fn legend_right_of_chart(fb: &mut FrameBuffer) -> bool {
    let mut target = ShowBlack(fb);
    let chart = Rectangle::new(Point::zero(), Size::new(80, 64));
    let side = Rectangle::new(Point::new(80, 0), Size::new(48, 64));
    line_chart(
        &mut target,
        black_box(chart),
        black_box((0.0, 5.0)),
        black_box((0.0, 10.0)),
        true,
        None,
    ) && legend(&mut target, side, LegendOrientation::Vertical)
}

/// A line chart with axes above, a horizontal legend below.
#[inline(never)]
fn legend_below_chart(fb: &mut FrameBuffer) -> bool {
    let mut target = ShowBlack(fb);
    let chart = Rectangle::new(Point::zero(), Size::new(128, 42));
    let below = Rectangle::new(Point::new(0, 42), Size::new(128, 22));
    line_chart(
        &mut target,
        black_box(chart),
        black_box((0.0, 5.0)),
        black_box((0.0, 10.0)),
        true,
        None,
    ) && legend(&mut target, below, LegendOrientation::Horizontal)
}

/// Ranges of [`axis_ticks_and_labels`]: whole, fractional, negative, very
/// small and beyond the 16.16 fixed-point range.
const RANGES: [(f32, f32); 7] = [
    (0.0, 10.0),
    (0.0, 1.0),
    (0.5, 2.5),
    (-75.0, 50.0),
    (-0.3, 0.3),
    (0.0, 0.004),
    (-20_000.0, 100_000.0),
];

/// Puts the tick count of each range and every tick into the checksum: value,
/// pixel position on both axes, major or minor, and label bytes.
#[inline(never)]
fn axis_ticks_and_labels(sum: &mut DataSum) -> bool {
    let area = black_box(Rectangle::new(Point::new(10, 10), Size::new(108, 44)));
    let generator = LinearTickGenerator::new(black_box(5)).with_minor_ticks(black_box(1));
    for (min, max) in black_box(RANGES) {
        let x = LinearAxis::<f32, Rgb565>::new(
            min,
            max,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        );
        let y =
            LinearAxis::<f32, Rgb565>::new(min, max, AxisOrientation::Vertical, AxisPosition::Left);
        // May be empty: that is a result, not a failed call.
        let ticks = generator.generate_ticks(min, max, 32);
        sum.usize(ticks.len());
        for tick in &ticks {
            sum.f32(tick.value);
            sum.i32(x.transform_value(tick.value, area));
            sum.i32(y.transform_value(tick.value, area));
            sum.bool(tick.is_major);
            let label = tick.label.as_deref().unwrap_or("");
            sum.usize(label.len());
            sum.bytes(label.as_bytes());
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;

    fn draw(f: fn(&mut FrameBuffer) -> bool) -> FrameBuffer {
        let mut fb = FrameBuffer::new();
        assert!(f(&mut fb));
        fb
    }

    fn count(fb: &FrameBuffer, color: Rgb565) -> usize {
        use embedded_graphics::pixelcolor::raw::{RawData, RawU16};
        let raw = RawU16::from(color).into_inner();
        fb.pixels().iter().filter(|&&p| p == raw).count()
    }

    /// Width and height of the box around the lit pixels.
    fn extent(fb: &FrameBuffer) -> (usize, usize) {
        let lit = || fb.pixels().iter().enumerate().filter(|(_, &p)| p != 0);
        let xs = lit().map(|(i, _)| i % crate::FB_WIDTH);
        let ys = lit().map(|(i, _)| i / crate::FB_WIDTH);
        (
            xs.clone().max().unwrap() - xs.min().unwrap() + 1,
            ys.clone().max().unwrap() - ys.min().unwrap() + 1,
        )
    }

    #[test]
    fn names() {
        assert_eq!(
            SCENARIOS.iter().map(|s| s.name).collect::<Vec<_>>(),
            [
                "axes_line_chart",
                "axes_fraction_labels",
                "axes_negative_range",
                "grid_solid",
                "grid_dashed",
                "grid_dotted",
                "legend_vertical",
                "legend_horizontal",
                "legend_right_of_chart",
                "legend_below_chart",
                "axis_ticks_and_labels",
            ]
        );
    }

    #[test]
    fn drawing_scenarios_light_pixels_and_differ() {
        let mut sums = Vec::new();
        for s in SCENARIOS {
            if let Body::Draw(f) = s.body {
                let fb = draw(f);
                assert!(fb.lit() > 0, "{}", s.name);
                assert!(count(&fb, Rgb565::GREEN) > 0 || s.name.starts_with("legend_"));
                assert!(!sums.contains(&fb.sum()), "{}", s.name);
                sums.push(fb.sum());
            }
        }
        assert_eq!(sums.len(), 10);
    }

    #[test]
    fn labels_and_legend_text_are_in_the_frame() {
        for f in [
            axes_line_chart,
            axes_fraction_labels,
            axes_negative_range,
            legend_vertical,
            legend_horizontal,
            legend_right_of_chart,
            legend_below_chart,
        ] {
            assert!(count(&draw(f), TEXT) > 0);
        }
    }

    #[test]
    fn grid_patterns_light_different_numbers_of_pixels() {
        let [solid, dashed, dotted] = [grid_solid, grid_dashed, grid_dotted].map(|f| draw(f).lit());
        assert!(
            solid > dashed && dashed > dotted,
            "{solid} {dashed} {dotted}"
        );
    }

    #[test]
    fn legend_orientation_shows() {
        let (w, h) = extent(&draw(legend_vertical));
        assert!(h > w, "vertical: {w}x{h}");
        let (w, h) = extent(&draw(legend_horizontal));
        assert!(w > h, "horizontal: {w}x{h}");
    }

    #[test]
    fn ticks_and_labels_reach_the_checksum() {
        let mut sum = DataSum::new();
        assert!(axis_ticks_and_labels(&mut sum));
        // More than the tick counts alone.
        assert!(sum.count() > 10 * RANGES.len() as u32);
    }
}
