//! Checks the anti-aliasing pixel helpers against hand-drawn pixels.

mod common;

use common::aa_pixels::*;
use embedded_graphics::{
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::{Circle, PrimitiveStyle, Rectangle},
};

const BG: Rgb565 = Rgb565::BLACK;
const FG: Rgb565 = Rgb565::WHITE;

fn mid() -> Rgb565 {
    Rgb565::new(15, 31, 15)
}

#[test]
fn collects_pixels_and_counts_blended() {
    let mut d = aa_display();
    Pixel(Point::new(1, 1), FG).draw(&mut d).unwrap();
    Pixel(Point::new(2, 1), mid()).draw(&mut d).unwrap();
    Pixel(Point::new(3, 1), BG).draw(&mut d).unwrap();
    // Overdraw is allowed.
    Pixel(Point::new(1, 1), FG).draw(&mut d).unwrap();
    // Out of bounds is allowed.
    Pixel(Point::new(500, 500), FG).draw(&mut d).unwrap();

    let px = drawn_pixels(&d);
    assert_eq!(px.len(), 3);
    assert!(px.contains(&(Point::new(2, 1), mid())));
    assert_eq!(count_blended(&d, BG, FG), 1);
}

#[test]
fn between_checks_channels_with_tolerance() {
    assert!(is_between(mid(), BG, FG, 0));
    assert!(is_between(mid(), FG, BG, 0));
    assert!(!is_between(
        Rgb565::new(15, 31, 31),
        Rgb565::new(0, 0, 0),
        Rgb565::new(31, 63, 20),
        0
    ));
    assert!(is_between(
        Rgb565::new(15, 31, 22),
        Rgb565::new(0, 0, 0),
        Rgb565::new(31, 63, 20),
        2
    ));

    let mut d = aa_display();
    Pixel(Point::new(4, 4), mid()).draw(&mut d).unwrap();
    assert!(pixel_is_between(&d, Point::new(4, 4), BG, FG, 0));
    assert!(!pixel_is_between(&d, Point::new(5, 5), BG, FG, 0)); // undrawn
}

#[test]
fn disc_check_accepts_solid_circle_and_rejects_faults() {
    let mut d = aa_display();
    Circle::new(Point::new(10, 10), 21)
        .into_styled(PrimitiveStyle::with_fill(FG))
        .draw(&mut d)
        .unwrap();
    // Centre of a 21px circle at (10,10) is (20.5, 20.5).
    assert_eq!(check_disc(&d, (20.5, 20.5), 10.0, FG), Ok(()));

    // A hole in the interior is detected.
    Pixel(Point::new(20, 20), BG).draw(&mut d).unwrap();
    assert!(check_disc(&d, (20.5, 20.5), 10.0, FG).is_err());

    // A stray pixel far outside is detected.
    let mut d = aa_display();
    Circle::new(Point::new(10, 10), 21)
        .into_styled(PrimitiveStyle::with_fill(FG))
        .draw(&mut d)
        .unwrap();
    Pixel(Point::new(40, 40), mid()).draw(&mut d).unwrap();
    assert!(check_disc(&d, (20.5, 20.5), 10.0, FG).is_err());
}

#[test]
fn rect_check_detects_blended_edge() {
    let rect = Rectangle::new(Point::new(5, 5), Size::new(10, 8));
    let mut d = aa_display();
    rect.into_styled(PrimitiveStyle::with_fill(FG))
        .draw(&mut d)
        .unwrap();
    assert_eq!(check_solid_rect(&d, rect, FG), Ok(()));

    Pixel(Point::new(5, 7), mid()).draw(&mut d).unwrap();
    let err = check_solid_rect(&d, rect, FG).unwrap_err();
    assert!(err.contains("edge"), "{err}");

    let mut d = aa_display();
    rect.into_styled(PrimitiveStyle::with_fill(FG))
        .draw(&mut d)
        .unwrap();
    Pixel(Point::new(8, 8), mid()).draw(&mut d).unwrap();
    let err = check_solid_rect(&d, rect, FG).unwrap_err();
    assert!(err.contains("interior"), "{err}");
}
