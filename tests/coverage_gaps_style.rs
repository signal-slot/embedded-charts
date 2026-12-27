//! Gradient stop errors and lookups on a gradient without stops.

use embedded_charts::error::ChartError;
use embedded_charts::style::gradient::{
    GradientDirection, LinearGradient, RadialGradient, MAX_GRADIENT_STOPS,
};
use embedded_graphics::{
    pixelcolor::{Rgb565, RgbColor},
    prelude::Point,
};

#[test]
fn a_stop_outside_0_to_1_is_refused() {
    let mut linear = LinearGradient::<Rgb565>::new(GradientDirection::Horizontal);
    let mut radial = RadialGradient::<Rgb565>::new(Point::zero());
    for position in [-0.1, 1.1, f32::NAN, f32::INFINITY] {
        assert_eq!(
            linear.add_stop(position, Rgb565::RED),
            Err(ChartError::InvalidConfiguration),
            "linear {position}"
        );
        assert_eq!(
            radial.add_stop(position, Rgb565::RED),
            Err(ChartError::InvalidConfiguration),
            "radial {position}"
        );
    }
    // No stop was added.
    assert_eq!(linear.color_at(0.5), None);
    assert_eq!(radial.color_at_distance(0.5), None);
}

#[test]
fn a_full_gradient_refuses_another_stop() {
    let mut linear = LinearGradient::<Rgb565>::new(GradientDirection::Horizontal);
    let mut radial = RadialGradient::<Rgb565>::new(Point::zero());
    for _ in 0..MAX_GRADIENT_STOPS {
        linear.add_stop(0.5, Rgb565::RED).unwrap();
        radial.add_stop(0.5, Rgb565::RED).unwrap();
    }
    assert_eq!(
        linear.add_stop(0.5, Rgb565::BLUE),
        Err(ChartError::MemoryFull)
    );
    assert_eq!(
        radial.add_stop(0.5, Rgb565::BLUE),
        Err(ChartError::MemoryFull)
    );
}
