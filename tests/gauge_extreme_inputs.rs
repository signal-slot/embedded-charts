//! Extreme gauge inputs must not panic on any math backend.
//!
//! The gauge once panicked under `integer-math` ("attempt to exponentiate with
//! overflow") for huge radii and needle widths. A value range that is not finite
//! or is empty must be rejected by `build()`; every other case must build, and
//! its draw must return (Ok or Err) without panicking.
//!
//! The extreme viewport, radius and needle-width cases once panicked
//! (overflow in `src/chart/gauge.rs`, in embedded-graphics point arithmetic,
//! Bresenham and thick-line code, and an `exponentiate with overflow` from
//! radius 8277 / needle width 290 on); plan #500 fixed them, so every case
//! runs.

#![cfg(all(
    feature = "gauge",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig},
        GaugeChart, GaugeType, NeedleShape,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::ChartError,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Draw target that discards pixels but reports a configurable size.
struct Sink {
    size: Size,
}

impl OriginDimensions for Sink {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for Sink {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        // Consume the iterator without storing anything.
        pixels.into_iter().for_each(drop);
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn try_draw(
    gt: GaugeType,
    shape: NeedleShape,
    radius: u32,
    length: f32,
    width: u32,
    range: Option<(f32, f32)>,
    value: f32,
    size: (u32, u32),
    origin: (i32, i32),
) {
    let mut b = GaugeChart::<Rgb565>::builder()
        .gauge_type(gt)
        .radius(radius)
        .needle_style(shape, Rgb565::BLUE, length, width)
        .add_threshold_zone(-1.0e9, 1.0e9, Rgb565::RED);
    if let Some((lo, hi)) = range {
        b = b.value_range(lo, hi);
    }
    let result = b.build();
    if range.is_some_and(|(lo, hi)| !lo.is_finite() || !hi.is_finite() || lo == hi) {
        assert!(matches!(result, Err(ChartError::InvalidConfiguration)));
        return;
    }
    let chart = result.unwrap();
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    let _ = data.push(Point2D::new(0.0, value));
    let mut sink = Sink {
        size: Size::new(size.0, size.1),
    };
    let area = Rectangle::new(Point::new(origin.0, origin.1), Size::new(size.0, size.1));
    let _ = chart.draw(&data, &ChartConfig::default(), area, &mut sink);
}

const TYPES: [GaugeType; 4] = [
    GaugeType::Semicircle,
    GaugeType::ThreeQuarter,
    GaugeType::FullCircle,
    GaugeType::Custom {
        start_angle: -1.0e6,
        end_angle: 1.0e6,
    },
];
const SHAPES: [NeedleShape; 3] = [NeedleShape::Line, NeedleShape::Arrow, NeedleShape::Pointer];

/// Run `f` for every gauge type and needle shape.
fn each(f: impl Fn(GaugeType, NeedleShape)) {
    for gt in TYPES {
        for shape in SHAPES {
            f(gt, shape);
        }
    }
}

macro_rules! viewport {
    ($(#[$m:meta])* $name:ident, $size:expr, $origin:expr) => {
        #[test]
        $(#[$m])*
        fn $name() {
            each(|gt, shape| try_draw(gt, shape, 50, 0.8, 3, None, 50.0, $size, $origin));
        }
    };
}
viewport!(viewport_1x1, (1, 1), (0, 0));
viewport!(viewport_0x0, (0, 0), (0, 0));
viewport!(viewport_4000x4000, (4000, 4000), (0, 0));
viewport!(viewport_i32_max, (i32::MAX as u32, i32::MAX as u32), (0, 0));
viewport!(viewport_1x1_at_i32_max, (1, 1), (i32::MAX, i32::MAX));
viewport!(viewport_1x1_at_i32_min, (1, 1), (i32::MIN, i32::MIN));
viewport!(
    viewport_4000_at_i32_max,
    (4000, 4000),
    (i32::MAX - 1, i32::MAX - 1)
);
viewport!(viewport_4000_at_i32_min, (4000, 4000), (i32::MIN, i32::MIN));

macro_rules! radius {
    ($(#[$m:meta])* $name:ident, $r:expr) => {
        #[test]
        $(#[$m])*
        fn $name() {
            each(|gt, shape| try_draw(gt, shape, $r, 0.8, 3, None, 50.0, (320, 240), (0, 0)));
        }
    };
}
radius!(radius_0, 0);
radius!(radius_4000, 4000);
radius!(radius_65536, 65_536);
radius!(radius_i32_max, i32::MAX as u32);
radius!(radius_u32_max, u32::MAX);

macro_rules! width {
    ($(#[$m:meta])* $name:ident, $w:expr) => {
        #[test]
        $(#[$m])*
        fn $name() {
            each(|gt, shape| try_draw(gt, shape, 100, 0.8, $w, None, 50.0, (320, 240), (0, 0)));
        }
    };
}
width!(needle_width_0, 0);
width!(needle_width_4000, 4000);
width!(needle_width_65536, 65_536);
width!(needle_width_i32_max, i32::MAX as u32);
width!(needle_width_u32_max, u32::MAX);

macro_rules! length {
    ($(#[$m:meta])* $name:ident, $l:expr) => {
        #[test]
        $(#[$m])*
        fn $name() {
            each(|gt, shape| try_draw(gt, shape, 100, $l, 3, None, 50.0, (320, 240), (0, 0)));
        }
    };
}
length!(needle_length_zero, 0.0);
length!(needle_length_negative, -1.0);
length!(needle_length_1e9, 1.0e9);
length!(needle_length_max, f32::MAX);
length!(needle_length_min, f32::MIN);
length!(needle_length_nan, f32::NAN);
length!(needle_length_inf, f32::INFINITY);
length!(needle_length_neg_inf, f32::NEG_INFINITY);

macro_rules! value {
    ($(#[$m:meta])* $name:ident, $v:expr) => {
        #[test]
        $(#[$m])*
        fn $name() {
            each(|gt, shape| try_draw(gt, shape, 100, 0.8, 3, None, $v, (320, 240), (0, 0)));
        }
    };
}
value!(value_neg_1e9, -1.0e9);
value!(value_1e9, 1.0e9);
value!(value_f32_max, f32::MAX);
value!(value_f32_min, f32::MIN);
value!(value_nan, f32::NAN);
value!(value_inf, f32::INFINITY);
value!(value_neg_inf, f32::NEG_INFINITY);

macro_rules! range {
    ($(#[$m:meta])* $name:ident, $r:expr) => {
        #[test]
        $(#[$m])*
        fn $name() {
            for value in [0.0, 50.0, f32::MAX, f32::NAN, f32::INFINITY] {
                each(|gt, shape| {
                    try_draw(gt, shape, 100, 0.8, 3, Some($r), value, (320, 240), (0, 0))
                });
            }
        }
    };
}
range!(range_empty, (0.0, 0.0));
range!(range_reversed, (100.0, 0.0));
range!(range_1e9, (-1.0e9, 1.0e9));
range!(range_f32_extremes, (f32::MIN, f32::MAX));
range!(range_nan, (f32::NAN, f32::NAN));
range!(range_infinite, (f32::NEG_INFINITY, f32::INFINITY));
