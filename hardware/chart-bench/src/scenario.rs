//! Scenarios: the data, the chart and one draw.

use crate::out::{dec, Sink};
use crate::profile::Profile;
use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};

/// Largest line/bar point count (the series capacity).
pub const MAX_SERIES: u32 = 256;
/// Largest pie slice count.
pub const MAX_SLICES: u32 = 16;
/// Largest repetition count.
pub const MAX_REPS: u32 = 1000;

type Series = StaticDataSeries<Point2D, 256>;

/// Chart kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Line chart.
    Line,
    /// Bar chart.
    Bar,
    /// Pie chart.
    Pie,
}

impl Kind {
    /// `line`, `bar` or `pie`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Kind::Line => "line",
            Kind::Bar => "bar",
            Kind::Pie => "pie",
        }
    }

    /// Parses `line`, `bar` or `pie`.
    #[must_use]
    pub fn from_bytes(s: &[u8]) -> Option<Self> {
        match s {
            b"line" => Some(Kind::Line),
            b"bar" => Some(Kind::Bar),
            b"pie" => Some(Kind::Pie),
            _ => None,
        }
    }
}

/// One chart to draw: kind, point/bar/slice count and pie radius (0 for line
/// and bar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scenario {
    /// Chart kind.
    pub kind: Kind,
    /// Points, bars or slices.
    pub n: u32,
    /// Pie radius in pixels; 0 for line and bar.
    pub radius: u32,
}

impl Scenario {
    /// Writes the name: `line<n>`, `bar<n>` or `pie<n>r<radius>`.
    pub fn write_name<S: Sink + ?Sized>(&self, sink: &mut S) {
        sink.write(self.kind.as_str().as_bytes());
        dec(sink, u64::from(self.n));
        if self.kind == Kind::Pie {
            sink.write(b"r");
            dec(sink, u64::from(self.radius));
        }
    }

    /// The config [`draw_pie`] passes to the chart: the same values as
    /// `chart.config()` of a `PieChart::builder()` chart without a title
    /// (`tests/pie_config.rs` compares every field).
    ///
    /// It is not taken from the chart because the compiler cannot see that
    /// the chart's own title is `None`, and would link the title's text
    /// drawing and font: about 5 KB of flash that never runs. For the same
    /// reason it is a reference to a constant: with a config built on the
    /// stack the text drawing stays in the image.
    #[must_use]
    pub const fn pie_config<C: PixelColor + 'static>() -> &'static ChartConfig<C> {
        const {
            &ChartConfig {
                title: None,
                background_color: None,
                margins: Margins::all(10),
                show_grid: false,
                grid_color: None,
            }
        }
    }
}

const BARS: [f32; 6] = [30.0, 50.0, 20.0, 60.0, 40.0, 55.0];
const SLICES: [f32; 5] = [30.0, 25.0, 20.0, 15.0, 10.0];

/// Line chart of `n` points `(i, ((i*7) % 23) + 0.5*i)` in the profile's line
/// viewport. Builds the data and the chart and draws: what an application
/// does for one frame. Out of line so that its stack is measured on its own.
#[inline(never)]
#[allow(
    clippy::cast_precision_loss,
    reason = "n is at most a few hundred, exact in f32"
)]
pub fn draw_line<C, D>(profile: &Profile<C>, n: u32, target: &mut D) -> bool
where
    C: PixelColor + From<Rgb565> + 'static,
    D: DrawTarget<Color = C>,
{
    let mut data = Series::new();
    for i in 0..n {
        let y = ((i * 7) % 23) as f32 + 0.5 * i as f32;
        let _ = data.push(Point2D::new(i as f32, y));
    }
    match LineChart::builder().line_color(profile.line_color).build() {
        Ok(chart) => chart
            .draw(
                black_box(&data),
                chart.config(),
                profile.line_viewport,
                black_box(target),
            )
            .is_ok(),
        Err(_) => false,
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "n is at most a few hundred, exact in f32"
)]
/// Bar chart of `n` bars `(i, [30,50,20,60,40,55][i % 6])`.
#[inline(never)]
pub fn draw_bar<C, D>(profile: &Profile<C>, n: u32, target: &mut D) -> bool
where
    C: PixelColor + From<Rgb565> + 'static,
    D: DrawTarget<Color = C>,
{
    let mut data = Series::new();
    for i in 0..n {
        let _ = data.push(Point2D::new(i as f32, BARS[(i % 6) as usize]));
    }
    match BarChart::builder()
        .bar_width(BarWidth::Fixed(profile.bar_width))
        .colors(profile.bar_colors)
        .build()
    {
        Ok(chart) => chart
            .draw(
                black_box(&data),
                chart.config(),
                profile.bar_viewport,
                black_box(target),
            )
            .is_ok(),
        Err(_) => false,
    }
}

/// Pie chart of `n` slices `(i + 1, [30,25,20,15,10][i % 5])`.
#[allow(
    clippy::cast_precision_loss,
    reason = "n is at most a few hundred, exact in f32"
)]
#[inline(never)]
pub fn draw_pie<C, D>(profile: &Profile<C>, n: u32, radius: u32, target: &mut D) -> bool
where
    C: PixelColor + From<Rgb565> + 'static,
    D: DrawTarget<Color = C>,
{
    let mut data = Series::new();
    for i in 0..n {
        let _ = data.push(Point2D::new(i as f32 + 1.0, SLICES[(i % 5) as usize]));
    }
    match PieChart::builder()
        .radius(radius)
        .colors(profile.pie_colors)
        .build()
    {
        Ok(chart) => chart
            .draw(
                black_box(&data),
                Scenario::pie_config(),
                profile.pie_viewport,
                black_box(target),
            )
            .is_ok(),
        Err(_) => false,
    }
}

/// Draws one scenario; true iff building the chart and drawing succeeded.
pub fn draw_scenario<C, D>(profile: &Profile<C>, s: &Scenario, target: &mut D) -> bool
where
    C: PixelColor + From<Rgb565> + 'static,
    D: DrawTarget<Color = C>,
{
    match s.kind {
        Kind::Line => draw_line(profile, s.n, target),
        Kind::Bar => draw_bar(profile, s.n, target),
        Kind::Pie => draw_pie(profile, s.n, s.radius, target),
    }
}
