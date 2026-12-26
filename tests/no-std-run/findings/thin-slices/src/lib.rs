//! Thin pie and donut slices, and thin gauge threshold zones, drawn by the
//! smallest calls that show the two faults. See README.md. No allocator, no
//! `std`.
#![no_std]

use core::convert::Infallible;
use core::fmt::{self, Write};
use core::hint::black_box;

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        GaugeChart, GaugeType, PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    prelude::Margins,
};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
    Pixel,
};

const SIDE: i32 = 128;
const RADIUS: u32 = 60;

/// Which pixels of a square picture are red.
pub struct Red([bool; (SIDE * SIDE) as usize]);

impl OriginDimensions for Red {
    fn size(&self) -> Size {
        Size::new(SIDE as u32, SIDE as u32)
    }
}

impl DrawTarget for Red {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if (0..SIDE).contains(&p.x) && (0..SIDE).contains(&p.y) {
                self.0[(p.y * SIDE + p.x) as usize] = color == Rgb565::RED;
            }
        }
        Ok(())
    }
}

/// Counts the red pixels on each side of the gauge's centre. The target is
/// wider than the 8192 columns of the span cache, so the gauge draws its arcs
/// as exact rings.
struct Wide {
    left: u32,
    right: u32,
}

const GAUGE_CENTER: i32 = 100;

impl OriginDimensions for Wide {
    fn size(&self) -> Size {
        Size::new(8200, 200)
    }
}

impl DrawTarget for Wide {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if color == Rgb565::RED {
                if p.x < GAUGE_CENTER {
                    self.left += 1;
                } else {
                    self.right += 1;
                }
            }
        }
        Ok(())
    }
}

fn config() -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: Margins::all(0),
        ..ChartConfig::default()
    }
}

/// A blue slice of `rest` and then a red one of 1, from 0 degrees. The red
/// slice ends on the ray to the right, so a red pixel left of the centre is
/// on the far side. Returns those pixels and all red pixels.
fn pie(rest: f32, hole: Option<u32>) -> Option<(u32, u32)> {
    let mut builder = PieChart::builder()
        .radius(RADIUS)
        .colors(&[Rgb565::BLUE, Rgb565::RED])
        .start_angle(black_box(0.0));
    if let Some(hole) = hole {
        builder = builder.donut(hole);
    }
    let chart = builder.build().ok()?;
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    data.push(Point2D::new(0.0, black_box(rest))).ok()?;
    data.push(Point2D::new(1.0, 1.0)).ok()?;
    let mut red = Red([false; (SIDE * SIDE) as usize]);
    let view = Rectangle::new(Point::zero(), red.size());
    chart.draw(&data, &config(), view, &mut red).ok()?;
    let (mut far, mut all) = (0, 0);
    for (i, _) in red.0.iter().enumerate().filter(|(_, &lit)| lit) {
        all += 1;
        if (i as i32 % SIDE) < SIDE / 2 {
            far += 1;
        }
    }
    Some((far, all))
}

/// A red zone from 180 degrees (left of the centre) to `end` on a full circle.
/// Returns the red pixels right of the centre and all red pixels.
fn gauge(end: f32) -> Option<(u32, u32)> {
    let chart = GaugeChart::builder()
        .gauge_type(GaugeType::FullCircle)
        .value_range(0.0, 360.0)
        .radius(RADIUS)
        .clear_threshold_zones()
        .add_threshold_zone(180.0, black_box(end), Rgb565::RED)
        .build()
        .ok()?;
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, 0.0)).ok()?;
    let mut wide = Wide { left: 0, right: 0 };
    let view = Rectangle::new(Point::zero(), Size::new(200, 200));
    chart.draw(&data, &config(), view, &mut wide).ok()?;
    Some((wide.right, wide.left + wide.right))
}

const PIES: [(&str, f32, Option<u32>); 7] = [
    ("pie [3, 1]", 3.0, None),
    ("pie [1e4, 1]", 1e4, None),
    ("pie [1e6, 1]", 1e6, None),
    ("pie [1e7, 1]", 1e7, None),
    ("donut [1e4, 1]", 1e4, Some(30)),
    ("donut [1e6, 1]", 1e6, Some(30)),
    ("donut [1e7, 1]", 1e7, Some(30)),
];

/// The first end is the next `f32` above 180.
const ZONES: [(&str, f32); 5] = [
    ("gauge zone 180..180.00002", 180.000_02),
    ("gauge zone 180..180.00005", 180.000_05),
    ("gauge zone 180..180.0002", 180.000_2),
    ("gauge zone 180..180.01", 180.01),
    ("gauge zone 180..181", 181.0),
];

/// Number of `case` lines that [`report`] writes.
pub const CASES: usize = PIES.len() + ZONES.len();

fn line(out: &mut impl Write, name: &str, got: Option<(u32, u32)>, must_draw: bool) -> fmt::Result {
    match got {
        None => writeln!(out, "case {name}: ERROR"),
        Some((far, red)) => {
            let state = if far != 0 {
                "WRONG"
            } else if must_draw && red == 0 {
                "UNDRAWN"
            } else {
                "OK"
            };
            writeln!(out, "case {name}: far_side={far} red={red} {state}")
        }
    }
}

/// Writes the maths backend, one line per case and `end`.
pub fn report(out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "backend={}",
        core::any::type_name_of_val(&embedded_charts::math::Math::backend())
    )?;
    for (name, rest, hole) in PIES {
        // A slice too thin to resolve may stay undrawn.
        line(out, name, pie(rest, hole), false)?;
    }
    for (name, end) in ZONES {
        line(out, name, gauge(end), true)?;
    }
    writeln!(out, "end")
}
