//! Windows of 64 samples at growing x or y values, drawn with `LineChart`.
//! See README.md. No allocator, no `std`.
#![no_std]

mod frame;
pub mod pictures;

use core::fmt::{self, Write};

pub use frame::Frame;

use embedded_charts::chart::traits::{Chart, ChartConfig};
use embedded_charts::chart::LineChart;
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::math::{Math, Number};
use embedded_graphics::pixelcolor::Rgb565;

/// Samples in one window.
pub const SAMPLES: u32 = 64;
/// The y shape repeats after this many samples.
const PERIOD: u32 = 16;
/// The y values of a window span 0 to this, above their base.
const PEAK: u32 = 8;
/// Above this, neighbouring integers are no longer different `f32` values.
pub const F32_LIMIT: u32 = 1 << 24;

pub type Series = StaticDataSeries<Point2D, 256>;

/// The axis on which the values grow.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Along {
    X,
    Y,
}

impl fmt::Display for Along {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Along::X => "x",
            Along::Y => "y",
        })
    }
}

/// A triangle wave from 0 to `PEAK`.
fn wave(k: u32) -> u32 {
    let p = k % PERIOD;
    p.min(PERIOD - p)
}

pub struct Painter {
    chart: LineChart<Rgb565>,
    config: ChartConfig<Rgb565>,
    series: Series,
    pub frame: Frame,
}

impl Painter {
    pub fn new() -> Self {
        Self {
            chart: LineChart::new(),
            config: ChartConfig::default(),
            series: Series::new(),
            frame: Frame::new(),
        }
    }

    /// Fills the series with the window whose largest value is `newest`: the
    /// newest sample number on x, or the top of the wave on y.
    pub fn load(&mut self, along: Along, newest: u32) {
        self.series.clear();
        for i in 0..SAMPLES {
            let (x, y) = match along {
                Along::X => {
                    let k = newest + 1 - SAMPLES + i;
                    (k, wave(k))
                }
                Along::Y => (i, newest - PEAK + wave(i)),
            };
            // The series holds 256 points.
            let _ = self.series.push(Point2D::new(x as f32, y as f32));
        }
    }

    /// Draws the loaded window.
    pub fn draw(&mut self) -> bool {
        self.frame.clear();
        self.chart
            .draw(&self.series, &self.config, Frame::area(), &mut self.frame)
            .is_ok()
    }
}

impl Default for Painter {
    fn default() -> Self {
        Self::new()
    }
}

/// The right pictures: the same windows at small values, one per phase of the
/// wave on x, a single one on y.
pub struct References {
    along: Along,
    frames: [Frame; PERIOD as usize],
}

impl References {
    pub fn new(along: Along, painter: &mut Painter) -> Self {
        let frames = core::array::from_fn(|phase| {
            let newest = match along {
                Along::X => SAMPLES + phase as u32,
                Along::Y => PEAK,
            };
            painter.load(along, newest);
            painter.draw();
            painter.frame.clone()
        });
        Self { along, frames }
    }

    pub fn is_right(&self, painter: &mut Painter, newest: u32) -> bool {
        painter.load(self.along, newest);
        painter.draw() && painter.frame == self.frames[(newest % PERIOD) as usize % self.frames()]
    }

    fn frames(&self) -> usize {
        match self.along {
            Along::X => self.frames.len(),
            Along::Y => 1,
        }
    }

    /// One checksum over all reference pictures.
    pub fn checksum(&self) -> u32 {
        self.frames
            .iter()
            .fold(0, |h: u32, f| h.rotate_left(5) ^ f.checksum())
    }
}

/// The first wrong picture for a largest value from `SAMPLES` to `F32_LIMIT + 1`.
/// The windows up to 300 000 and the last 1000 are all drawn; of those between,
/// every `stride`th.
pub fn first_wrong(along: Along, stride: u32, painter: &mut Painter) -> (Option<u32>, u32) {
    let references = References::new(along, painter);
    let mut drawn = 0;
    let mut newest = SAMPLES;
    while newest <= F32_LIMIT + 1 {
        drawn += 1;
        if !references.is_right(painter, newest) {
            return (Some(newest), drawn);
        }
        newest += if (300_000..F32_LIMIT - 1000 - stride).contains(&newest) {
            stride
        } else {
            1
        };
    }
    (None, drawn)
}

/// Writes which number type and which provider the library uses.
pub fn backend(out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "backend number={} provider={}",
        core::any::type_name::<Number>(),
        core::any::type_name_of_val(&Math::backend())
    )
}

/// Largest values on both sides of every known limit.
const PROBES: [u32; 12] = [
    100,
    32_767,
    32_768,
    32_769,
    32_832,
    134_218,
    134_219,
    1_000_000,
    2_147_600,
    F32_LIMIT - 1,
    F32_LIMIT,
    F32_LIMIT + 1,
];

/// Draws the windows of `PROBES`: the same text on the host and in the image.
pub fn probes(painter: &mut Painter, out: &mut impl Write) -> fmt::Result {
    for along in [Along::X, Along::Y] {
        let references = References::new(along, painter);
        for newest in PROBES {
            let right = references.is_right(painter, newest);
            writeln!(
                out,
                "probe {along} {newest} {} lit={} checksum={:08x}",
                if right { "right" } else { "wrong" },
                painter.frame.lit(),
                painter.frame.checksum()
            )?;
        }
    }
    Ok(())
}
