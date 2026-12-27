//! Pictures of single axes. See README.md. No allocator, no `std`.
#![no_std]

mod frame;

use core::fmt::{self, Write};

pub use frame::{Frame, HEIGHT, WIDTH};

use embedded_charts::axes::{
    range::{calculate_nice_range, RangeCalculationConfig},
    traits::{Axis, AxisValue},
    AxisOrientation, AxisPosition, AxisStyle, LinearAxis, LinearTickGenerator, TickGenerator,
};
use embedded_charts::math::{Math, Number};
use embedded_charts::style::LineStyle;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Ticks that most axes of the library ask for.
pub const COUNT: usize = 5;

/// Writes which number type and which provider the library uses.
pub fn backend(out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "backend number={} provider={}",
        core::any::type_name::<Number>(),
        core::any::type_name_of_val(&Math::backend())
    )
}

/// Draws one axis with ticks, labels and grid lines and writes its ticks.
/// Values are written as bits too: no rounding of the text can hide a
/// difference between host and target.
fn picture<T: AxisValue>(
    out: &mut impl Write,
    frame: &mut Frame,
    name: &str,
    orientation: AxisOrientation,
    minor: bool,
    (min, max): (T, T),
) -> fmt::Result {
    let mut generator = LinearTickGenerator::new(COUNT);
    if minor {
        generator = generator.with_minor_ticks(1);
    }
    // The axis line, with room for the labels beside it
    let (position, area) = match orientation {
        AxisOrientation::Vertical => (
            AxisPosition::Left,
            Rectangle::new(Point::new(72, 0), Size::new(56, HEIGHT)),
        ),
        AxisOrientation::Horizontal => (
            AxisPosition::Bottom,
            Rectangle::new(Point::new(8, 0), Size::new(112, 44)),
        ),
    };
    let axis: LinearAxis<T, Rgb565> = LinearAxis::new(min, max, orientation, position)
        .with_tick_generator(generator.clone())
        .with_style(AxisStyle::default().with_grid_lines(LineStyle::solid(Rgb565::BLUE)))
        .show_grid(true);
    frame.clear();
    let drawn = axis.draw_grid_lines(area, area, frame).is_ok() && axis.draw(area, frame).is_ok();
    write!(
        out,
        "picture {name} drawn={drawn} lit={} checksum={:08x} ticks",
        frame.lit(),
        frame.checksum()
    )?;
    for tick in &generator.generate_ticks(min, max, 32) {
        if tick.is_major {
            write!(out, " {}/{:08x}", tick.value, tick.value.to_f32().to_bits())?;
        }
    }
    writeln!(out)
}

/// Draws every picture; `show` sees each frame. The same text on the host and
/// in the image.
pub fn pictures(out: &mut impl Write, mut show: impl FnMut(&str, &Frame)) -> fmt::Result {
    use AxisOrientation::{Horizontal, Vertical};

    let frame = &mut Frame::new();
    for (name, orientation, minor, range) in [
        ("n1-45", Vertical, false, (-45.0f32, 45.0)),
        ("n1-45-horizontal", Horizontal, false, (-45.0, 45.0)),
        ("n1-45-minor", Vertical, true, (-45.0, 45.0)),
        ("n1-15.5-24.5", Vertical, false, (15.5, 24.5)),
        ("n3-1e11", Vertical, false, (-1.0000001e11, 0.0)),
        ("n3-2.4e9-2.5e9", Vertical, false, (2.4e9, 2.5e9)),
        ("right-0-100", Vertical, false, (0.0, 100.0)),
    ] {
        picture(out, frame, name, orientation, minor, range)?;
        show(name, frame);
    }
    let range = (-2_000_000_128i32, 2_000_000_128);
    picture(out, frame, "n2-i32", Vertical, false, range)?;
    show("n2-i32", frame);
    for (name, min, max) in [("n4-0-0.39", 0.0, 0.39), ("n4-0.75-0.88", 0.75, 0.88)] {
        let range = calculate_nice_range(min, max, RangeCalculationConfig::default());
        picture(out, frame, name, Vertical, false, range)?;
        show(name, frame);
    }
    Ok(())
}
