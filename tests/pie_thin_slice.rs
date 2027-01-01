//! Very thin pie slices: nothing is painted behind the centre, no slice is
//! lost next to other thin ones, and no pixel gets the colour of a slice that
//! is far away from it.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb888, prelude::*, primitives::Rectangle,
};

/// The pie centre, on both axes.
const CENTRE: i32 = 24;
const RADIUS: i32 = 20;

/// Two halves and a slice of about 0.0001 degrees that ends at angle 0.
const HAIR: [f32; 3] = [2_000_000.0, 2_000_000.0, 1.0];

/// The same slice after three quarters and a quarter. The edge between the
/// two halves of [`HAIR`] is the very row left of the centre, and its blended
/// pixels would hide the fault with anti-aliasing.
#[cfg(feature = "anti-aliasing")]
const HAIR_OFF_SEAM: [f32; 3] = [3_000_000.0, 1_000_000.0, 1.0];

/// Four neighbouring slices of 0.1 degrees between two large ones.
#[cfg(feature = "anti-aliasing")]
const FOUR_THIN: [f32; 6] = [90.0, 0.1, 0.1, 0.1, 0.1, 269.6];

/// Draw a pie in which slice `tag` is red and the others are green.
fn draw(values: &[f32], tag: usize, start: f32, anti_alias: bool) -> MockDisplay<Rgb888> {
    let mut colors = [Rgb888::GREEN; 16];
    colors[tag] = Rgb888::RED;
    let builder = PieChart::builder()
        .radius(RADIUS as u32)
        .colors(&colors[..values.len()])
        .start_angle(start)
        .background_color(Rgb888::BLACK);
    #[cfg(feature = "anti-aliasing")]
    let builder = if anti_alias {
        builder.anti_alias(Rgb888::BLACK)
    } else {
        builder
    };
    #[cfg(not(feature = "anti-aliasing"))]
    assert!(!anti_alias);
    let chart: PieChart<Rgb888> = builder.build().unwrap();

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, value) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, *value)).unwrap();
    }

    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    let side = 2 * CENTRE as u32 + 1;
    let viewport = Rectangle::new(Point::zero(), Size::new(side, side));
    chart
        .draw(&data, chart.config(), viewport, &mut display)
        .unwrap();
    display
}

/// The red part of the pixel at (`dx`, `dy`) from the centre, y down.
/// Panics if the pixel is not drawn.
fn red(display: &MockDisplay<Rgb888>, dx: i32, dy: i32) -> u8 {
    display
        .get_pixel(Point::new(CENTRE + dx, CENTRE + dy))
        .unwrap_or_else(|| panic!("({dx}, {dy}) is not drawn"))
        .r()
}

/// The slice lies just below the ray to the right, so the row left of the
/// centre belongs to the other two.
fn assert_nothing_behind_the_centre(values: &[f32], anti_alias: bool) {
    let display = draw(values, 2, 0.0, anti_alias);
    // The outermost pixel is only half covered with anti-aliasing.
    for dx in -(RADIUS - 1)..0 {
        assert_eq!(red(&display, dx, 0), 0, "dx={dx}");
    }
}

// Without anti-aliasing: runs on every maths backend.
#[test]
fn hair_slice_paints_nothing_behind_the_centre() {
    assert_nothing_behind_the_centre(&HAIR, false);
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_hair_slice_paints_nothing_behind_the_centre() {
    assert_nothing_behind_the_centre(&HAIR, true);
    assert_nothing_behind_the_centre(&HAIR_OFF_SEAM, true);
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn pixel_beside_thin_slices_does_not_take_their_colour() {
    // Slice 4 lies near 150 degrees, 60 degrees from the pixel straight
    // above the centre.
    let display = draw(&FOUR_THIN, 4, 60.0, true);
    let red = red(&display, 0, -1);
    assert!(red < 128, "red={red}");
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn each_of_several_thin_slices_is_visible() {
    for tag in 1..=4 {
        let display = draw(&FOUR_THIN, tag, 60.0, true);
        let visible = display
            .bounding_box()
            .points()
            .any(|p| display.get_pixel(p).is_some_and(|color| color.r() > 0));
        assert!(visible, "slice {tag} has no pixel");
    }
}
