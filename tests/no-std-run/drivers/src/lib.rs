//! Draws the charts of the two board examples through the published `ssd1306`
//! and `mipidsi` drivers onto a simulated bus, decodes what the drivers send
//! into the picture on the panel, and compares it with the same charts drawn
//! into a plain frame. The host program and the emulator image both call
//! [`run`].
#![no_std]

use core::fmt::{self, Write};

use embedded_graphics::{
    pixelcolor::{BinaryColor, IntoStorage, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

pub mod bus;
pub mod examples;
pub mod oled;
pub mod report;
pub mod tft;

use bus::{Bus, DataPin, I2cBus, NoDelay, ResetPin, SpiBus};
use oled::Oled;
use tft::Tft;

/// A deliberate fault, to prove that `check.sh` notices it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Draw as intended.
    None,
    /// Change one pixel of the SSD1306's memory.
    Change,
    /// Leave one picture out.
    Missing,
    /// Send the ST7789 a command it does not have.
    Unknown,
    /// Panic at one picture.
    Panic,
    /// Never finish one picture.
    Hang,
}

/// A frame buffer without driver and bus; pixels outside it are dropped.
#[derive(Clone)]
struct Plain<C, const W: usize, const N: usize>([C; N]);

type PlainOled = Plain<BinaryColor, { oled::WIDTH }, { oled::WIDTH * oled::HEIGHT }>;
type PlainTft = Plain<Rgb565, { tft::WIDTH }, { tft::WIDTH * tft::HEIGHT }>;

impl<C: PixelColor, const W: usize, const N: usize> Plain<C, W, N> {
    fn blank(colour: C) -> Self {
        Self([colour; N])
    }

    fn at(&self, x: usize, y: usize) -> C {
        self.0[y * W + x]
    }
}

impl<C, const W: usize, const N: usize> OriginDimensions for Plain<C, W, N> {
    fn size(&self) -> Size {
        Size::new(W as u32, (N / W) as u32)
    }
}

impl<C: PixelColor, const W: usize, const N: usize> DrawTarget for Plain<C, W, N> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        let area = Rectangle::new(Point::zero(), self.size());
        for Pixel(p, colour) in pixels {
            if area.contains(p) {
                self.0[p.y as usize * W + p.x as usize] = colour;
            }
        }
        Ok(())
    }
}

/// Writes `fnv=` (FNV-1a over each pixel's value, two bytes each) and `lit=`
/// (pixels that are not black) of a picture.
fn write_sum(
    out: &mut dyn Write,
    (width, height): (usize, usize),
    pixel: &dyn Fn(usize, usize) -> u16,
) -> fmt::Result {
    let (mut hash, mut lit) = (0x811c_9dc5u32, 0u32);
    for y in 0..height {
        for x in 0..width {
            let value = pixel(x, y);
            lit += u32::from(value != 0);
            for byte in value.to_le_bytes() {
                hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
            }
        }
    }
    write!(out, "fnv={hash:08x} lit={lit}")
}

/// Names the first pixel in which the panel and the plain frame differ.
fn write_difference(
    out: &mut dyn Write,
    (panel_name, name): (&str, &str),
    (width, height): (usize, usize),
    panel: &dyn Fn(usize, usize) -> u16,
    plain: &dyn Fn(usize, usize) -> u16,
) -> fmt::Result {
    let mut different = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .filter(|&(x, y)| panel(x, y) != plain(x, y));
    if let Some((x, y)) = different.next() {
        writeln!(
            out,
            "PIXELS {panel_name} {name} differ={} first={x},{y} panel={:04x} plain={:04x}",
            different.count() + 1,
            panel(x, y),
            plain(x, y)
        )?;
    }
    Ok(())
}

/// Collects the first error of the closures that write.
fn note(result: &mut fmt::Result, new: fmt::Result) {
    *result = result.and(new);
}

fn run_ssd1306(out: &mut dyn Write, fault: Fault) -> fmt::Result {
    const SIZE: (usize, usize) = (oled::WIDTH, oled::HEIGHT);
    let mut result = Ok(());

    let mut frame = PlainOled::blank(BinaryColor::Off);
    let mut frames = [frame.clone(), frame.clone(), frame.clone()];
    let mut next = 0;
    examples::ssd1306_charts(&mut frame, |name, frame| {
        note(&mut result, write!(out, "PLAIN ssd1306 {name} "));
        let pixel = |x, y| u16::from(frame.at(x, y).is_on());
        note(&mut result, write_sum(out, SIZE, &pixel));
        note(&mut result, writeln!(out));
        frames[next].0 = frame.0;
        next += 1;
    });

    let bus = Bus::new(Oled::new());
    let mut display = examples::ssd1306_display(I2cBus(&bus));
    let traffic = bus.take_traffic();
    writeln!(
        out,
        "SETUP ssd1306 transactions={} bytes={} undocumented={}",
        traffic.transactions,
        traffic.bytes,
        bus.panel.borrow().report.undocumented_values()
    )?;
    let mut next = 0;
    examples::ssd1306_charts(&mut display, |name, display| {
        display.flush().unwrap();
        let mut panel = bus.panel.borrow_mut();
        if name == "bar" && fault == Fault::Change {
            panel.flip(5);
        }
        panel.check_visible();
        let traffic = bus.take_traffic();
        let pixel = |x, y| u16::from(panel.lit(x, y));
        let plain = |x, y| u16::from(frames[next].at(x, y).is_on());
        note(&mut result, write!(out, "PANEL ssd1306 {name} "));
        note(&mut result, write_sum(out, SIZE, &pixel));
        note(
            &mut result,
            writeln!(
                out,
                " transactions={} bytes={}",
                traffic.transactions, traffic.bytes
            ),
        );
        note(
            &mut result,
            write_difference(out, ("ssd1306", name), SIZE, &pixel, &plain),
        );
        next += 1;
    });
    writeln!(out, "PROBLEMS ssd1306 {}", bus.panel.borrow().report)?;
    result
}

fn run_st7789(out: &mut dyn Write, fault: Fault) -> fmt::Result {
    const SIZE: (usize, usize) = (tft::WIDTH, tft::HEIGHT);
    let mut result = Ok(());

    let mut frame = PlainTft::blank(Rgb565::BLACK);
    let mut frames = [frame.clone(), frame.clone(), frame.clone(), frame.clone()];
    let mut next = 0;
    examples::st7789_charts(&mut frame, |name, frame| {
        note(&mut result, write!(out, "PLAIN st7789 {name} "));
        let pixel = |x, y| frame.at(x, y).into_storage();
        note(&mut result, write_sum(out, SIZE, &pixel));
        note(&mut result, writeln!(out));
        frames[next].0 = frame.0;
        next += 1;
    });

    let bus = Bus::new(Tft::new());
    let mut buffer = [0u8; 512];
    let mut display = examples::st7789_display(
        SpiBus(&bus),
        DataPin(&bus),
        ResetPin(&bus),
        &mut buffer,
        NoDelay,
    );
    let traffic = bus.take_traffic();
    writeln!(
        out,
        "SETUP st7789 transactions={} bytes={} undocumented={}",
        traffic.transactions,
        traffic.bytes,
        bus.panel.borrow().report.undocumented_values()
    )?;
    let mut next = 0;
    examples::st7789_charts(&mut display, |name, _| {
        let mut panel = bus.panel.borrow_mut();
        panel.check_visible();
        let traffic = bus.take_traffic();
        next += 1;
        if name == "line+bar" {
            match fault {
                Fault::Missing => return,
                Fault::Panic => panic!("injected"),
                Fault::Hang => loop {
                    core::hint::spin_loop();
                },
                Fault::Unknown => {
                    panel.set_data(false);
                    panel.byte(0xff);
                }
                Fault::None | Fault::Change => {}
            }
        }
        let pixel = |x, y| panel.colour(x, y);
        let plain = |x, y| frames[next - 1].at(x, y).into_storage();
        note(&mut result, write!(out, "PANEL st7789 {name} "));
        note(&mut result, write_sum(out, SIZE, &pixel));
        note(
            &mut result,
            writeln!(
                out,
                " transactions={} bytes={} off_glass={}",
                traffic.transactions, traffic.bytes, panel.off_glass
            ),
        );
        note(
            &mut result,
            write_difference(out, ("st7789", name), SIZE, &pixel, &plain),
        );
    });
    writeln!(out, "PROBLEMS st7789 {}", bus.panel.borrow().report)?;
    result
}

/// Draws every picture on both panels and into plain frames: a `BACKEND` line,
/// `PLAIN`, `SETUP`, `PANEL` and `PROBLEMS` lines per controller, a `PIXELS` line
/// for a picture that differs, and `END`.
pub fn run(out: &mut dyn Write, fault: Fault) -> fmt::Result {
    writeln!(
        out,
        "BACKEND {} std={}",
        embedded_charts::config::math_backend(),
        embedded_charts::config::has_std()
    )?;
    run_ssd1306(out, fault)?;
    run_st7789(out, fault)?;
    writeln!(out, "END")
}
