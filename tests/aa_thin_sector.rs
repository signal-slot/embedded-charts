//! A very thin anti-aliased slice must not show behind its tip, and a very
//! thin opening must not show as a gap on the other side of the centre.

#![cfg(feature = "anti-aliasing")]

use core::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use embedded_charts::render::aa::{fill_aa_sector, AntiAlias};
use embedded_graphics::mock_display::MockDisplay;
use embedded_graphics::pixelcolor::Rgb888;
use embedded_graphics::prelude::*;

const RADIUS: f32 = 25.0;
const CENTERS: [(f32, f32); 3] = [(32.0, 32.0), (31.3, 32.7), (32.5, 32.5)];
const STARTS: [f32; 9] = [
    0.0,
    0.3,
    FRAC_PI_4,
    FRAC_PI_2,
    2.0,
    PI,
    4.0,
    3.0 * FRAC_PI_2,
    5.5,
];
const SWEEPS: [f32; 5] = [0.001, 0.01, 0.05, 0.2, 0.5];

/// White-on-black coverage of one sector, 0 to 255 per pixel.
fn coverage(center: (f32, f32), inner: f32, start: f32, end: f32) -> [[u8; 64]; 64] {
    let mut display = MockDisplay::<Rgb888>::new();
    let aa = AntiAlias::over(Rgb888::BLACK);
    fill_aa_sector(
        center,
        RADIUS,
        inner,
        start,
        end,
        Rgb888::WHITE,
        &aa,
        &mut display,
    )
    .unwrap();
    core::array::from_fn(|y| {
        core::array::from_fn(|x| {
            display
                .get_pixel(Point::new(x as i32, y as i32))
                .map_or(0, |c| c.r())
        })
    })
}

/// Every pixel as `(x, y, along, distance)`: its projection on the screen
/// direction of `angle` and its distance, both from `center`.
fn pixels(center: (f32, f32), angle: f32) -> impl Iterator<Item = (usize, usize, f32, f32)> {
    let (ux, uy) = (angle.cos(), -angle.sin());
    (0..64usize).flat_map(move |y| {
        (0..64usize).map(move |x| {
            let (dx, dy) = (x as f32 - center.0, y as f32 - center.1);
            (x, y, dx * ux + dy * uy, dx.hypot(dy))
        })
    })
}

#[test]
fn thin_slice_does_not_show_behind_its_tip() {
    for center in CENTERS {
        for start in STARTS {
            for sweep in SWEEPS {
                for inner in [0.0, 8.0] {
                    let slice = coverage(center, inner, start, start + sweep);
                    for (x, y, along, _) in pixels(center, start + sweep / 2.0) {
                        // "About one pixel": the backends' directions are
                        // a little off.
                        if along < -1.05 {
                            assert_eq!(
                                slice[y][x], 0,
                                "({x}, {y}), center {center:?}, start {start}, sweep {sweep}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn thin_opening_leaves_no_gap_on_the_far_side() {
    for center in CENTERS {
        for start in STARTS {
            for opening in SWEEPS {
                for inner in [0.0, 8.0] {
                    let rest = coverage(center, inner, start, start + TAU - opening);
                    for (x, y, along, distance) in pixels(center, start - opening / 2.0) {
                        let in_band =
                            distance <= RADIUS - 0.6 && (inner == 0.0 || distance >= inner + 0.6);
                        if along < -1.05 && in_band {
                            assert_eq!(
                                rest[y][x], 255,
                                "({x}, {y}), center {center:?}, start {start}, opening {opening}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn thin_slice_and_the_rest_add_up_to_the_disc() {
    for center in CENTERS {
        for start in STARTS {
            for sweep in SWEEPS {
                let slice = coverage(center, 0.0, start, start + sweep);
                let rest = coverage(center, 0.0, start + sweep, start);
                for (x, y, _, distance) in pixels(center, start) {
                    if distance <= RADIUS - 0.6 {
                        let sum = i32::from(slice[y][x]) + i32::from(rest[y][x]);
                        assert!(
                            (sum - 255).abs() <= 2,
                            "({x}, {y}), center {center:?}, start {start}, sweep {sweep}: {sum}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn thin_slice_is_still_drawn_ahead_of_its_tip() {
    for start in STARTS {
        let sweep = 0.01;
        let slice = coverage((32.0, 32.0), 0.0, start, start + sweep);
        let ahead: u32 = pixels((32.0, 32.0), start + sweep / 2.0)
            .filter(|&(_, _, along, _)| along > 1.0)
            .map(|(x, y, _, _)| u32::from(slice[y][x]))
            .sum();
        // A faint line along the radius, at least 5 pixels' worth.
        assert!(ahead > 255 * 5, "start {start}: {ahead}");
    }
}
