//! Draws every chart type, axes, grid, legend and dashboard into a display
//! that fails on its N-th drawing call, and prints what the library returned.
//! See `README.md` for the lines; `check.sh` judges them.
#![no_std]
#![forbid(unsafe_code)]

use core::fmt::{self, Debug, Write};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

mod cases;

// The build stops when a feature does not select the backend of its name.
#[cfg(feature = "floating-point")]
const _: fn() -> embedded_charts::math::FloatingPointBackend = embedded_charts::math::Math::backend;
#[cfg(feature = "integer-math")]
const _: fn() -> embedded_charts::math::IntegerBackend = embedded_charts::math::Math::backend;

const WIDTH: u32 = 160;
const HEIGHT: u32 = 120;
/// Pixels of the frame buffer [`run`] draws into.
pub const PIXELS: usize = (WIDTH * HEIGHT) as usize;

/// A fault for `check.sh --self-test`, chosen at build time.
const FAULT: Option<&str> = option_env!("DRAW_FAIL_FAULT");

fn fault(name: &str) -> bool {
    matches!(FAULT, Some(f) if f == name)
}

/// The error of [`Display`].
#[derive(Debug)]
pub struct BusError;

/// Counts the drawing calls and returns an error from call `fail_at` (from 1),
/// which draws nothing. Every other call draws into the frame, the later ones
/// too: a swallowed error is not hidden by a second one.
pub struct Display<'a> {
    frame: &'a mut [u16; PIXELS],
    calls: usize,
    fail_at: Option<usize>,
}

impl Display<'_> {
    fn call(&mut self) -> Result<(), BusError> {
        self.calls += 1;
        if self.fail_at == Some(self.calls) {
            Err(BusError)
        } else {
            Ok(())
        }
    }

    fn set(&mut self, p: Point, color: Rgb565) {
        if (0..WIDTH as i32).contains(&p.x) && (0..HEIGHT as i32).contains(&p.y) {
            self.frame[p.y as usize * WIDTH as usize + p.x as usize] = color.into_storage();
        }
    }
}

impl OriginDimensions for Display<'_> {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

// `fill_contiguous`, `fill_solid` and `clear` are implemented, as display
// drivers do, so each counts as one call and not as a `draw_iter`.
impl DrawTarget for Display<'_> {
    type Color = Rgb565;
    type Error = BusError;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), BusError>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.call()?;
        for Pixel(p, color) in pixels {
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), BusError>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.call()?;
        for (p, color) in area.points().zip(colors) {
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), BusError> {
        self.call()?;
        for p in area.intersection(&self.bounding_box()).points() {
            self.set(p, color);
        }
        Ok(())
    }

    fn clear(&mut self, color: Rgb565) -> Result<(), BusError> {
        self.call()?;
        self.frame.fill(color.into_storage());
        Ok(())
    }
}

/// The frame buffer and the output of one run.
struct Run<'a> {
    frame: &'a mut [u16; PIXELS],
    out: &'a mut dyn Write,
    cases: usize,
}

/// One drawing into an empty frame.
struct Drawing<E> {
    result: Result<(), E>,
    calls: usize,
    sum: u32,
    lit: usize,
}

impl Run<'_> {
    fn drawing<E>(
        &mut self,
        fail_at: Option<usize>,
        draw: &impl Fn(&mut Display<'_>) -> Result<(), E>,
    ) -> Drawing<E> {
        self.frame.fill(0);
        let mut display = Display {
            frame: self.frame,
            calls: 0,
            fail_at,
        };
        let result = draw(&mut display);
        let calls = display.calls;
        // FNV-1a over the pixels, low byte first.
        let sum = self
            .frame
            .iter()
            .flat_map(|p| p.to_le_bytes())
            .fold(0x811c_9dc5_u32, |h, b| {
                (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
            });
        let lit = self.frame.iter().filter(|&&p| p != 0).count();
        Drawing {
            result,
            calls,
            sum,
            lit,
        }
    }

    /// Counts the calls of a successful drawing, then fails the first, a
    /// middle and the last one, drawing into a working display after each.
    fn case<E: Debug>(
        &mut self,
        name: &str,
        draw: impl Fn(&mut Display<'_>) -> Result<(), E>,
    ) -> fmt::Result {
        if name == "heatmap" && fault("missing") {
            return Ok(());
        }
        if name == "gauge" && cfg!(target_os = "none") {
            if fault("panic") {
                panic!("injected by the self-test");
            }
            #[allow(clippy::empty_loop)]
            if fault("hang") {
                loop {}
            }
        }
        // A draw function that drops the display's error.
        let swallow = name == "bar" && fault("swallow");
        let draw = |display: &mut Display<'_>| {
            let result = draw(display);
            if swallow {
                Ok(())
            } else {
                result
            }
        };

        let first = self.drawing(None, &draw);
        let k = first.calls;
        write!(self.out, "REF name={name} K={k} result=")?;
        write_result(self.out, &first.result)?;
        writeln!(self.out, " sum={:08x} lit={}", first.sum, first.lit)?;

        for (pos, n) in [("first", 1), ("middle", k.div_ceil(2)), ("last", k)] {
            let failed = self.drawing(Some(n), &draw);
            let mut again = self.drawing(None, &draw);
            if name == "pie" && pos == "middle" {
                if fault("redraw") {
                    again.sum ^= 1;
                }
                if fault("differ") && cfg!(target_os = "none") {
                    again.sum ^= 1;
                }
            }
            write!(self.out, "FAILAT name={name} pos={pos} K={k} N={n} result=")?;
            write_result(self.out, &failed.result)?;
            // `-1`: the drawing never got as far as call N.
            let after = failed.calls as isize - n as isize;
            write!(self.out, " after={}", after.max(-1))?;
            write!(self.out, " redraw=")?;
            write_result(self.out, &again.result)?;
            writeln!(self.out, " sum={:08x}", again.sum)?;
        }
        self.cases += 1;
        Ok(())
    }
}

fn write_result<E: Debug>(out: &mut dyn Write, result: &Result<(), E>) -> fmt::Result {
    match result {
        Ok(()) => out.write_str("Ok"),
        Err(e) => write!(out, "Err({e:?})"),
    }
}

/// Runs every case. The only error is one of `out`.
pub fn run(frame: &mut [u16; PIXELS], out: &mut dyn Write) -> fmt::Result {
    let backend = if cfg!(feature = "integer-math") {
        "integer-math"
    } else {
        "floating-point"
    };
    writeln!(out, "START backend={backend}")?;
    let mut run = Run {
        frame,
        out,
        cases: 0,
    };
    cases::all(&mut run)?;
    writeln!(run.out, "END cases={}", run.cases)
}
