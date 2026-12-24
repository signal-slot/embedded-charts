//! Draws every chart type, the axes, the grid and the legend with five
//! embedded-graphics colour types into a 128x64 frame, and writes one line per
//! case. The host program and the emulator image both call [`run`].
//!
//! `CustomChart` is left out: it has no draw method.
#![no_std]

use core::fmt::{self, Write};

use embedded_charts::prelude::PixelColor;
use embedded_graphics::{
    pixelcolor::{BinaryColor, Gray4, Gray8, IntoStorage, Rgb565, Rgb888, RgbColor, WebColors},
    prelude::*,
    primitives::Rectangle,
};

mod cases;

/// Frame width in pixels.
pub const WIDTH: u32 = 128;
/// Frame height in pixels.
pub const HEIGHT: u32 = 64;
const PIXELS: usize = (WIDTH * HEIGHT) as usize;

/// A deliberate fault, to prove that `check.sh` notices it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Draw as intended.
    None,
    /// Change one pixel of one case.
    Change,
    /// Leave one case out.
    Missing,
    /// Panic at one case.
    Panic,
    /// Never finish one case.
    Hang,
}

/// The case the faults act on.
const FAULTY: (&str, &str) = ("bar", "gray4");

/// A colour type under test. Its default is black (`Off` for `BinaryColor`),
/// which the frame is cleared to unless a case picks another paper.
pub(crate) trait Colour:
    PixelColor + From<Rgb565> + From<Rgb888> + Into<Rgb888> + Default + 'static
{
    const NAME: &'static str;
    /// The main colour of the data.
    const INK: Self;
    /// A colour for what borders on `INK`; the background on `BinaryColor`.
    const SECOND: Self;
    /// A third colour; `On` on `BinaryColor`.
    const THIRD: Self;

    /// The value the colour is stored as.
    fn raw(self) -> u32;
}

macro_rules! colour {
    ($type:ty, $name:literal, $ink:expr, $second:expr, $third:expr) => {
        impl Colour for $type {
            const NAME: &'static str = $name;
            const INK: Self = $ink;
            const SECOND: Self = $second;
            const THIRD: Self = $third;

            fn raw(self) -> u32 {
                u32::from(self.into_storage())
            }
        }
    };
}

colour!(
    BinaryColor,
    "binary",
    BinaryColor::On,
    BinaryColor::Off,
    BinaryColor::On
);
colour!(
    Gray4,
    "gray4",
    Gray4::new(15),
    Gray4::new(10),
    Gray4::new(5)
);
colour!(
    Gray8,
    "gray8",
    Gray8::new(255),
    Gray8::new(170),
    Gray8::new(85)
);
colour!(
    Rgb565,
    "rgb565",
    Rgb565::WHITE,
    Rgb565::CSS_ORANGE,
    Rgb565::CSS_STEEL_BLUE
);
colour!(
    Rgb888,
    "rgb888",
    Rgb888::WHITE,
    Rgb888::CSS_ORANGE,
    Rgb888::CSS_STEEL_BLUE
);

/// The frame buffer; pixels outside it are dropped.
pub(crate) struct Frame<C> {
    pixels: [C; PIXELS],
    paper: C,
}

impl<C: Colour> Frame<C> {
    fn new() -> Self {
        Self {
            pixels: [C::default(); PIXELS],
            paper: C::default(),
        }
    }

    /// Clears the frame to `paper`; [`Self::lit`] counts against it.
    pub(crate) fn clear_to(&mut self, paper: C) {
        self.pixels = [paper; PIXELS];
        self.paper = paper;
    }

    /// FNV-1a over the raw value of every pixel, four bytes each.
    fn checksum(&self) -> u32 {
        self.pixels
            .iter()
            .flat_map(|c| c.raw().to_le_bytes())
            .fold(0x811c_9dc5, |hash, byte| {
                (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
            })
    }

    /// Pixels that are not the cleared colour.
    fn lit(&self) -> usize {
        let paper = self.paper.raw();
        self.pixels.iter().filter(|c| c.raw() != paper).count()
    }
}

impl<C> OriginDimensions for Frame<C> {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl<C: Colour> DrawTarget for Frame<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        let area = Rectangle::new(Point::zero(), self.size());
        for Pixel(p, c) in pixels {
            if area.contains(p) {
                self.pixels[(p.y as u32 * WIDTH + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
}

/// Draws every case of one colour type and returns how many lines it wrote.
fn run_colour<C: Colour>(out: &mut dyn Write, fault: Fault) -> Result<usize, fmt::Error> {
    let mut written = 0;
    for &(name, draw) in cases::all::<C>() {
        let faulty = (name, C::NAME) == FAULTY;
        if faulty && fault == Fault::Missing {
            continue;
        }
        if faulty && fault == Fault::Panic {
            panic!("injected");
        }
        if faulty && fault == Fault::Hang {
            loop {
                core::hint::spin_loop();
            }
        }

        let mut frame = Frame::<C>::new();
        let result = draw(&mut frame);
        if faulty && fault == Fault::Change {
            // The top left pixel: from black to ink or back.
            let first = &mut frame.pixels[0];
            *first = if *first == C::default() {
                C::INK
            } else {
                C::default()
            };
        }
        write!(out, "CASE {name} {} ", C::NAME)?;
        match result {
            Ok(()) => write!(out, "ok")?,
            Err(e) => write!(out, "err({e:?})")?,
        }
        writeln!(out, " fnv={:08x} lit={}", frame.checksum(), frame.lit())?;
        written += 1;
    }
    Ok(written)
}

/// Draws every case with every colour type: a `BACKEND` line, one `CASE` line
/// each, and `END <number of cases>`.
pub fn run(out: &mut dyn Write, fault: Fault) -> fmt::Result {
    writeln!(
        out,
        "BACKEND {} std={}",
        embedded_charts::config::math_backend(),
        embedded_charts::config::has_std()
    )?;
    let written = run_colour::<BinaryColor>(out, fault)?
        + run_colour::<Gray4>(out, fault)?
        + run_colour::<Gray8>(out, fault)?
        + run_colour::<Rgb565>(out, fault)?
        + run_colour::<Rgb888>(out, fault)?;
    writeln!(out, "END {written}")
}
