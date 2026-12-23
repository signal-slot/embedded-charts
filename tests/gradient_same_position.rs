//! Gradients whose stops all share one position are a hard edge: the first
//! colour up to and including that position, the last colour after it.

use embedded_charts::style::{GradientDirection, LinearGradient, RadialGradient};
#[cfg(feature = "color-support")]
use embedded_charts::style::{GradientInterpolation, RadialGradientInterpolation};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

const R: Rgb565 = Rgb565::RED;
const G: Rgb565 = Rgb565::GREEN;
const B: Rgb565 = Rgb565::BLUE;

fn linear(stops: &[(f32, Rgb565)]) -> LinearGradient<Rgb565> {
    let mut gradient = LinearGradient::new(GradientDirection::Horizontal);
    for &(position, color) in stops {
        gradient.add_stop(position, color).unwrap();
    }
    gradient
}

fn radial(stops: &[(f32, Rgb565)]) -> RadialGradient<Rgb565> {
    let mut gradient = RadialGradient::new(Point::zero());
    for &(position, color) in stops {
        gradient.add_stop(position, color).unwrap();
    }
    gradient
}

/// Stops, then `(lookup position, expected colour)` pairs
type Case = (&'static [(f32, Rgb565)], &'static [(f32, Rgb565)]);

const SHARED: &[Case] = &[
    (
        &[(0.5, R), (0.5, B)],
        &[(0.0, R), (0.1, R), (0.5, R), (0.9, B), (1.0, B), (2.0, B)],
    ),
    (
        &[(0.5, R), (0.5, G), (0.5, B)],
        &[(0.1, R), (0.5, R), (0.9, B)],
    ),
    (&[(0.0, R), (0.0, B)], &[(-1.0, R), (0.0, R), (0.1, B)]),
    (&[(1.0, R), (1.0, B)], &[(0.9, R), (1.0, R), (2.0, R)]),
];

/// Control: stops at different positions, away from the half-way points
const DISTINCT: &[Case] = &[(
    &[(0.2, R), (0.8, B)],
    &[(0.0, R), (0.2, R), (0.8, B), (0.9, B), (1.0, B)],
)];

fn check(lookup: impl Fn(&[(f32, Rgb565)], f32) -> Option<Rgb565>) {
    for &(stops, lookups) in SHARED.iter().chain(DISTINCT) {
        for &(position, expected) in lookups {
            assert_eq!(
                lookup(stops, position),
                Some(expected),
                "stops {stops:?} at {position}"
            );
        }
    }
}

#[test]
fn linear_color_at() {
    check(|stops, position| linear(stops).color_at(position));
}

#[test]
fn radial_color_at_distance() {
    check(|stops, distance| radial(stops).color_at_distance(distance));
}

#[cfg(feature = "color-support")]
#[test]
fn linear_interpolated_color_at() {
    check(|stops, position| linear(stops).interpolated_color_at(position));
}

#[cfg(feature = "color-support")]
#[test]
fn radial_interpolated_color_at_distance() {
    check(|stops, distance| radial(stops).interpolated_color_at_distance(distance));
}
