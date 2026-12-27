//! Anti-aliased lines and curves of different density and width: the checksum
//! of each picture, and on the emulator what drawing it costs. See README.md.
//! No allocator, no `std`.
#![no_std]

use core::convert::Infallible;
use core::fmt::Arguments;
use core::hint::black_box;

#[cfg(feature = "line")]
use embedded_charts::chart::traits::ChartBuilder;
use embedded_charts::chart::traits::{Chart, ChartConfig, Margins};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{raw::RawU16, Rgb565, RgbColor},
    prelude::RawData,
    primitives::Rectangle,
    Pixel,
};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 120;
/// Leaves a plot of 140x100 pixels.
const MARGIN: u32 = 10;
/// The line widths of every shape.
pub const WIDTHS: [u32; 3] = [1, 3, 8];

type Series = StaticDataSeries<Point2D, 256>;

/// A frame in RAM that takes solid rectangles whole, as a display does.
pub struct Frame {
    pixels: [[Rgb565; WIDTH as usize]; HEIGHT as usize],
}

impl Frame {
    /// A black frame.
    pub const fn new() -> Self {
        Self {
            pixels: [[Rgb565::BLACK; WIDTH as usize]; HEIGHT as usize],
        }
    }

    /// FNV-1a over all pixels, and the number of pixels that are not black.
    fn checksum(&self) -> (u32, u32) {
        let (mut hash, mut lit) = (0x811c_9dc5_u32, 0);
        for pixel in self.pixels.iter().flatten() {
            let raw = RawU16::from(*pixel).into_inner();
            for byte in raw.to_le_bytes() {
                hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
            }
            lit += u32::from(raw != 0);
        }
        (hash, lit)
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, color) in pixels {
            // A negative coordinate becomes a large one and is outside too.
            let row = self.pixels.get_mut(p.y as usize);
            if let Some(pixel) = row.and_then(|row| row.get_mut(p.x as usize)) {
                *pixel = color;
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let area = area.intersection(&Rectangle::new(Point::zero(), self.size()));
        let (x, y) = (area.top_left.x as usize, area.top_left.y as usize);
        let rows = self.pixels.iter_mut().skip(y);
        for row in rows.take(area.size.height as usize) {
            row[x..x + area.size.width as usize].fill(color);
        }
        Ok(())
    }
}

/// What drawing one picture took.
pub struct Cost {
    /// Processor instructions, those of [`Frame`] included.
    pub instructions: u32,
    /// Deepest stack use in bytes below the caller of [`Platform::measure`].
    pub stack: u32,
}

/// What differs between the host program and the image.
pub trait Platform {
    /// Calls `draw` once. `None` if the cost cannot be measured here.
    fn measure(&mut self, draw: impl FnOnce()) -> Option<Cost>;
    /// Prints one line.
    fn print(&mut self, line: Arguments);
}

/// `count` samples from 0 to 100, with some noise: a triangle wave, or a
/// `steady` signal with one peak, whose points lie close together.
fn samples(count: u16, steady: bool) -> Series {
    let mut data = Series::new();
    let mut state = 12_345_u32;
    for i in 0..black_box(count) {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let noise = (state >> 16) % 21;
        let phase = u32::from(i) % 32;
        let y = match (steady, i) {
            (true, 100) => 100,
            (true, _) => noise / 5,
            (false, _) => 5 * phase.min(32 - phase) + noise,
        };
        // Fits, as `count` is at most 256.
        let _ = data.push(Point2D::new(f32::from(i), y as f32));
    }
    data
}

/// Draws one picture and prints its lines. Returns whether it was drawn.
fn picture<Ch>(
    platform: &mut impl Platform,
    frame: &mut Frame,
    (name, width): (&str, u32),
    data: &Series,
    chart: Option<Ch>,
) -> bool
where
    Ch: Chart<Rgb565, Data = Series, Config = ChartConfig<Rgb565>>,
{
    frame.pixels.as_flattened_mut().fill(Rgb565::BLACK);
    let viewport = Rectangle::new(Point::zero(), frame.size());
    let config = ChartConfig {
        margins: Margins::all(MARGIN),
        ..Default::default()
    };
    let mut drawn = false;
    let cost = platform.measure(|| {
        drawn = chart.is_some_and(|chart| chart.draw(data, &config, viewport, frame).is_ok());
    });
    let (hash, lit) = frame.checksum();
    if !drawn || lit == 0 {
        platform.print(format_args!("FAILED {name} {width}"));
        return false;
    }
    platform.print(format_args!(
        "PICTURE {name} {width} fnv={hash:08x} lit={lit}"
    ));
    if let Some(cost) = cost {
        platform.print(format_args!(
            "COST {name} {width} {} {}",
            cost.instructions, cost.stack
        ));
    }
    true
}

#[cfg(feature = "line")]
fn line(width: u32) -> Option<embedded_charts::chart::LineChart<Rgb565>> {
    embedded_charts::chart::LineChart::builder()
        .line_color(Rgb565::WHITE)
        .line_width(width)
        .margins(Margins::all(MARGIN))
        .anti_alias(Rgb565::BLACK)
        .build()
        .ok()
}

/// The curve builder has no `anti_alias`: it is set through the style.
#[cfg(feature = "curve")]
fn curve(width: u32) -> Option<embedded_charts::chart::CurveChart<Rgb565>> {
    let mut chart = embedded_charts::chart::CurveChart::builder()
        .line_color(Rgb565::WHITE)
        .line_width(width)
        .subdivisions(8)
        .build()
        .ok()?;
    let mut style = chart.style().clone();
    style.anti_alias = Some(embedded_charts::render::aa::AntiAlias::over(Rgb565::BLACK));
    chart.set_style(style);
    Some(chart)
}

/// Draws every picture and prints a line for each, then `DONE`. Returns whether
/// all were drawn.
pub fn run(platform: &mut impl Platform, frame: &mut Frame) -> bool {
    let mut good = true;
    #[cfg(feature = "line")]
    for (name, count, steady) in [
        ("line-10", 10, false),
        ("line-100", 100, false),
        ("line-256", 256, false),
        ("steady-256", 256, true),
    ] {
        let data = samples(count, steady);
        for width in WIDTHS {
            good &= picture(platform, frame, (name, width), &data, line(width));
        }
    }
    #[cfg(feature = "curve")]
    {
        // 9 segments of 8 pieces each.
        let data = samples(10, false);
        for width in WIDTHS {
            good &= picture(platform, frame, ("curve-10", width), &data, curve(width));
        }
    }
    if good {
        platform.print(format_args!("DONE"));
    }
    good
}
