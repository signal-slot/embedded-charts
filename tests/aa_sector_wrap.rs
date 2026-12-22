//! An anti-aliased slice whose `end_angle` lies many turns below its
//! `start_angle` wraps past 0 like any other.

#![cfg(feature = "anti-aliasing")]

use core::f32::consts::TAU;
use embedded_charts::render::aa::{fill_aa_sector, AntiAlias};
use embedded_graphics::mock_display::MockDisplay;
use embedded_graphics::pixelcolor::Rgb888;
use embedded_graphics::prelude::*;

const CENTER: (f32, f32) = (32.0, 32.0);
const RADIUS: f32 = 20.0;
const TURNS: [f32; 3] = [65.0, 80.0, 1000.0];
/// Start and end of slices narrower and wider than a half turn.
const SLICES: [(f32, f32); 5] = [(0.3, 0.6), (0.5, 2.5), (1.0, 5.5), (2.0, 8.0), (4.0, 4.9)];

/// White-on-black coverage of one sector, 0 to 255 per pixel.
fn coverage(start: f32, end: f32) -> [[u8; 64]; 64] {
    let mut display = MockDisplay::<Rgb888>::new();
    let aa = AntiAlias::over(Rgb888::BLACK);
    let white = Rgb888::WHITE;
    fill_aa_sector(CENTER, RADIUS, 0.0, start, end, white, &aa, &mut display).unwrap();
    core::array::from_fn(|y| {
        core::array::from_fn(|x| {
            display
                .get_pixel(Point::new(x as i32, y as i32))
                .map_or(0, |c| c.r())
        })
    })
}

fn drawn(frame: &[[u8; 64]; 64]) -> usize {
    frame.iter().flatten().filter(|&&v| v > 0).count()
}

/// The levels by which a slice may differ when one of its angles is as
/// large as `angle`: four steps of the `f32` spacing there, moved out to
/// the rim, and one level of rounding.
fn tolerance(angle: f32) -> u8 {
    let spacing = f32::from_bits(angle.abs().to_bits() + 1) - angle.abs();
    (4.0 * spacing * RADIUS * 255.0).ceil() as u8 + 1
}

fn assert_near(got: &[[u8; 64]; 64], want: &[[u8; 64]; 64], allowed: u8, what: &str) {
    for y in 0..64 {
        for x in 0..64 {
            assert!(
                got[y][x].abs_diff(want[y][x]) <= allowed,
                "{what} at ({x}, {y}): {} instead of {}, allowed difference {allowed}",
                got[y][x],
                want[y][x]
            );
        }
    }
}

#[test]
fn start_500_end_0_draws_the_slice_of_the_reduced_angle() {
    let want = coverage(500.0 % TAU, 0.0);
    assert!(drawn(&want) > 500);
    assert_near(&coverage(500.0, 0.0), &want, tolerance(500.0), "500 to 0");
}

#[test]
fn start_many_turns_above_end_draws_the_slice_of_the_reduced_angle() {
    for turns in TURNS {
        for (start, end) in SLICES {
            let far = start + turns * TAU;
            assert_near(
                &coverage(far, end),
                &coverage(start, end),
                tolerance(far),
                &format!("{start} + {turns} turns to {end}"),
            );
        }
    }
}

#[test]
fn end_many_turns_below_start_draws_the_slice_of_the_reduced_angle() {
    for turns in TURNS {
        for (start, end) in SLICES {
            let far = end - turns * TAU;
            assert_near(
                &coverage(start, far),
                &coverage(start, end),
                tolerance(far),
                &format!("{start} to {end} - {turns} turns"),
            );
        }
    }
}

#[test]
fn equal_angles_and_one_turn_back_draw_nothing() {
    for start in [0.0, 1.0, 500.0, 6283.0] {
        assert_eq!(drawn(&coverage(start, start)), 0, "{start}");
    }
    assert_eq!(drawn(&coverage(TAU, 0.0)), 0);
}

#[test]
fn nan_and_infinite_angles_draw_nothing() {
    for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for (start, end) in [(v, 0.0), (0.0, v), (v, v)] {
            assert_eq!(drawn(&coverage(start, end)), 0, "{start} to {end}");
        }
    }
    // Finite angles whose difference is not.
    assert_eq!(drawn(&coverage(f32::MAX, -f32::MAX)), 0);
}

#[test]
fn huge_angles_return_and_stay_inside_the_disc() {
    let disc = coverage(0.0, TAU);
    for v in [1.0e7, 3.0e9, 1.0e20, f32::MAX] {
        for (start, end) in [(v, 0.0), (0.0, -v), (v, 1.0), (-v, v), (v, -v / 2.0)] {
            let got = coverage(start, end);
            for y in 0..64 {
                for x in 0..64 {
                    assert!(got[y][x] <= disc[y][x], "{start} to {end} at ({x}, {y})");
                }
            }
        }
    }
}
