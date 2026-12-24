//! The 11 calls in or below `src/axes/linear.rs` that overflow `i32`, each with
//! its correct result (from plain geometry) and the wrong result it gives at
//! `faea42e`. See README.md. No allocator, no `std`.
#![no_std]

mod display;

use core::fmt::{self, Write};
use core::hint::black_box;

use display::Display;
use embedded_charts::axes::{
    traits::{Axis, AxisRenderer},
    AxisOrientation, AxisPosition, DefaultAxisRenderer, LinearAxis,
};
use embedded_charts::style::LineStyle;
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

/// The calls are numbered 1 to `CALLS`.
pub const CALLS: u32 = 11;
/// Deliberate overflow in this crate.
pub const PROBE_OWN: u32 = 0;
/// Deliberate overflow in a dependency (`embedded-graphics-core`).
pub const PROBE_DEPENDENCY: u32 = 12;

/// What a call gave.
enum Got {
    Coordinate(i32),
    Value(f32),
    Picture { lit: u32, ok: bool },
}

impl fmt::Display for Got {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Got::Coordinate(v) => write!(f, "{v}"),
            Got::Value(v) => write!(f, "{v}"),
            Got::Picture { lit, ok } => {
                write!(f, "{lit} lit pixels, {}", if ok { "Ok" } else { "Err" })
            }
        }
    }
}

fn axis(min: f32, max: f32, orientation: AxisOrientation) -> LinearAxis<f32, Rgb565> {
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    LinearAxis::new(min, max, orientation, position)
        .show_ticks(false)
        .show_labels(false)
}

fn horizontal() -> LinearAxis<f32, Rgb565> {
    axis(0.0, 10.0, AxisOrientation::Horizontal)
}

fn vertical() -> LinearAxis<f32, Rgb565> {
    axis(0.0, 10.0, AxisOrientation::Vertical)
}

fn view(left: i32, top: i32, width: u32, height: u32) -> Rectangle {
    black_box(Rectangle::new(
        Point::new(left, top),
        Size::new(width, height),
    ))
}

fn draw(f: impl FnOnce(&mut Display) -> bool) -> Got {
    let mut display = Display::new();
    let ok = f(&mut display);
    Got::Picture {
        lit: display.lit(),
        ok,
    }
}

fn tick(x: i32, y: i32, orientation: AxisOrientation) -> Got {
    draw(|d| {
        DefaultAxisRenderer::<Rgb565>::new()
            .draw_tick(
                black_box(Point::new(x, y)),
                black_box(1),
                orientation,
                &LineStyle::solid(Rgb565::WHITE),
                d,
            )
            .is_ok()
    })
}

fn label(at: i32) -> Got {
    draw(|d| {
        DefaultAxisRenderer::<Rgb565>::new()
            .draw_label("0", black_box(Point::new(at, at)), d)
            .is_ok()
    })
}

fn call(n: u32) -> Got {
    match n {
        1 => Got::Coordinate(vertical().transform_value(black_box(-1e12), view(0, 0, 128, 64))),
        2 => Got::Coordinate(horizontal().transform_value(black_box(1e12), view(1, 0, 128, 64))),
        3 => Got::Coordinate(
            axis(1.0, 1.0, AxisOrientation::Horizontal)
                .transform_value(black_box(1.0), view(i32::MAX, 0, 2, 2)),
        ),
        4 => Got::Value(horizontal().inverse_transform(black_box(i32::MIN), view(1, 0, 128, 64))),
        5 => draw(|d| horizontal().draw(view(0, i32::MAX, 1, 2), d).is_ok()),
        6 => draw(|d| horizontal().draw(view(i32::MAX, 0, 128, 64), d).is_ok()),
        7 => draw(|d| vertical().draw(view(0, i32::MAX, 128, 64), d).is_ok()),
        8 => tick(5, i32::MAX, AxisOrientation::Horizontal),
        9 => tick(i32::MIN, 5, AxisOrientation::Vertical),
        10 => label(i32::MAX),
        11 => label(i32::MIN),
        _ => unreachable!(),
    }
}

/// The correct result in words.
fn expected(n: u32) -> &'static str {
    match n {
        1 => "a y below the viewport, > 63",
        2 => "an x right of the viewport, > 128",
        3 => "not left of the viewport, x = 2147483647",
        4 => "-169093200 (+-200)",
        _ => "0 lit pixels, Ok",
    }
}

fn is_correct(n: u32, got: &Got) -> bool {
    match (n, got) {
        (1, &Got::Coordinate(y)) => y > 63,
        (2, &Got::Coordinate(x)) => x > 128,
        (3, &Got::Coordinate(x)) => x == i32::MAX,
        // (coordinate - left) / (width - 1) * (max - min) + min
        (4, &Got::Value(v)) => (-169_093_400.0..=-169_093_000.0).contains(&v),
        (_, &Got::Picture { lit, ok }) => lit == 0 && ok,
        _ => false,
    }
}

/// The wrong result at `faea42e` in a build without overflow checks. Calls 5, 10
/// and 11 look right there and fail only with the checks on.
fn is_known_wrong(n: u32, got: &Got) -> bool {
    match (n, got) {
        (1, &Got::Coordinate(y)) => y == -2_147_483_585,
        (2 | 3, &Got::Coordinate(x)) => x == i32::MIN,
        (4, &Got::Value(v)) => (169_093_000.0..=169_093_400.0).contains(&v),
        (6, &Got::Picture { lit, ok }) => lit == 256 && ok,
        (7 | 9, &Got::Picture { lit, ok }) => lit == 128 && ok,
        (8, &Got::Picture { lit, ok }) => lit == 64 && ok,
        _ => false,
    }
}

/// The file whose overflow is the known fault of call `n`.
fn known_file(n: u32) -> &'static str {
    match n {
        10 => "src/text/text.rs",
        11 => "src/geometry/point.rs",
        _ => "src/axes/linear.rs",
    }
}

/// Runs call or probe `n` and writes its lines. A panic ends in [`report_panic`].
pub fn report(n: u32, out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "backend={}",
        core::any::type_name_of_val(&embedded_charts::math::Math::backend())
    )?;
    match n {
        PROBE_OWN => {
            let sum = black_box(i32::MAX) + black_box(1);
            writeln!(out, "probe {n} no panic: {sum}")
        }
        PROBE_DEPENDENCY => {
            let area = view(i32::MAX - 1, 0, 10, 1);
            let both = area.intersection(&area);
            writeln!(out, "probe {n} no panic: {}", black_box(both).size.width)
        }
        _ => {
            let got = call(n);
            let verdict = if is_correct(n, &got) {
                "OK"
            } else if is_known_wrong(n, &got) {
                "WRONG"
            } else {
                "UNEXPECTED"
            };
            writeln!(
                out,
                "call {n:02} {verdict} got {got}; correct: {}",
                expected(n)
            )
        }
    }
}

/// Writes the line of a call or probe that panicked.
pub fn report_panic(
    n: u32,
    file: &str,
    line: u32,
    message: &dyn fmt::Display,
    out: &mut impl Write,
) -> fmt::Result {
    // Cut the checkout or registry directory off the path.
    let short = match file.find("embedded-graphics") {
        Some(at) => &file[at..],
        None => file.find("src/").map_or(file, |at| &file[at..]),
    };
    if n == PROBE_OWN || n == PROBE_DEPENDENCY {
        return writeln!(out, "probe {n} panicked at {short}:{line}: {message}");
    }
    let mut text = Buffer::default();
    write!(text, "{message}")?;
    let known = file.ends_with(known_file(n)) && text.as_str().contains("overflow");
    let verdict = if known { "WRONG" } else { "UNEXPECTED" };
    writeln!(
        out,
        "call {n:02} {verdict} panics at {short}:{line}: {}; correct: {}",
        text.as_str(),
        expected(n)
    )
}

/// The start of a panic message, without an allocator.
struct Buffer {
    bytes: [u8; 96],
    len: usize,
}

impl Default for Buffer {
    fn default() -> Self {
        Self {
            bytes: [0; 96],
            len: 0,
        }
    }
}

impl Buffer {
    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("?")
    }
}

impl Write for Buffer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            let end = self.len + c.len_utf8();
            if end > self.bytes.len() {
                break;
            }
            c.encode_utf8(&mut self.bytes[self.len..end]);
            self.len = end;
        }
        Ok(())
    }
}
