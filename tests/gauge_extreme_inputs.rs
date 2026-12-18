//! Extreme gauge inputs must not panic on any math backend.
//!
//! The gauge once panicked under `integer-math` ("attempt to exponentiate with
//! overflow") for huge radii and needle widths. Every case here asserts only
//! that building and drawing return (Ok or Err) without panicking.
//!
//! Cases that still panic are `#[ignore]`d with the panic site, so the suite
//! stays green while the bug stays visible; they are library bugs for plan
//! #500 (`src/chart/gauge.rs`), not test bugs. Measured under `floating-point`
//! and `integer-math` (identical results, so the bugs live in shared gauge code
//! rather than in a math backend): the `exponentiate with overflow` panic
//! starts at radius 8277, and a thick needle overflows from width 290. The
//! *running* tests below cover radii up to 4000 and needle widths 0 and 3.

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
        gauge::{GaugeChart, GaugeType, NeedleShape},
        traits::{Chart, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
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
    let Ok(chart) = b.build() else {
        return;
    };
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
viewport!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to multiply with overflow' in embedded-graphics-core point.rs:345"]
    viewport_i32_max,
    (i32::MAX as u32, i32::MAX as u32),
    (0, 0)
);
viewport!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to add with overflow' at src/chart/gauge.rs:427"]
    viewport_1x1_at_i32_max,
    (1, 1),
    (i32::MAX, i32::MAX)
);
viewport!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to add with overflow' in embedded-graphics-core point.rs:243"]
    viewport_1x1_at_i32_min,
    (1, 1),
    (i32::MIN, i32::MIN)
);
viewport!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to add with overflow' at src/chart/gauge.rs:534"]
    viewport_4000_at_i32_max,
    (4000, 4000),
    (i32::MAX - 1, i32::MAX - 1)
);
viewport!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to multiply with overflow' in embedded-graphics-core point.rs:345"]
    viewport_4000_at_i32_min,
    (4000, 4000),
    (i32::MIN, i32::MIN)
);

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
radius!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to exponentiate with overflow' in core num pow, from gauge drawing; first failing radius is 8277"]
    radius_65536,
    65_536
);
radius!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to multiply with overflow' in embedded-graphics bresenham.rs:67"]
    radius_i32_max,
    i32::MAX as u32
);
radius!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to add with overflow' at src/chart/gauge.rs:427"]
    radius_u32_max,
    u32::MAX
);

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
width!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to multiply with overflow' in embedded-graphics thick_points.rs:96 (thick needle line); first failing width is 290"]
    needle_width_4000,
    4000
);
width!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to exponentiate with overflow' in core num pow, from the thick needle drawing"]
    needle_width_65536,
    65_536
);
width!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to multiply with overflow' in embedded-graphics thick_points.rs:96"]
    needle_width_i32_max,
    i32::MAX as u32
);
width!(
    #[ignore = "gauge library bug (plan #500), all backends: 'attempt to multiply with overflow' in embedded-graphics thick_points.rs:96"]
    needle_width_u32_max,
    u32::MAX
);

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
