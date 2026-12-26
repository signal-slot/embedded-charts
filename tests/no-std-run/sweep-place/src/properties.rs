//! Properties that need no stored value and no second machine. Host only.
//!
//! - `translated`: a chart drawn through `translated(d)` is the picture of the
//!   chart drawn directly, moved by `d`.
//! - `moved`: it is also the picture that the chart draws directly into a
//!   viewport that is moved by `d`.
//! - `clipped`: a chart drawn through `clipped(area)` is the full picture inside
//!   `area`, and nothing outside.
//!
//! For each property and chart type there is a line `PROPERTY <property> <chart
//! type> cases=<n> drawn=<cases that drew something to compare> failed=<n>`, and
//! before it `FAILED <property> <chart type> <case> <what>` for each failure.
//! `OUTSIDE <chart type> cases=<n> outside=<cases> pixels=<most in one case>`
//! counts the cases that draw outside their own viewport; that is a report, not
//! a failure.

extern crate std;

use crate::{
    backend, cases,
    frame::UNTOUCHED,
    place::{part, Placement},
    rng::Rng,
    CASES, FAMILIES, SEED,
};
use core::{convert::Infallible, fmt};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};
use std::{format, string::String, vec, vec::Vec};

/// Pixels around the viewport that are recorded too: more than any chart here
/// draws outside it (the largest radius is 40).
const BORDER: u32 = 64;

/// A window of the plane, anywhere.
struct Canvas {
    window: Rectangle,
    pixels: Vec<u16>,
    /// Pixels drawn outside the window.
    dropped: u32,
}

impl Canvas {
    fn new(window: Rectangle) -> Self {
        Self {
            window,
            pixels: vec![UNTOUCHED; (window.size.width * window.size.height) as usize],
            dropped: 0,
        }
    }

    /// Every pixel of the window with its position.
    fn iter(&self) -> impl Iterator<Item = (Point, u16)> + '_ {
        self.window.points().zip(self.pixels.iter().copied())
    }

    fn drawn(&self) -> bool {
        self.pixels.iter().any(|&p| p != UNTOUCHED)
    }
}

impl Dimensions for Canvas {
    fn bounding_box(&self) -> Rectangle {
        self.window
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            if self.window.contains(p) {
                let at = p - self.window.top_left;
                let index = at.y as usize * self.window.size.width as usize + at.x as usize;
                self.pixels[index] = RawU16::from(color).into_inner();
            } else {
                self.dropped += 1;
            }
        }
        Ok(())
    }
}

/// `None` if both give the same result and the same pixels, position by position
/// in their windows; else what differs. `want` gives the expected pixel.
fn difference(
    results: (&str, &str),
    want: impl Iterator<Item = (Point, u16)>,
    got: &Canvas,
) -> Option<String> {
    if results.0 != results.1 {
        return Some(format!("result {} instead of {}", results.1, results.0));
    }
    let wrong: Vec<_> = want
        .zip(got.iter())
        .filter(|((_, a), (_, b))| a != b)
        .collect();
    let ((from, a), (at, b)) = wrong.first()?;
    Some(format!(
        "{} pixels, first at ({}, {}): {b:04x} instead of {a:04x} at ({}, {})",
        wrong.len(),
        at.x,
        at.y,
        from.x,
        from.y
    ))
}

/// The outcome of one property for one case.
struct Outcome {
    /// Whether there was a pixel to compare.
    drawn: bool,
    failure: Option<String>,
}

struct Report {
    outcomes: [Outcome; 3],
    /// Pixels outside the viewport.
    outside: u32,
}

const PROPERTIES: [&str; 3] = ["translated", "moved", "clipped"];

fn check(family: u32, case: u32) -> Report {
    let viewport = Placement::new(family, case).viewport;
    let rng = &mut Rng::new(SEED, family + 2000, case);
    let window = Rectangle::new(
        viewport.top_left - Point::new_equal(BORDER as i32),
        viewport.size + Size::new_equal(2 * BORDER),
    );
    let draw =
        |at: Rectangle, target: &mut Canvas| format!("{:?}", cases::draw(family, case, at, target));

    let mut full = Canvas::new(window);
    let full_result = draw(viewport, &mut full);

    let limit = rng.pick(&[5, 100, 1_000, 100_000]);
    let d = Point::new(rng.int(-limit, limit), rng.int(-limit, limit));
    let mut through = Canvas::new(window.translate(d));
    let through_result = format!(
        "{:?}",
        cases::draw(family, case, viewport, &mut through.translated(d))
    );
    let mut moved = Canvas::new(window.translate(d));
    let moved_result = draw(viewport.translate(d), &mut moved);

    let area = part(viewport, rng);
    let mut clipped = Canvas::new(window);
    if cfg!(feature = "fault-property") && (family, case) == (0, 1) {
        // Any property must be able to fail: something outside the area.
        clipped.pixels[0] = !UNTOUCHED;
    }
    let clipped_result = format!(
        "{:?}",
        cases::draw(family, case, viewport, &mut clipped.clipped(&area))
    );
    let cut_drawn = full
        .iter()
        .any(|(p, color)| area.contains(p) && color != UNTOUCHED);
    let cut = |(p, color)| (p, if area.contains(p) { color } else { UNTOUCHED });

    Report {
        outcomes: [
            Outcome {
                drawn: full.drawn(),
                failure: difference((&full_result, &through_result), full.iter(), &through),
            },
            Outcome {
                drawn: full.drawn(),
                failure: difference((&moved_result, &through_result), moved.iter(), &through),
            },
            Outcome {
                drawn: cut_drawn,
                failure: difference(
                    (&full_result, &clipped_result),
                    full.iter().map(cut),
                    &clipped,
                ),
            },
        ],
        outside: full.dropped
            + full
                .iter()
                .map(|(p, color)| u32::from(color != UNTOUCHED && !viewport.contains(p)))
                .sum::<u32>(),
    }
}

/// Tests every case.
///
/// # Errors
///
/// Only those of `out`.
pub fn run(out: &mut impl fmt::Write) -> fmt::Result {
    writeln!(out, "BEGIN seed={SEED} backend={}", backend())?;
    for (family, name) in (0..).zip(FAMILIES) {
        let reports: Vec<_> = (0..CASES).map(|case| check(family, case)).collect();
        for (i, property) in PROPERTIES.iter().enumerate() {
            let (mut drawn, mut failed) = (0, 0);
            for (case, report) in reports.iter().enumerate() {
                let outcome = &report.outcomes[i];
                drawn += u32::from(outcome.drawn);
                if let Some(what) = &outcome.failure {
                    failed += 1;
                    writeln!(out, "FAILED {property} {name} {case} {what}")?;
                }
            }
            writeln!(
                out,
                "PROPERTY {property} {name} cases={CASES} drawn={drawn} failed={failed}"
            )?;
        }
        writeln!(
            out,
            "OUTSIDE {name} cases={CASES} outside={} pixels={}",
            reports.iter().filter(|r| r.outside > 0).count(),
            reports.iter().map(|r| r.outside).max().unwrap_or(0)
        )?;
    }
    writeln!(out, "END")
}
