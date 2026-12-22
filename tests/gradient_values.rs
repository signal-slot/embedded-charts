//! The colours that gradients return, and the fields that `Theme` fills.
//!
//! `color_at` and `color_at_distance` pick the colour of one stop. The
//! `interpolated_*` functions (feature `color-support`) blend the two stops
//! around a position. The blended values expected here are cut off, not
//! rounded, to whole RGB565 steps; the documentation only says "blended", so
//! that last step is the present behaviour.

use embedded_charts::style::{GradientDirection, LinearGradient, RadialGradient, Theme};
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

/// Checks a blended function, given as "stops and position to colour", so that
/// both gradient types get the same cases.
#[cfg(feature = "color-support")]
fn check_blending(blend: impl Fn(&[(f32, Rgb565)], f32) -> Option<Rgb565>) {
    let check = |stops: &[(f32, Rgb565)], cases: &[(f32, Rgb565)]| {
        for &(position, expected) in cases {
            assert_eq!(
                blend(stops, position),
                Some(expected),
                "stops {stops:?} at {position}"
            );
        }
    };

    // Three stops, each segment blends its own two colours
    check(
        &[(0.0, R), (0.5, G), (1.0, B)],
        &[
            (0.0, R),
            (0.25, Rgb565::new(15, 31, 0)),
            (0.5, G),
            (0.75, Rgb565::new(0, 31, 15)),
            (1.0, B),
        ],
    );

    // Two stops at several positions
    check(
        &[(0.0, R), (1.0, B)],
        &[
            (0.0, R),
            (0.25, Rgb565::new(23, 0, 7)),
            (0.5, Rgb565::new(15, 0, 15)),
            (0.75, Rgb565::new(7, 0, 23)),
            (1.0, B),
        ],
    );

    // Stops inside the range: exact hits, before the first, after the last
    check(
        &[(0.2, R), (0.8, B)],
        &[
            (-1.0, R),
            (0.0, R),
            (0.1, R),
            (0.2, R),
            (0.5, Rgb565::new(15, 0, 15)),
            (0.8, B),
            (0.9, B),
            (1.0, B),
            (2.0, B),
        ],
    );
    check(
        &[(0.2, R), (0.5, G), (0.8, B)],
        &[(0.1, R), (0.2, R), (0.5, G), (0.8, B), (0.9, B)],
    );
}

// Case 1
#[cfg(feature = "color-support")]
#[test]
fn linear_blends_between_the_surrounding_stops() {
    check_blending(|stops, position| linear(stops).interpolated_color_at(position));
}

// Case 2
#[cfg(feature = "color-support")]
#[test]
fn radial_blends_between_the_surrounding_stops() {
    check_blending(|stops, distance| radial(stops).interpolated_color_at_distance(distance));
}

// Case 3
#[test]
fn radial_color_at_distance_picks_the_nearer_stop() {
    let gradient = radial(&[(0.0, R), (0.5, G), (1.0, B)]);

    assert_eq!(gradient.color_at_distance(0.2), Some(R));
    assert_eq!(gradient.color_at_distance(0.3), Some(G));
    assert_eq!(gradient.color_at_distance(0.8), Some(B));

    // Exactly half way: the documented result depends on `color-support`
    let half_way = if cfg!(feature = "color-support") {
        G
    } else {
        R
    };
    assert_eq!(gradient.color_at_distance(0.25), Some(half_way));
}

// Case 4
//
// With only two stops, a gradient that kept them in the wrong order would still
// return the right colour at 0.0, because the search falls back to the line
// through the first and last stop. NaN returns the first stop's colour, and a
// third stop gives the order a visible effect, so both are checked as well.
#[test]
fn linear_stops_added_out_of_order_are_sorted() {
    let two = linear(&[(1.0, B), (0.0, R)]);
    assert_eq!(two.color_at(0.0), Some(R));
    assert_eq!(two.color_at(f32::NAN), Some(R));
    #[cfg(feature = "color-support")]
    assert_eq!(two.interpolated_color_at(0.0), Some(R));

    let three = linear(&[(1.0, B), (0.0, R), (0.5, G)]);
    assert_eq!(three.color_at(0.0), Some(R));
    assert_eq!(three.color_at(0.5), Some(G));
    assert_eq!(three.color_at(1.0), Some(B));
}

#[test]
fn radial_stops_added_out_of_order_are_sorted() {
    let two = radial(&[(1.0, B), (0.0, R)]);
    assert_eq!(two.color_at_distance(0.0), Some(R));
    assert_eq!(two.color_at_distance(f32::NAN), Some(R));
    #[cfg(feature = "color-support")]
    assert_eq!(two.interpolated_color_at_distance(0.0), Some(R));

    let three = radial(&[(1.0, B), (0.0, R), (0.5, G)]);
    assert_eq!(three.color_at_distance(0.0), Some(R));
    assert_eq!(three.color_at_distance(0.5), Some(G));
    assert_eq!(three.color_at_distance(1.0), Some(B));
}

// Case 5
#[test]
fn linear_color_at_after_the_last_stop_is_the_last_color() {
    let gradient = linear(&[(0.2, R), (0.8, B)]);

    assert_eq!(gradient.color_at(0.9), Some(B));
}

#[test]
fn radial_color_at_distance_after_the_last_stop_is_the_last_color() {
    let gradient = radial(&[(0.2, R), (0.8, B)]);

    assert_eq!(gradient.color_at_distance(0.9), Some(B));
}

// Case 6
#[test]
fn gradient_needs_two_stops_to_be_valid() {
    let mut line = linear(&[]);
    let mut circle = radial(&[]);
    assert!(!line.is_valid());
    assert!(!circle.is_valid());

    line.add_stop(0.0, R).unwrap();
    circle.add_stop(0.0, R).unwrap();
    assert!(!line.is_valid());
    assert!(!circle.is_valid());

    line.add_stop(1.0, B).unwrap();
    circle.add_stop(1.0, B).unwrap();
    assert!(line.is_valid());
    assert!(circle.is_valid());
}

// Case 7
//
// The documentation does not say which of two stops at the same position comes
// first. This records the present behaviour: they keep their insertion order,
// so the one added first is the colour at that position.
#[test]
fn stops_at_the_same_position_keep_their_insertion_order() {
    let stops = [(0.0, R), (0.5, G), (0.5, B)];
    let line = linear(&stops);
    let circle = radial(&stops);

    assert_eq!(line.color_at(0.5), Some(G));
    assert_eq!(circle.color_at_distance(0.5), Some(G));
    #[cfg(feature = "color-support")]
    {
        assert_eq!(line.interpolated_color_at(0.5), Some(G));
        assert_eq!(circle.interpolated_color_at_distance(0.5), Some(G));
    }
}

// Case 8

/// All fields of a theme, in declaration order: background, primary,
/// secondary, text, grid, accent, success, warning, error
fn fields(theme: &Theme<Rgb565>) -> [Rgb565; 9] {
    [
        theme.background,
        theme.primary,
        theme.secondary,
        theme.text,
        theme.grid,
        theme.accent,
        theme.success,
        theme.warning,
        theme.error,
    ]
}

const BACKGROUND: Rgb565 = Rgb565::BLACK;
const PRIMARY: Rgb565 = Rgb565::RED;
const SECONDARY: Rgb565 = Rgb565::GREEN;
const TEXT: Rgb565 = Rgb565::WHITE;
const GRID: Rgb565 = Rgb565::BLUE;

/// The fields of the theme built from the five colours above: accent and
/// success start as primary, warning and error as secondary
const BASE: [Rgb565; 9] = [
    BACKGROUND, PRIMARY, SECONDARY, TEXT, GRID, PRIMARY, PRIMARY, SECONDARY, SECONDARY,
];

fn base_theme() -> Theme<Rgb565> {
    Theme::new(BACKGROUND, PRIMARY, SECONDARY, TEXT, GRID)
}

#[test]
fn theme_new_puts_each_color_in_its_field() {
    assert_eq!(fields(&base_theme()), BASE);
}

#[test]
fn theme_with_methods_change_only_their_own_field() {
    let cases = [
        (5, base_theme().with_accent(Rgb565::CYAN), Rgb565::CYAN),
        (
            6,
            base_theme().with_success(Rgb565::MAGENTA),
            Rgb565::MAGENTA,
        ),
        (7, base_theme().with_warning(Rgb565::YELLOW), Rgb565::YELLOW),
        (
            8,
            base_theme().with_error(Rgb565::CSS_ORANGE),
            Rgb565::CSS_ORANGE,
        ),
    ];

    for (index, theme, color) in cases {
        let mut expected = BASE;
        expected[index] = color;
        assert_eq!(fields(&theme), expected, "field {index}");
    }
}
