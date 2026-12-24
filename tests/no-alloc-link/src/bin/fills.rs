//! No-alloc link guard (issue #50): gradient and pattern fills.
//!
//! Queries linear and radial gradients and every pattern type from
//! `black_box` inputs, then fills rectangles with them on the shared Rgb565
//! null target. The lookups are called through `black_box` function pointers
//! so that LTO keeps them as symbols of their own.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{NullTarget, H, W};
use core::hint::black_box;
use embedded_charts::render::ChartRenderer;
use embedded_charts::style::{
    FillStyle, GradientDirection, GradientInterpolation, LinearGradient, PatternFill, PatternType,
    RadialGradient, RadialGradientInterpolation,
};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::Rgb565,
    primitives::Rectangle,
};

type Linear = LinearGradient<Rgb565>;
type Radial = RadialGradient<Rgb565>;

/// Folds an optional colour into the running result.
fn fold(acc: u32, color: Option<Rgb565>) -> u32 {
    use embedded_graphics::pixelcolor::raw::{RawData, RawU16};
    let raw = color.map_or(u32::MAX, |c| u32::from(RawU16::from(c).into_inner()));
    acc.rotate_left(5).wrapping_add(raw)
}

fn rgb() -> Rgb565 {
    Rgb565::new(black_box(25), black_box(12), black_box(4))
}

fn rect() -> Rectangle {
    black_box(Rectangle::new(Point::new(2, 3), Size::new(W - 4, H - 6)))
}

fn linear(mut acc: u32, target: &mut NullTarget) -> u32 {
    let color_at: fn(&Linear, f32) -> Option<Rgb565> = black_box(Linear::color_at);
    let blended: fn(&Linear, f32) -> Option<Rgb565> = black_box(Linear::interpolated_color_at);

    let directions = black_box([
        GradientDirection::Horizontal,
        GradientDirection::Vertical,
        GradientDirection::Diagonal,
        GradientDirection::ReverseDiagonal,
    ]);
    for direction in directions {
        let Ok(mut gradient) = Linear::simple(rgb(), Rgb565::new(2, 50, 20), direction) else {
            continue;
        };
        acc = acc.wrapping_add(u32::from(gradient.add_stop(black_box(0.4), rgb()).is_ok()));
        acc = acc.wrapping_add(gradient.stop_count() as u32);

        let position = black_box(0.7);
        acc = fold(acc, color_at(&gradient, position));
        acc = fold(acc, blended(&gradient, position));

        let _ = ChartRenderer::draw_linear_gradient_rect_rgb565(rect(), &gradient, target);
        let style = FillStyle::linear_gradient(gradient);
        let _ = ChartRenderer::draw_filled_rectangle(rect(), black_box(&style), target);
    }
    acc
}

fn radial(mut acc: u32, target: &mut NullTarget) -> u32 {
    let color_at: fn(&Radial, f32) -> Option<Rgb565> = black_box(Radial::color_at_distance);
    let blended: fn(&Radial, f32) -> Option<Rgb565> =
        black_box(Radial::interpolated_color_at_distance);

    let center = black_box(Point::new(50, 40));
    if let Ok(mut gradient) = Radial::simple(rgb(), Rgb565::new(1, 8, 30), center) {
        acc = acc.wrapping_add(u32::from(gradient.add_stop(black_box(0.6), rgb()).is_ok()));
        acc = acc.wrapping_add(u32::from(gradient.is_valid()));

        let distance = black_box(0.3);
        acc = fold(acc, color_at(&gradient, distance));
        acc = fold(acc, blended(&gradient, distance));

        let _ = ChartRenderer::draw_radial_gradient_rect_rgb565(rect(), &gradient, target);
        let style = FillStyle::radial_gradient(gradient);
        let _ = ChartRenderer::draw_filled_rectangle(rect(), black_box(&style), target);
    }
    acc
}

fn patterns(mut acc: u32, target: &mut NullTarget) -> u32 {
    let is_foreground: fn(&PatternFill<Rgb565>, i32, i32) -> bool =
        black_box(PatternFill::is_foreground);

    let (spacing, width) = (black_box(6), black_box(2));
    let types = black_box([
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
    for pattern in types {
        let fill = PatternFill::new(rgb(), Rgb565::new(0, 3, 9), pattern);
        let (x, y) = (black_box(-7), black_box(11));
        acc = acc.wrapping_add(u32::from(is_foreground(&fill, x, y)));
        acc = fold(acc, Some(fill.color_at(y, x)));

        let style = FillStyle::pattern(fill);
        let _ = ChartRenderer::draw_filled_rectangle(rect(), black_box(&style), target);
    }
    acc
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut target = NullTarget::new();
    let mut acc = 0;
    acc = linear(acc, &mut target);
    acc = radial(acc, &mut target);
    acc = patterns(acc, &mut target);

    black_box(acc.wrapping_add(target.checksum()));
    loop {
        core::hint::spin_loop();
    }
}
