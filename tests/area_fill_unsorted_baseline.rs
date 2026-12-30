//! Golden pixel baseline for area fills under lines whose x runs backwards:
//! closed filled curves, open filled curves through ring-shaped data and
//! filled line charts with unsorted data.
//!
//! Every case has two tests:
//!
//! - `pinned`: an FNV-1a hash over (x, y, colour) of every pixel of the frame
//!   buffer, plus the count of lit pixels (those that differ from the
//!   untouched sentinel).
//! - `matches_reference`: the pixels painted in the fill colour (also those
//!   the line covers afterwards) are those of a simple model in this file:
//!   every column is filled from the first segment that spans it down to the
//!   baseline. Neither the order nor the number of draw calls is pinned.
//!
//! Every picture without anti-aliasing is the same under all five math
//! backends (`floating-point`, `libm-math`, `fixed-point`, `cordic-math`,
//! `integer-math`), so each case has one pin. The closed cubic spline and the
//! closed Catmull-Rom curve share a picture at the default tension.
//! With feature `anti-aliasing`, which implies `floating-point`, every case is
//! also pinned with an anti-aliased line. To regenerate a value, run the test;
//! the failure message prints the observed one.
//!
//! Run per backend with
//! `cargo test --no-default-features --features <backend>,line --test area_fill_unsorted_baseline`.

#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        CurveChart, LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    grid::{GridSpacing, GridSystem},
    math::interpolation::{CurveInterpolator, InterpolationConfig, InterpolationType},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

const W: usize = 96;
const H: usize = 72;

/// Colour no chart draws; marks pixels left untouched.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const FILL: Rgb565 = Rgb565::new(0, 20, 31);

/// Which pixels of the target were painted in the fill colour.
type Mask = [bool; W * H];

/// Fixed-size frame buffer that also remembers where the fill colour went.
struct Fb {
    px: [Rgb565; W * H],
    filled: Mask,
}

impl Fb {
    fn new() -> Self {
        Self {
            px: [UNTOUCHED; W * H],
            filled: [false; W * H],
        }
    }

    /// (FNV-1a over x, y, raw colour of every pixel, lit-pixel count).
    fn summary(&self) -> (u64, u32) {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut lit = 0;
        let mut eat = |b: u8| {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for y in 0..H {
            for x in 0..W {
                let c = self.px[y * W + x];
                if c != UNTOUCHED {
                    lit += 1;
                }
                eat(x as u8);
                eat(y as u8);
                let raw: u16 = RawU16::from(c).into_inner();
                eat(raw as u8);
                eat((raw >> 8) as u8);
            }
        }
        (hash, lit)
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
                let i = p.y as usize * W + p.x as usize;
                self.px[i] = c;
                self.filled[i] |= c == FILL;
            }
        }
        Ok(())
    }
}

/// Points around a lopsided ring, starting at its right end.
const RING: [(f32, f32); 7] = [
    (10.0, 5.0),
    (8.0, 8.5),
    (4.0, 9.0),
    (1.0, 6.0),
    (0.0, 2.5),
    (3.5, 0.0),
    (8.0, 1.0),
];

/// x goes back and forth, over columns that earlier segments cover already.
const ZIGZAG: [(f32, f32); 7] = [
    (0.0, 2.0),
    (6.0, 9.0),
    (2.0, 0.0),
    (9.0, 6.0),
    (4.0, 10.0),
    (10.0, 1.0),
    (1.0, 7.0),
];

/// Unsorted data with a gap in the middle; both runs span common columns.
const GAP: [(f32, f32); 9] = [
    (0.0, 3.0),
    (7.0, 9.0),
    (3.0, 5.0),
    (8.0, 2.0),
    (f32::NAN, f32::NAN),
    (10.0, 8.0),
    (2.0, 1.0),
    (6.0, 7.0),
    (1.0, 0.0),
];

/// Vertical segments, up and down, one of them at a column covered before.
const VERTICAL: [(f32, f32); 9] = [
    (0.0, 1.0),
    (3.0, 1.0),
    (3.0, 9.0),
    (8.0, 7.0),
    (8.0, 0.0),
    (5.0, 4.0),
    (5.0, 10.0),
    (10.0, 6.0),
    (10.0, 3.0),
];

/// Ranges of the axes of [`Case::LineAxesGrid`], wider than [`ZIGZAG`].
const AXIS_X: (f32, f32) = (-1.0, 12.0);
const AXIS_Y: (f32, f32) = (-2.0, 12.0);

#[derive(Clone, Copy)]
enum Case {
    /// A closed curve of this type through [`RING`].
    Closed(InterpolationType),
    /// An open Catmull-Rom curve through [`RING`].
    OpenRing,
    /// A line chart through these points.
    Line(&'static [(f32, f32)]),
    /// A line chart through [`ZIGZAG`] with axes and a grid.
    LineAxesGrid,
    /// A line chart through [`ZIGZAG`] with its viewport moved so that the
    /// plot area sticks out of the target at the right and at the top.
    LineOutside,
}

impl Case {
    fn viewport(self) -> Rectangle {
        let top_left = match self {
            Case::LineOutside => Point::new(36, -20),
            _ => Point::zero(),
        };
        Rectangle::new(top_left, Size::new(W as u32, H as u32))
    }

    fn points(self) -> &'static [(f32, f32)] {
        match self {
            Case::Closed(_) | Case::OpenRing => &RING,
            Case::Line(points) => points,
            Case::LineAxesGrid | Case::LineOutside => &ZIGZAG,
        }
    }

    fn interpolation(self) -> Option<InterpolationConfig> {
        let (kind, closed) = match self {
            Case::Closed(kind) => (kind, true),
            Case::OpenRing => (InterpolationType::CatmullRom, false),
            _ => return None,
        };
        Some(InterpolationConfig::new(kind).with_closed(closed))
    }

    fn series(self) -> StaticDataSeries<Point2D, 256> {
        let mut series = StaticDataSeries::new();
        for &(x, y) in self.points() {
            series.push(Point2D::new(x, y)).unwrap();
        }
        series
    }

    /// Draw the case, with an anti-aliased line if `aa`.
    fn render(self, aa: bool) -> Fb {
        let mut fb = Fb::new();
        let config = ChartConfig::default();
        let data = self.series();
        if let Some(interpolation) = self.interpolation() {
            let builder = CurveChart::builder()
                .line_color(LINE)
                .fill_area(FILL)
                .interpolation_type(interpolation.interpolation_type)
                .subdivisions(interpolation.subdivisions)
                .closed(interpolation.closed);
            let mut chart = builder.build().unwrap();
            if aa {
                anti_alias(chart.base_chart_mut());
            }
            chart
                .draw(&data, &config, self.viewport(), &mut fb)
                .unwrap();
        } else {
            let mut builder = LineChart::builder().line_color(LINE).fill_area(FILL);
            if let Case::LineAxesGrid = self {
                let x = LinearAxis::new(
                    AXIS_X.0,
                    AXIS_X.1,
                    AxisOrientation::Horizontal,
                    AxisPosition::Bottom,
                );
                let y = LinearAxis::new(
                    AXIS_Y.0,
                    AXIS_Y.1,
                    AxisOrientation::Vertical,
                    AxisPosition::Left,
                );
                let grid = GridSystem::builder()
                    .horizontal_linear(GridSpacing::DataUnits(2.0))
                    .vertical_linear(GridSpacing::DataUnits(3.0))
                    .build();
                builder = builder.with_x_axis(x).with_y_axis(y).with_grid(grid);
            }
            let mut chart = builder.build().unwrap();
            if aa {
                anti_alias(&mut chart);
            }
            chart
                .draw(&data, &config, self.viewport(), &mut fb)
                .unwrap();
        }
        fb
    }

    /// The pixels the fill has to paint: in each run of finite points of the
    /// drawn line, every column is filled from the first segment that spans
    /// it down to the baseline.
    fn reference(self) -> Mask {
        // The points of the line in data coordinates.
        let points: Vec<(f32, f32)> = match self.interpolation() {
            Some(interpolation) => {
                let series = self.series();
                CurveInterpolator::interpolate(series.as_slice(), &interpolation)
                    .unwrap()
                    .iter()
                    .map(|p| (p.x, p.y))
                    .collect()
            }
            None => self.points().to_vec(),
        };

        let finite = || points.iter().filter(|p| p.0.is_finite() && p.1.is_finite());
        let range = |of: fn(&(f32, f32)) -> f32| {
            finite()
                .map(of)
                .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
        };
        let (x_range, y_range) = match self {
            Case::LineAxesGrid => (AXIS_X, AXIS_Y),
            _ => (range(|p| p.0), range(|p| p.1)),
        };

        let plot = ChartConfig::<Rgb565>::default()
            .margins
            .apply_to(self.viewport());
        let (left, top) = (plot.top_left.x, plot.top_left.y);
        let right = left + plot.size.width as i32 - 1;
        let baseline = top + plot.size.height as i32 - 1;
        let place = |&(x, y): &(f32, f32)| {
            let fx = (x - x_range.0) / (x_range.1 - x_range.0);
            let fy = (y - y_range.0) / (y_range.1 - y_range.0);
            Point::new(
                left + (fx * (plot.size.width as f32 - 1.0)) as i32,
                baseline - (fy * (plot.size.height as f32 - 1.0)) as i32,
            )
        };

        let mut mask = [false; W * H];
        for run in points.split(|p| !(p.0.is_finite() && p.1.is_finite())) {
            let run: Vec<Point> = run.iter().map(place).collect();
            for x in left.max(0)..=right.min(W as i32 - 1) {
                let spanning = run
                    .windows(2)
                    .find(|s| s[0].x.min(s[1].x) <= x && x <= s[0].x.max(s[1].x));
                let Some(&[a, b]) = spanning else {
                    continue;
                };
                let edge = if a.x == b.x {
                    a.y.min(b.y)
                } else {
                    // Rounded down, also where y decreases. Multiplying first
                    // keeps a whole quotient exact.
                    let rise = f64::from(x - a.x) * f64::from(b.y - a.y);
                    a.y + (rise / f64::from(b.x - a.x)).floor() as i32
                };
                for y in edge.clamp(top, baseline).max(0)..=baseline.min(H as i32 - 1) {
                    mask[y as usize * W + x as usize] = true;
                }
            }
        }
        mask
    }
}

#[cfg(feature = "anti-aliasing")]
fn anti_alias(chart: &mut LineChart<Rgb565>) {
    let mut style = chart.style().clone();
    style.anti_alias = Some(embedded_charts::render::aa::AntiAlias::over(UNTOUCHED));
    chart.set_style(style);
}

#[cfg(not(feature = "anti-aliasing"))]
fn anti_alias(_: &mut LineChart<Rgb565>) {
    unreachable!("only the anti-aliased tests ask for this");
}

fn check_pin(fb: &Fb, expected: (u64, u32)) {
    let got = fb.summary();
    assert!(
        got == expected,
        "observed ({:#018x}, {}), expected ({:#018x}, {})",
        got.0,
        got.1,
        expected.0,
        expected.1
    );
}

fn check_reference(fb: &Fb, case: Case) {
    let reference = case.reference();
    let count = reference.iter().filter(|&&f| f).count();
    assert!(
        count > 500,
        "the case must be filled: {count} pixels in the reference"
    );
    let differing = |i: &usize| fb.filled[*i] != reference[*i];
    let wrong = (0..W * H).filter(differing).count();
    let first = (0..W * H)
        .find(differing)
        .map(|i| (i % W, i / W, fb.filled[i]));
    assert!(
        wrong == 0,
        "{wrong} fill pixels differ from the reference; first (x, y, painted): {first:?}"
    );
}

/// The tests of one case: `plain` is its pin, `aa` the one with an
/// anti-aliased line.
macro_rules! case {
    ($name:ident, $case:expr, plain: $plain:expr, aa: $aa:expr $(,)?) => {
        mod $name {
            use super::*;

            #[test]
            fn pinned() {
                check_pin(&$case.render(false), $plain);
            }

            #[test]
            fn matches_reference() {
                check_reference(&$case.render(false), $case);
            }

            #[cfg(feature = "anti-aliasing")]
            #[test]
            fn anti_aliased_pinned() {
                check_pin(&$case.render(true), $aa);
            }

            #[cfg(feature = "anti-aliasing")]
            #[test]
            fn anti_aliased_matches_reference() {
                check_reference(&$case.render(true), $case);
            }
        }
    };
}

/// The closed cubic spline and the closed Catmull-Rom curve.
const CLOSED_SPLINE: (u64, u32) = (0xe9b91a7d0e7b9874, 3374);

case!(
    closed_linear,
    Case::Closed(InterpolationType::Linear),
    plain: (0x5e913fa9eca33695, 3288),
    aa: (0xe6933dfe5384780a, 3358),
);
case!(
    closed_cubic_spline,
    Case::Closed(InterpolationType::CubicSpline),
    plain: CLOSED_SPLINE,
    aa: (0x3f42e6a75efccbe6, 3434),
);
case!(
    closed_catmull_rom,
    Case::Closed(InterpolationType::CatmullRom),
    plain: CLOSED_SPLINE,
    aa: (0x3f42e6a75efccbe6, 3434),
);
case!(
    closed_bezier,
    Case::Closed(InterpolationType::Bezier),
    plain: (0x17210cf8e8f6cfa8, 3354),
    aa: (0x3ac59a6190074fd5, 3432),
);
case!(open_ring, Case::OpenRing, plain: (0xbc1c4976331642d6, 3345), aa: (0xd5b6f2607601022a, 3408));
case!(line_unsorted, Case::Line(&ZIGZAG), plain: (0x5d16cbdb09b40e76, 2041), aa: (0xd5e1ab00fef4d319, 2178));
case!(line_gap, Case::Line(&GAP), plain: (0x1b7c4f3d0d7cfb8f, 2777), aa: (0x48575a3a1a34e533, 2797));
case!(line_axes_grid, Case::LineAxesGrid, plain: (0xd98c7e4b56708753, 2640), aa: (0xbb7af0b652ba3200, 2694));
case!(line_vertical, Case::Line(&VERTICAL), plain: (0x109b46d97e03db0f, 2311), aa: (0xd52a3f4d75ef19de, 2413));
case!(line_outside, Case::LineOutside, plain: (0x224fe6ba77959b43, 1419), aa: (0xf675bd3ef4608155, 1482));
