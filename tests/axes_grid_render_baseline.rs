//! Golden pixel baseline for axes and grids.
//!
//! Axis lines, ticks and grid lines are drawn as styled embedded-graphics
//! `Line`s. A later change replaces the solid, axis-aligned ones with
//! `Rectangle` fills and must not change a single pixel. The hashes below pin
//! the current output: FNV-1a over (x, y, raw colour) of every pixel of a
//! fixed-size in-memory frame buffer, plus the count of non-background pixels.
//!
//! Hashes are pinned per math backend (precedence as in `Cargo.toml`:
//! floating-point > libm-math > fixed-point > cordic-math > integer-math).
//!
//! * Grid-only scenarios run, and are pinned, on every backend.
//! * Axis scenarios (and the line chart scenario, which draws axes) also run
//!   on every backend; the earlier tick-generator overflows they used to hit
//!   are fixed. The pins are identical on every backend except the line-chart
//!   scenario under `fixed-point`, which has its own pin.
//!
//! Run per backend with
//! `cargo test --no-default-features --features <backend>,line --test axes_grid_render_baseline`.

#![cfg(feature = "line")]

use embedded_charts::{
    grid::{
        style::{GridStyle, MajorGridStyle, MinorGridStyle},
        types::LinearGrid,
        GridContainer, GridSpacing, GridSystem,
    },
    style::LineStyle,
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

const W: usize = 128;
const H: usize = 96;

/// Background colour; pixels still equal to it are "untouched".
const BG: Rgb565 = Rgb565::new(1, 2, 3);
const MAJOR: Rgb565 = Rgb565::new(31, 0, 0);
const MINOR: Rgb565 = Rgb565::new(0, 63, 0);

struct Fb {
    px: [Rgb565; W * H],
}

impl Fb {
    fn new() -> Self {
        Self { px: [BG; W * H] }
    }
    /// FNV-1a over (x, y, raw colour) of every pixel.
    fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for y in 0..H {
            for x in 0..W {
                eat(x as u8);
                eat(y as u8);
                let raw: u16 = RawU16::from(self.px[y * W + x]).into_inner();
                eat(raw as u8);
                eat((raw >> 8) as u8);
            }
        }
        h
    }
    fn touched(&self) -> usize {
        self.px.iter().filter(|&&p| p != BG).count()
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
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.px[p.y as usize * W + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W as u32, H as u32))
}

/// Grid with solid major and minor styles in both directions.
///
/// Note: every grid type in `src/grid/types.rs` draws only the major style
/// (`draw_minor_line` is never called), so the minor colour does not appear in
/// the output. It is set anyway so a change that starts drawing minor lines
/// shows up here. `GridBuilder::style` is not forwarded to the grids either,
/// so the style goes through `LinearGrid::with_style`.
fn grid(width: u32) -> GridSystem<Rgb565> {
    let style = || {
        GridStyle::new()
            .with_major(MajorGridStyle::new(LineStyle::solid(MAJOR).width(width)))
            .with_minor(MinorGridStyle::new(LineStyle::solid(MINOR).width(width)))
    };
    let mut g = GridSystem::new();
    g.set_horizontal_grid(GridContainer::Linear(
        LinearGrid::horizontal(GridSpacing::Pixels(24)).with_style(style()),
    ));
    g.set_vertical_grid(GridContainer::Linear(
        LinearGrid::vertical(GridSpacing::Pixels(32)).with_style(style()),
    ));
    g
}

fn grid_fb(width: u32) -> Fb {
    let mut fb = Fb::new();
    grid(width).draw(viewport(), &mut fb).unwrap();
    fb
}

/// Pinned values: `(hash, non-background pixel count)`.
type Pin = (u64, usize);

fn check(name: &str, fb: &Fb, want: Pin) {
    let got = (fb.hash(), fb.touched());
    assert_eq!(
        got, want,
        "{name}: pixel output changed (got {:#018x}, {} px)",
        got.0, got.1
    );
}

// ---------------------------------------------------------------------------
// Pins. Identical on every backend for the grid-only scenarios.
// ---------------------------------------------------------------------------

#[test]
fn grid_only_width1() {
    check("grid w1", &grid_fb(1), GRID_W1);
}

#[test]
fn grid_only_width2() {
    check("grid w2", &grid_fb(2), GRID_W2);
}

#[test]
fn grid_only_width3() {
    check("grid w3", &grid_fb(3), GRID_W3);
}

const GRID_W1: Pin = (0x3ac3c4cd0526b70e, 663);
const GRID_W2: Pin = (0xd10016dd4c541a71, 1308);
const GRID_W3: Pin = (0x0dbfbd830587254a, 1935);

// ---------------------------------------------------------------------------
// Axes and line chart: run on every math backend (see module docs).
// ---------------------------------------------------------------------------

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]
mod with_axes {
    use super::*;
    use embedded_charts::{
        axes::{linear::LinearAxis, style::AxisStyle, traits::Axis, AxisOrientation, AxisPosition},
        chart::{
            line::LineChart,
            traits::{Chart, ChartBuilder, ChartConfig},
        },
        data::{point::Point2D, series::StaticDataSeries},
        legend::{
            traits::LegendRenderer, DefaultLegend, LegendEntryType, LegendOrientation,
            LegendPosition,
        },
    };

    fn axes(width: u32) -> (LinearAxis<f32, Rgb565>, LinearAxis<f32, Rgb565>) {
        let style =
            || AxisStyle::new().with_axis_line(LineStyle::solid(Rgb565::WHITE).width(width));
        let x = LinearAxis::new(
            0.0f32,
            100.0,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        )
        .with_style(style());
        let y = LinearAxis::new(0.0f32, 50.0, AxisOrientation::Vertical, AxisPosition::Left)
            .with_style(style());
        (x, y)
    }

    fn axes_fb(width: u32) -> Fb {
        let mut fb = Fb::new();
        grid(1).draw(viewport(), &mut fb).unwrap();
        let (x, y) = axes(width);
        x.draw(viewport(), &mut fb).unwrap();
        y.draw(viewport(), &mut fb).unwrap();
        fb
    }

    #[test]
    fn axes_grid_width1() {
        check("axes+grid w1", &axes_fb(1), AXES_W1);
    }

    #[test]
    fn axes_grid_width3() {
        check("axes+grid w3", &axes_fb(3), AXES_W3);
    }

    /// Line chart with axes, grid and a legend drawn with
    /// `DefaultLegendRenderer` in the top-right corner. (There is no
    /// `tests/chart_draw_call_counts.rs`, so the settings are chosen here.)
    fn chart_fb() -> Fb {
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..12 {
            let x = i as f32 * 9.0;
            let y = 10.0 + ((i * 7) % 11) as f32 * 3.0;
            data.push(Point2D::new(x, y)).unwrap();
        }
        let (x, y) = axes(1);
        let chart = LineChart::builder()
            .line_color(Rgb565::CSS_ORANGE)
            .line_width(2)
            .with_grid(grid(1))
            .with_x_axis(x)
            .with_y_axis(y)
            .build()
            .unwrap();
        let mut fb = Fb::new();
        chart
            .draw(&data, &ChartConfig::default(), viewport(), &mut fb)
            .unwrap();

        let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopRight);
        legend.set_orientation(LegendOrientation::Vertical);
        legend
            .add_entry(
                "A",
                LegendEntryType::Line {
                    color: Rgb565::CSS_ORANGE,
                    width: 2,
                    pattern: embedded_charts::style::LinePattern::Solid,
                    marker: None,
                },
            )
            .unwrap();
        let area = Rectangle::new(Point::new(80, 6), Size::new(44, 20));
        embedded_charts::legend::DefaultLegendRenderer::new()
            .render(&legend, area, &mut fb)
            .unwrap();
        fb
    }

    #[test]
    fn line_chart_axes_grid_legend() {
        check("line+legend+axes+grid", &chart_fb(), CHART);
    }

    // Pins per active backend, following the `Cargo.toml` precedence
    // floating-point > libm-math > fixed-point > cordic-math > integer-math.
    // All backends produce identical output except the line-chart scenario
    // under fixed-point, which has its own pin.
    #[cfg(feature = "floating-point")]
    const AXES_W1: Pin = (0xb3e619977ef4dbad, 880);
    #[cfg(feature = "floating-point")]
    const AXES_W3: Pin = (0x69d41ef2fd338e88, 1095);
    #[cfg(feature = "floating-point")]
    const CHART: Pin = (0x5adecb188d431161, 1396);

    #[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
    const AXES_W1: Pin = (0xb3e619977ef4dbad, 880);
    #[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
    const AXES_W3: Pin = (0x69d41ef2fd338e88, 1095);
    #[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
    const CHART: Pin = (0x5adecb188d431161, 1396);

    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    const AXES_W1: Pin = (0xb3e619977ef4dbad, 880);
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    const AXES_W3: Pin = (0x69d41ef2fd338e88, 1095);
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    // Differs from the floating-point pin under fixed-point.
    const CHART: Pin = (0x2b3f5970a2bb3c2a, 1399);

    #[cfg(all(
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point"
        )),
        any(feature = "cordic-math", feature = "integer-math")
    ))]
    const AXES_W1: Pin = (0xb3e619977ef4dbad, 880);
    #[cfg(all(
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point"
        )),
        any(feature = "cordic-math", feature = "integer-math")
    ))]
    const AXES_W3: Pin = (0x69d41ef2fd338e88, 1095);
    #[cfg(all(
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point"
        )),
        any(feature = "cordic-math", feature = "integer-math")
    ))]
    const CHART: Pin = (0x5adecb188d431161, 1396);
}
