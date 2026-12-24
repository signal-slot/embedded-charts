//! The fill cases, and what they share with the anti-aliased ones: each
//! function makes its input from the generator and draws it.

use crate::{
    frame::{Frame, HEIGHT, WIDTH},
    rng::Rng,
};
use embedded_charts::{
    prelude::*,
    render::ChartRenderer,
    style::{
        ColorInterpolation, GradientDirection, LinearGradient, PatternFill, PatternType,
        RadialGradient,
    },
};

/// Draws one case.
pub type Draw = fn(&mut Rng, &mut Frame) -> ChartResult<()>;

/// Gradient and pattern fills, for every maths backend.
pub const FILLS: [(&str, Draw); 6] = [
    ("fill_linear", linear),
    ("fill_linear_blend", linear_blend),
    ("fill_radial", radial),
    ("fill_radial_blend", radial_blend),
    ("fill_pattern", pattern),
    ("fill_palette", palette),
];

/// Any of the 65536 colours.
pub fn color(rng: &mut Rng) -> Rgb565 {
    Rgb565::new(
        rng.uint(0, 31) as u8,
        rng.uint(0, 63) as u8,
        rng.uint(0, 31) as u8,
    )
}

/// The whole frame, or a rectangle that may reach over its edges.
pub fn area(rng: &mut Rng, min: Size) -> Rectangle {
    if rng.one_in(4) {
        return Rectangle::new(Point::zero(), Size::new(WIDTH, HEIGHT));
    }
    Rectangle::new(
        Point::new(rng.int(-20, 60), rng.int(-12, 30)),
        Size::new(rng.uint(min.width, WIDTH), rng.uint(min.height, HEIGHT)),
    )
}

/// Two to eight stops in any order; two may share a position. Half of the
/// gradients reach from 0 to 1.
fn stops(rng: &mut Rng, mut add: impl FnMut(f32, Rgb565) -> ChartResult<()>) -> ChartResult<()> {
    let whole = rng.one_in(2);
    if whole {
        add(0.0, color(rng))?;
        add(1.0, color(rng))?;
    }
    let div = rng.pick(&[4, 7, 100, 1000]);
    for _ in 0..rng.uint(if whole { 0 } else { 2 }, 6) {
        add(rng.real(0, div, div), color(rng))?;
    }
    Ok(())
}

fn linear_gradient(rng: &mut Rng) -> ChartResult<LinearGradient<Rgb565>> {
    let mut gradient = LinearGradient::new(rng.pick(&[
        GradientDirection::Horizontal,
        GradientDirection::Vertical,
        GradientDirection::Diagonal,
        GradientDirection::ReverseDiagonal,
    ]));
    stops(rng, |at, color| gradient.add_stop(at, color))?;
    Ok(gradient)
}

/// The centre is in percent of the rectangle and may lie outside it.
fn radial_gradient(rng: &mut Rng) -> ChartResult<RadialGradient<Rgb565>> {
    let center = Point::new(rng.int(-30, 130), rng.int(-30, 130));
    let mut gradient = RadialGradient::new(center);
    stops(rng, |at, color| gradient.add_stop(at, color))?;
    Ok(gradient)
}

/// The nearest stop's colour, through `FillStyle`.
fn linear(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let fill = FillStyle::linear_gradient(linear_gradient(rng)?);
    ChartRenderer::draw_filled_rectangle(area(rng, Size::new(1, 1)), &fill, frame)?;
    Ok(())
}

/// Blended between the stops.
fn linear_blend(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let gradient = linear_gradient(rng)?;
    let area = area(rng, Size::new(1, 1));
    ChartRenderer::draw_linear_gradient_rect_rgb565(area, &gradient, frame)?;
    Ok(())
}

fn radial(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let fill = FillStyle::radial_gradient(radial_gradient(rng)?);
    ChartRenderer::draw_filled_rectangle(area(rng, Size::new(1, 1)), &fill, frame)?;
    Ok(())
}

fn radial_blend(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let gradient = radial_gradient(rng)?;
    let area = area(rng, Size::new(1, 1));
    ChartRenderer::draw_radial_gradient_rect_rgb565(area, &gradient, frame)?;
    Ok(())
}

/// Half of the cases go through `FillStyle`, which starts the pattern at the
/// rectangle's corner; the others ask for single pixels, also at negative
/// coordinates.
fn pattern(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let (spacing, width) = (rng.uint(0, 17), rng.uint(1, 6));
    let pattern = rng.pick(&[
        PatternType::HorizontalLines { spacing, width },
        PatternType::VerticalLines { spacing, width },
        PatternType::DiagonalLines { spacing, width },
        PatternType::Dots {
            spacing,
            radius: width,
        },
        PatternType::Checkerboard { size: spacing },
        PatternType::CrossHatch { spacing, width },
    ]);
    let fill = PatternFill::new(color(rng), color(rng), pattern);
    let area = area(rng, Size::new(8, 8));
    if rng.one_in(2) {
        ChartRenderer::draw_filled_rectangle(area, &FillStyle::pattern(fill), frame)?;
    } else {
        let origin = Point::new(rng.int(-500, 100), rng.int(-500, 100));
        frame.paint(area, |x, y| fill.color_at(origin.x + x, origin.y + y));
    }
    Ok(())
}

/// The colour list of `ColorInterpolation::gradient` above, single blended
/// colours below.
fn palette(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let colors: [Rgb565; 6] = core::array::from_fn(|_| color(rng));
    let used = &colors[..rng.uint(1, 6) as usize];
    let list = Rgb565::gradient(used, rng.uint(1, 256) as usize);
    let half = Size::new(WIDTH, HEIGHT / 2);
    frame.paint(Rectangle::new(Point::zero(), half), |x, y| {
        list[(y * WIDTH as i32 + x) as usize % list.len()]
    });
    let (from, to) = (color(rng), color(rng));
    let below = Rectangle::new(Point::new(0, HEIGHT as i32 / 2), half);
    let div = rng.int(1, 4096);
    frame.paint(below, |x, y| {
        Rgb565::interpolate(from, to, (y * WIDTH as i32 + x) as f32 / div as f32)
    });
    Ok(())
}
