//! Metamorphic tests: moving or rescaling a chart must not change its picture.
//!
//! Every chart draws into a target that records each pixel it is given,
//! including pixels outside the viewport, and four properties are checked
//! without any pinned hashes:
//!
//! - translation: the same viewport size at several positive positions gives
//!   the same picture, shifted;
//! - containment: no pixel is written outside the viewport;
//! - scaling: multiplying all y values by a power of two leaves an auto-ranged
//!   chart unchanged;
//! - determinism: drawing twice gives the same pixels.
//!
//! A chart that answers `Err` at some size is skipped there (but it must answer
//! `Err` at every position and scale); at 160x120 every chart must draw.
//!
//! Translation is also checked to negative coordinates, and containment with
//! zero margins.
//!
//! Known exceptions are separate `#[ignore = "reason"]` tests that state the
//! correct behaviour, so that a fix only has to remove the `ignore`.

#![cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]
// With only some chart features enabled, parts of the shared harness are unused.
#![allow(dead_code, unused_imports)]

use std::collections::BTreeMap;

use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

/// Pixels keyed by `(y, x)`; the last write wins.
type Picture = BTreeMap<(i32, i32), Rgb565>;

/// Records every pixel it is given. Its bounding box reaches far around all the
/// viewports used here, on the negative side too, so that a target does not
/// clip away what a chart writes outside its viewport.
#[derive(Default)]
struct Recorder {
    pixels: Picture,
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::new(-512, -512), Size::new(1536, 1536))
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            self.pixels.insert((p.y, p.x), c);
        }
        Ok(())
    }
}

/// Draws one chart, with all of its y values multiplied by the second
/// argument, into the viewport. `false` means the chart answered `Err`.
type Draw = fn(Rectangle, f32, &mut Recorder) -> bool;

struct Case {
    name: &'static str,
    draw: Draw,
}

const SIZES: [(u32, u32); 5] = [(160, 120), (97, 71), (64, 48), (24, 20), (12, 9)];
/// Positive positions, all far enough from the origin for any chart radius.
const POSITIONS: [(i32, i32); 4] = [(200, 200), (201, 203), (337, 256), (260, 411)];
const FACTORS: [f32; 4] = [2.0, 8.0, 0.5, 0.125];

fn viewport(position: (i32, i32), size: (u32, u32)) -> Rectangle {
    Rectangle::new(
        Point::new(position.0, position.1),
        Size::new(size.0, size.1),
    )
}

/// The picture of `case`, or `None` if the chart answered `Err`.
fn render(case: &Case, area: Rectangle, factor: f32) -> Option<Picture> {
    let mut target = Recorder::default();
    if !(case.draw)(area, factor, &mut target) {
        return None;
    }
    Some(target.pixels)
}

fn shifted(picture: &Picture, by: Point) -> Picture {
    picture
        .iter()
        .map(|(&(y, x), &c)| ((y + by.y, x + by.x), c))
        .collect()
}

/// How `got` differs from `want`, or `None` if they are the same.
fn difference(want: &Option<Picture>, got: &Option<Picture>) -> Option<String> {
    let (Some(want), Some(got)) = (want, got) else {
        return (want.is_some() != got.is_some())
            .then(|| "Ok on one side, Err on the other".into());
    };
    let mut differing: Vec<(i32, i32)> = want
        .iter()
        .filter(|(k, c)| got.get(k) != Some(c))
        .map(|(&(y, x), _)| (x, y))
        .collect();
    differing.extend(
        got.keys()
            .filter(|k| !want.contains_key(k))
            .map(|&(y, x)| (x, y)),
    );
    (!differing.is_empty()).then(|| {
        format!(
            "{} pixels differ, first (x, y): {:?}",
            differing.len(),
            &differing[..differing.len().min(4)]
        )
    })
}

/// Fails with all the collected violations at once.
#[track_caller]
fn assert_none(violations: Vec<String>) {
    assert!(violations.is_empty(), "\n{}", violations.join("\n"));
}

#[track_caller]
fn check_translation(cases: &[Case], sizes: &[(u32, u32)], positions: &[(i32, i32)]) {
    let origin = POSITIONS[0];
    let mut violations = Vec::new();
    for case in cases {
        for &size in sizes {
            let base = render(case, viewport(origin, size), 1.0);
            for &position in positions {
                let by = Point::new(position.0 - origin.0, position.1 - origin.1);
                let want = base.as_ref().map(|p| shifted(p, by));
                let got = render(case, viewport(position, size), 1.0);
                if let Some(d) = difference(&want, &got) {
                    violations.push(format!("{} {size:?} moved to {position:?}: {d}", case.name));
                }
            }
        }
    }
    assert_none(violations);
}

#[track_caller]
fn check_containment(cases: &[Case], sizes: &[(u32, u32)]) {
    let mut violations = Vec::new();
    for case in cases {
        for &size in sizes {
            for position in [POSITIONS[0], POSITIONS[2]] {
                let area = viewport(position, size);
                let Some(picture) = render(case, area, 1.0) else {
                    continue;
                };
                let outside: Vec<(i32, i32)> = picture
                    .keys()
                    .map(|&(y, x)| (x, y))
                    .filter(|&(x, y)| !area.contains(Point::new(x, y)))
                    .collect();
                if !outside.is_empty() {
                    violations.push(format!(
                        "{} {size:?} at {position:?}: {} pixels outside, first (x, y): {:?}",
                        case.name,
                        outside.len(),
                        &outside[..outside.len().min(4)]
                    ));
                }
            }
        }
    }
    assert_none(violations);
}

#[track_caller]
fn check_scaling(cases: &[Case], sizes: &[(u32, u32)]) {
    let mut violations = Vec::new();
    for case in cases {
        for &size in sizes {
            let area = viewport(POSITIONS[0], size);
            let base = render(case, area, 1.0);
            for factor in FACTORS {
                let got = render(case, area, factor);
                if let Some(d) = difference(&base, &got) {
                    violations.push(format!("{} {size:?} y * {factor}: {d}", case.name));
                }
            }
        }
    }
    assert_none(violations);
}

#[track_caller]
fn check_determinism(cases: &[Case], sizes: &[(u32, u32)]) {
    let mut violations = Vec::new();
    for case in cases {
        for &size in sizes {
            let area = viewport(POSITIONS[0], size);
            let first = render(case, area, 1.0);
            let second = render(case, area, 1.0);
            if let Some(d) = difference(&first, &second) {
                violations.push(format!("{} {size:?} twice: {d}", case.name));
            }
        }
    }
    assert_none(violations);
}

/// Guards against the other checks passing because nothing was drawn.
#[track_caller]
fn check_draws(cases: &[Case]) {
    for case in cases {
        let picture = render(case, viewport(POSITIONS[0], SIZES[0]), 1.0);
        assert!(
            picture.is_some_and(|p| !p.is_empty()),
            "{} draws nothing at {:?}",
            case.name,
            SIZES[0]
        );
    }
}

/// The four properties for each case of `$cases`, on the given sizes. An
/// attribute in front applies to the scaling test only.
#[allow(unused_macros)]
macro_rules! metamorphic {
    (@tests #[$scaling:meta] $cases:expr, $t:expr, $c:expr, $s:expr) => {
        #[test]
        fn translation() {
            check_draws($cases);
            check_translation($cases, $t, &POSITIONS);
        }

        #[test]
        fn containment() {
            check_draws($cases);
            check_containment($cases, $c);
        }

        #[test]
        #[$scaling]
        fn scaling_y() {
            check_draws($cases);
            check_scaling($cases, $s);
        }

        #[test]
        fn determinism() {
            check_draws($cases);
            check_determinism($cases, &SIZES);
        }
    };
    (#[$scaling:meta] $cases:ident, translation: $t:expr, containment: $c:expr, scaling: $s:expr) => {
        metamorphic!(@tests #[$scaling] $cases, $t, $c, $s);
    };
    (#[$scaling:meta] $cases:ident) => {
        metamorphic!(@tests #[$scaling] $cases, &SIZES, &SIZES, &SIZES);
    };
    ($cases:ident, translation: $t:expr, containment: $c:expr, scaling: $s:expr) => {
        metamorphic!(@tests #[cfg(all())] $cases, $t, $c, $s);
    };
    ($cases:ident) => {
        metamorphic!(@tests #[cfg(all())] $cases, &SIZES, &SIZES, &SIZES);
    };
}

/// Translation also holds where the viewport reaches negative coordinates, on
/// a target that has them.
#[allow(unused_macros)]
macro_rules! moves_to_negative_coordinates {
    ($cases:expr) => {
        #[test]
        fn translation_to_negative_coordinates() {
            check_draws($cases);
            check_translation($cases, SIZES_AT_NEGATIVE, &NEGATIVE);
        }
    };
}

/// Positions with negative coordinates.
const NEGATIVE: [(i32, i32); 4] = [(-7, 200), (200, -5), (-9, -11), (-301, -203)];
const SIZES_AT_NEGATIVE: &[(u32, u32)] = &[(160, 120), (64, 48), (24, 20)];
/// Sizes that leave a plot area inside the default margins of 10 pixels.
const ABOVE_MARGINS: &[(u32, u32)] = &[(160, 120), (97, 71), (64, 48), (24, 20)];
/// Smaller than twice the default margins: there is no plot area.
const BELOW_MARGINS: &[(u32, u32)] = &[(12, 9)];

/// Positive and negative values, none of them on a round pixel.
const VALUES: [f32; 6] = [1.3, 7.9, -2.6, 4.45, 6.05, 0.7];
/// The same magnitudes, all positive.
const POSITIVE: [f32; 6] = [1.3, 7.9, 2.6, 4.45, 6.05, 0.7];

fn series<const N: usize>(values: &[f32], factor: f32) -> StaticDataSeries<Point2D, N> {
    let mut s = StaticDataSeries::new();
    for (i, &y) in values.iter().enumerate() {
        s.push(Point2D::new(i as f32, y * factor)).unwrap();
    }
    s
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        LineChart, LineChartBuilder, MarkerShape, MarkerStyle,
    };

    fn draw(
        builder: LineChartBuilder<Rgb565>,
        area: Rectangle,
        factor: f32,
        target: &mut Recorder,
    ) -> bool {
        let chart: LineChart<Rgb565> = builder.line_color(Rgb565::RED).build().unwrap();
        let data = series::<256>(&VALUES, factor);
        chart.draw(&data, chart.config(), area, target).is_ok()
    }

    fn marker(shape: MarkerShape) -> MarkerStyle<Rgb565> {
        MarkerStyle {
            shape,
            size: 6,
            color: Rgb565::GREEN,
            visible: true,
        }
    }

    const UNFILLED: &[Case] = &[
        Case {
            name: "line",
            draw: |a, f, t| draw(LineChart::builder(), a, f, t),
        },
        Case {
            name: "line, width 3",
            draw: |a, f, t| draw(LineChart::builder().line_width(3), a, f, t),
        },
        Case {
            name: "line, circle markers",
            draw: |a, f, t| {
                let b = LineChart::builder().with_markers(marker(MarkerShape::Circle));
                draw(b, a, f, t)
            },
        },
        Case {
            name: "line, square markers",
            draw: |a, f, t| {
                let b = LineChart::builder().with_markers(marker(MarkerShape::Square));
                draw(b, a, f, t)
            },
        },
        Case {
            name: "line, diamond markers",
            draw: |a, f, t| {
                let b = LineChart::builder().with_markers(marker(MarkerShape::Diamond));
                draw(b, a, f, t)
            },
        },
        Case {
            name: "line, triangle markers",
            draw: |a, f, t| {
                let b = LineChart::builder().with_markers(marker(MarkerShape::Triangle));
                draw(b, a, f, t)
            },
        },
    ];

    const SMOOTH: &[Case] = &[Case {
        name: "line, smooth",
        draw: |a, f, t| draw(LineChart::builder().smooth(true), a, f, t),
    }];

    mod smooth {
        use super::*;
        metamorphic!(
            #[cfg_attr(
                all(
                    feature = "integer-math",
                    not(any(
                        feature = "floating-point",
                        feature = "libm-math",
                        feature = "fixed-point",
                        feature = "cordic-math"
                    ))
                ),
                ignore = "integer-math keeps three decimals of each value, so the unit of y shows"
            )]
            SMOOTH
        );
        moves_to_negative_coordinates!(SMOOTH);
    }

    /// Values that differ by less than a thousandth after scaling.
    const SMALL: &[Case] = &[Case {
        name: "line of small values",
        draw: |a, f, t| {
            let chart: LineChart<Rgb565> = LineChart::builder().build().unwrap();
            let data = series::<256>(&[0.0, 4.0, 1.0, 8.0, 2.0], f);
            chart.draw(&data, chart.config(), a, t).is_ok()
        },
    }];

    #[test]
    #[cfg_attr(
        all(
            feature = "integer-math",
            not(any(
                feature = "floating-point",
                feature = "libm-math",
                feature = "fixed-point",
                feature = "cordic-math"
            ))
        ),
        ignore = "integer-math keeps three decimals, so small values are drawn as a flat line"
    )]
    fn scaling_to_small_values() {
        let area = viewport(POSITIONS[0], SIZES[0]);
        let want = render(&SMALL[0], area, 1.0);
        let got = render(&SMALL[0], area, 1.0 / 4096.0);
        assert_eq!(difference(&want, &got), None);
    }

    const FILLED: &[Case] = &[
        Case {
            name: "line, filled",
            draw: |a, f, t| draw(LineChart::builder().fill_area(Rgb565::BLUE), a, f, t),
        },
        Case {
            name: "line, filled with markers",
            draw: |a, f, t| {
                let b = LineChart::builder()
                    .fill_area(Rgb565::BLUE)
                    .with_markers(marker(MarkerShape::Circle));
                draw(b, a, f, t)
            },
        },
    ];

    mod unfilled {
        use super::*;
        metamorphic!(UNFILLED);
        moves_to_negative_coordinates!(UNFILLED);
    }

    mod filled {
        use super::*;
        metamorphic!(FILLED);

        #[test]
        #[ignore = "area fill rounds y toward zero, so it differs by a pixel at negative y"]
        fn translation_to_negative_coordinates() {
            check_translation(FILLED, SIZES_AT_NEGATIVE, &NEGATIVE);
        }
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        BarChart, BarOrientation,
    };

    fn draw(
        orientation: BarOrientation,
        values: &[f32],
        area: Rectangle,
        factor: f32,
        target: &mut Recorder,
    ) -> bool {
        let chart: BarChart<Rgb565> = BarChart::builder()
            .orientation(orientation)
            .build()
            .unwrap();
        let data = series::<256>(values, factor);
        chart.draw(&data, chart.config(), area, target).is_ok()
    }

    const CASES: &[Case] = &[
        Case {
            name: "vertical bars",
            draw: |a, f, t| draw(BarOrientation::Vertical, &POSITIVE, a, f, t),
        },
        Case {
            name: "vertical bars, mixed signs",
            draw: |a, f, t| draw(BarOrientation::Vertical, &VALUES, a, f, t),
        },
        Case {
            name: "horizontal bars",
            draw: |a, f, t| draw(BarOrientation::Horizontal, &POSITIVE, a, f, t),
        },
        Case {
            name: "horizontal bars, mixed signs",
            draw: |a, f, t| draw(BarOrientation::Horizontal, &VALUES, a, f, t),
        },
    ];

    metamorphic!(CASES);
    moves_to_negative_coordinates!(CASES);
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        PointShape, ScatterChart,
    };

    fn draw(shape: PointShape, area: Rectangle, factor: f32, target: &mut Recorder) -> bool {
        let chart: ScatterChart<Rgb565> = ScatterChart::builder()
            .point_shape(shape)
            .point_size(7)
            .point_color(Rgb565::RED)
            .build()
            .unwrap();
        let data = series::<256>(&VALUES, factor);
        chart.draw(&data, chart.config(), area, target).is_ok()
    }

    const CASES: &[Case] = &[
        Case {
            name: "scatter circles",
            draw: |a, f, t| draw(PointShape::Circle, a, f, t),
        },
        Case {
            name: "scatter squares",
            draw: |a, f, t| draw(PointShape::Square, a, f, t),
        },
        Case {
            name: "scatter diamonds",
            draw: |a, f, t| draw(PointShape::Diamond, a, f, t),
        },
        Case {
            name: "scatter triangles",
            draw: |a, f, t| draw(PointShape::Triangle, a, f, t),
        },
        Case {
            name: "scatter stars",
            draw: |a, f, t| draw(PointShape::Star, a, f, t),
        },
    ];

    metamorphic!(CASES, translation: &SIZES, containment: ABOVE_MARGINS, scaling: &SIZES);
    moves_to_negative_coordinates!(CASES);

    #[test]
    #[ignore = "scatter draws markers around a plot area that the margins leave empty (ROBUSTNESS I10)"]
    fn containment_in_a_viewport_smaller_than_the_margins() {
        check_containment(CASES, BELOW_MARGINS);
    }
}

#[cfg(feature = "line")]
mod curve {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        CurveChart, MarkerStyle,
    };
    use embedded_charts::math::interpolation::InterpolationType;

    fn draw(
        kind: InterpolationType,
        fill: bool,
        markers: bool,
        area: Rectangle,
        factor: f32,
        target: &mut Recorder,
    ) -> bool {
        let mut builder = CurveChart::<Rgb565>::builder()
            .line_color(Rgb565::RED)
            .interpolation_type(kind)
            .subdivisions(8);
        if fill {
            builder = builder.fill_area(Rgb565::BLUE);
        }
        if markers {
            builder = builder.with_markers(MarkerStyle::default());
        }
        let chart = builder.build().unwrap();
        let data = series::<256>(&VALUES, factor);
        chart.draw(&data, chart.config(), area, target).is_ok()
    }

    use InterpolationType::{Bezier, CatmullRom, CubicSpline, Linear};

    const UNFILLED: &[Case] = &[
        Case {
            name: "Catmull-Rom curve",
            draw: |a, f, t| draw(CatmullRom, false, false, a, f, t),
        },
        Case {
            name: "cubic spline curve",
            draw: |a, f, t| draw(CubicSpline, false, false, a, f, t),
        },
        Case {
            name: "linear curve",
            draw: |a, f, t| draw(Linear, false, false, a, f, t),
        },
    ];

    const MARKED: &[Case] = &[Case {
        name: "curve with markers",
        draw: |a, f, t| draw(CatmullRom, false, true, a, f, t),
    }];

    const FILLED: &[Case] = &[Case {
        name: "filled curve",
        draw: |a, f, t| draw(CatmullRom, true, false, a, f, t),
    }];

    const BEZIER: &[Case] = &[Case {
        name: "Bezier curve",
        draw: |a, f, t| draw(Bezier, false, false, a, f, t),
    }];

    mod unfilled {
        use super::*;
        metamorphic!(
            #[cfg_attr(
                all(
                    feature = "integer-math",
                    not(any(
                        feature = "floating-point",
                        feature = "libm-math",
                        feature = "fixed-point",
                        feature = "cordic-math"
                    ))
                ),
                ignore = "integer-math keeps three decimals of each value, so the unit of y shows"
            )]
            UNFILLED
        );
        moves_to_negative_coordinates!(UNFILLED);
    }

    mod marked {
        use super::*;
        metamorphic!(
            #[cfg_attr(
                all(
                    feature = "integer-math",
                    not(any(
                        feature = "floating-point",
                        feature = "libm-math",
                        feature = "fixed-point",
                        feature = "cordic-math"
                    ))
                ),
                ignore = "integer-math keeps three decimals of each value, so the unit of y shows"
            )]
            MARKED,
            translation: &SIZES,
            containment: ABOVE_MARGINS,
            scaling: &SIZES
        );
        moves_to_negative_coordinates!(MARKED);

        #[test]
        #[ignore = "curve draws markers around a plot area that the margins leave empty (ROBUSTNESS I10)"]
        fn containment_in_a_viewport_smaller_than_the_margins() {
            check_containment(MARKED, BELOW_MARGINS);
        }
    }

    mod filled {
        use super::*;
        metamorphic!(
            #[cfg_attr(
                all(
                    feature = "integer-math",
                    not(any(
                        feature = "floating-point",
                        feature = "libm-math",
                        feature = "fixed-point",
                        feature = "cordic-math"
                    ))
                ),
                ignore = "integer-math keeps three decimals of each value, so the unit of y shows"
            )]
            FILLED
        );

        #[test]
        #[ignore = "area fill rounds y toward zero, so it differs by a pixel at negative y"]
        fn translation_to_negative_coordinates() {
            check_translation(FILLED, SIZES_AT_NEGATIVE, &NEGATIVE);
        }
    }

    mod bezier {
        use super::*;

        #[test]
        fn translation_containment_determinism() {
            check_draws(BEZIER);
            check_translation(BEZIER, &SIZES, &POSITIONS);
            check_translation(BEZIER, SIZES_AT_NEGATIVE, &NEGATIVE);
            check_containment(BEZIER, &SIZES);
            check_determinism(BEZIER, &SIZES);
        }

        #[test]
        #[ignore = "Bezier offsets control points in x by a multiple of the y difference"]
        fn scaling_y() {
            check_scaling(BEZIER, &SIZES);
        }
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        PieChart,
    };

    /// The default radius is 40, so the disc is 81 pixels across.
    fn draw(donut: bool, area: Rectangle, factor: f32, target: &mut Recorder) -> bool {
        let mut builder = PieChart::<Rgb565>::builder();
        if donut {
            builder = builder.donut(15);
        }
        let chart = builder.build().unwrap();
        let data = series::<256>(&POSITIVE, factor);
        chart.draw(&data, chart.config(), area, target).is_ok()
    }

    const CASES: &[Case] = &[
        Case {
            name: "pie",
            draw: |a, f, t| draw(false, a, f, t),
        },
        Case {
            name: "donut",
            draw: |a, f, t| draw(true, a, f, t),
        },
    ];

    /// Sizes that hold the whole disc.
    const HOLDING: &[(u32, u32)] = &[(160, 120), (97, 82), (81, 81)];
    /// Sizes smaller than the disc.
    const SMALLER: &[(u32, u32)] = &[(97, 71), (64, 48), (24, 20), (12, 9)];

    metamorphic!(CASES, translation: &SIZES, containment: HOLDING, scaling: &SIZES);

    #[test]
    #[ignore = "pie draws its fixed radius outside a smaller viewport (ROBUSTNESS R2)"]
    fn containment_in_a_viewport_smaller_than_the_radius() {
        check_containment(CASES, SMALLER);
    }

    /// Positions at which the disc crosses x = 0, y = 0 or both.
    #[test]
    #[ignore = "pie drops slice pixels at negative coordinates, even if the target has them"]
    fn translation_to_negative_coordinates() {
        check_translation(CASES, SIZES_AT_NEGATIVE, &NEGATIVE);
    }
}

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        GaugeChart, GaugeType, NeedleShape,
    };

    const NEEDLE: Rgb565 = Rgb565::MAGENTA;

    /// The value and the range are scaled together, and so are the added zones.
    /// The three default zones (0 to 100) cannot be removed or scaled.
    fn draw(
        gauge_type: GaugeType,
        radius: u32,
        area: Rectangle,
        factor: f32,
        target: &mut Recorder,
    ) -> bool {
        let chart: GaugeChart<Rgb565> = GaugeChart::<Rgb565>::builder()
            .gauge_type(gauge_type)
            .radius(radius)
            .value_range(0.0, 100.0 * factor)
            .needle_style(NeedleShape::Arrow, NEEDLE, 0.8, 2)
            .add_threshold_zone(0.0, 30.0 * factor, Rgb565::GREEN)
            .add_threshold_zone(70.0 * factor, 100.0 * factor, Rgb565::RED)
            .build()
            .unwrap();
        let data = series::<1>(&[63.0], factor);
        chart.draw(&data, chart.config(), area, target).is_ok()
    }

    /// Arcs of radius 80, the default.
    const DEFAULT_RADIUS: &[Case] = &[
        Case {
            name: "semicircle gauge",
            draw: |a, f, t| draw(GaugeType::Semicircle, 80, a, f, t),
        },
        Case {
            name: "three-quarter gauge",
            draw: |a, f, t| draw(GaugeType::ThreeQuarter, 80, a, f, t),
        },
        Case {
            name: "full circle gauge",
            draw: |a, f, t| draw(GaugeType::FullCircle, 80, a, f, t),
        },
    ];

    /// A radius that fits 97x71 and larger.
    const SMALL_RADIUS: &[Case] = &[Case {
        name: "full circle gauge, radius 25",
        draw: |a, f, t| draw(GaugeType::FullCircle, 25, a, f, t),
    }];

    /// Only the needle's pixels: the arcs hold the default zones.
    fn check_needle_scaling(cases: &[Case]) {
        for case in cases {
            let area = viewport(POSITIONS[0], SIZES[0]);
            let needle = |factor| {
                render(case, area, factor).map(|mut p| {
                    p.retain(|_, c| *c == NEEDLE);
                    assert!(!p.is_empty(), "{}: no needle", case.name);
                    p
                })
            };
            for factor in FACTORS {
                let d = difference(&needle(1.0), &needle(factor));
                assert_eq!(d, None, "{} y * {factor}", case.name);
            }
        }
    }

    macro_rules! gauge_tests {
        ($cases:expr, containment: $c:expr) => {
            #[test]
            fn translation() {
                check_draws($cases);
                check_translation($cases, &SIZES, &POSITIONS);
            }

            #[test]
            fn containment() {
                check_draws($cases);
                check_containment($cases, $c);
            }

            #[test]
            fn scaling_y_needle() {
                check_needle_scaling($cases);
            }

            #[test]
            #[ignore = "the default threshold zones stay at 0..100 whatever the value range"]
            fn scaling_y() {
                check_scaling($cases, &SIZES);
            }

            #[test]
            fn determinism() {
                check_draws($cases);
                check_determinism($cases, &SIZES);
            }
        };
    }

    mod default_radius {
        use super::*;

        /// Holds the radius and the outer half of the arc stroke.
        const HOLDING: &[(u32, u32)] = &[(200, 200)];

        gauge_tests!(DEFAULT_RADIUS, containment: HOLDING);
        moves_to_negative_coordinates!(DEFAULT_RADIUS);

        #[test]
        #[ignore = "gauge draws its fixed radius outside a smaller viewport (ROBUSTNESS R2)"]
        fn containment_in_a_viewport_smaller_than_the_radius() {
            check_containment(DEFAULT_RADIUS, &SIZES);
        }
    }

    mod small_radius {
        use super::*;

        gauge_tests!(SMALL_RADIUS, containment: &[(160, 120), (97, 71)]);
        moves_to_negative_coordinates!(SMALL_RADIUS);

        #[test]
        #[ignore = "gauge draws its fixed radius outside a smaller viewport (ROBUSTNESS R2)"]
        fn containment_in_a_viewport_smaller_than_the_radius() {
            check_containment(SMALL_RADIUS, &[(48, 48), (24, 20), (12, 9)]);
        }
    }
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked_data {
    use super::*;
    use embedded_charts::chart::StackedData;

    pub fn data(factor: f32) -> StackedData<Point2D, 256> {
        let mut data = StackedData::new();
        for offset in 0..3 {
            let mut values = POSITIVE;
            values.rotate_left(offset);
            let color = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE][offset];
            data.add_layer(series::<256>(&values, factor), "layer", color)
                .unwrap();
        }
        data
    }
}

#[cfg(feature = "stacked-bars")]
mod stacked_bar {
    use super::*;
    use embedded_charts::chart::{traits::Chart, AnimatedStackedBarChart};

    const CASES: &[Case] = &[Case {
        name: "stacked bars",
        draw: |area, factor, target| {
            let chart = AnimatedStackedBarChart::<Rgb565>::new();
            let data = stacked_data::data(factor);
            chart.draw(&data, &Default::default(), area, target).is_ok()
        },
    }];

    metamorphic!(CASES);
    moves_to_negative_coordinates!(CASES);
}

#[cfg(feature = "stacked-lines")]
mod stacked_line {
    use super::*;
    use embedded_charts::chart::{traits::Chart, AnimatedStackedLineChart};

    const CASES: &[Case] = &[Case {
        name: "stacked lines",
        draw: |area, factor, target| {
            let chart = AnimatedStackedLineChart::<Rgb565>::new();
            let data = stacked_data::data(factor);
            chart.draw(&data, &Default::default(), area, target).is_ok()
        },
    }];

    metamorphic!(CASES);
    moves_to_negative_coordinates!(CASES);
}

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    const CASES: &[Case] = &[Case {
        name: "box plot",
        draw: |area, f, target| {
            let mut data = BoxPlotData::<4>::new();
            for s in [
                [-2.3, 1.1, 2.9, 4.7, 9.2],
                [1.3, 3.55, 6.05, 7.9, 10.4],
                [0.4, 4.45, 5.5, 6.6, 8.1],
            ] {
                let [min, q1, median, q3, max] = s.map(|v: f32| v * f);
                data.push(BoxPlotStats::new(min, q1, median, q3, max).unwrap())
                    .unwrap();
            }
            BoxPlotChart::<Rgb565>::new()
                .draw(&data, area, target)
                .is_ok()
        },
    }];

    metamorphic!(CASES);
    moves_to_negative_coordinates!(CASES);
}

#[cfg(feature = "error-bars")]
mod error_bars {
    use super::*;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};

    /// The y values and their errors are scaled; x and its errors are not.
    const CASES: &[Case] = &[Case {
        name: "error bars",
        draw: |area, f, target| {
            let mut data = ErrorBarData::<8>::new();
            for (i, &y) in VALUES.iter().enumerate() {
                let error = ErrorValue::asymmetric(0.6 * f, 1.15 * f).with_x(0.3);
                data.push(ErrorPoint::new(Point2D::new(i as f32, y * f), error))
                    .unwrap();
            }
            ErrorBarRenderer::<Rgb565>::new()
                .draw(&data, area, target)
                .is_ok()
        },
    }];

    metamorphic!(CASES);
    moves_to_negative_coordinates!(CASES);
}

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    fn draw(gap: u32, area: Rectangle, factor: f32, target: &mut Recorder) -> bool {
        let mut data = HeatmapData::<6, 4>::new();
        for row in 0..4 {
            for col in 0..6 {
                let value = VALUES[(col + row * 2) % VALUES.len()] + row as f32 * 0.37;
                data.set(col, row, value * factor).unwrap();
            }
        }
        let ramp = ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED])
            .unwrap();
        HeatmapChart::<Rgb565, 8>::builder()
            .ramp(ramp)
            .cell_gap(gap)
            .build()
            .unwrap()
            .draw(&data, area, target)
            .is_ok()
    }

    const CASES: &[Case] = &[
        Case {
            name: "heatmap",
            draw: |a, f, t| draw(0, a, f, t),
        },
        Case {
            name: "heatmap with gaps",
            draw: |a, f, t| draw(2, a, f, t),
        },
    ];

    metamorphic!(CASES);
    moves_to_negative_coordinates!(CASES);
}

/// Containment with `Margins::all(0)`, where nothing hides a stroke or marker
/// that reaches past the plot area.
mod zero_margins {
    use super::*;
    use embedded_charts::chart::traits::{Chart, ChartBuilder, ChartConfig, Margins};

    /// One-pixel error whiskers or wider, with x errors too.
    #[cfg(feature = "error-bars")]
    fn error_bars(width: u32, area: Rectangle, factor: f32, target: &mut Recorder) -> bool {
        use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
        let mut data = ErrorBarData::<8>::new();
        for (i, &y) in VALUES.iter().enumerate() {
            let error = ErrorValue::symmetric(factor).with_x(0.3);
            data.push(ErrorPoint::new(Point2D::new(i as f32, y * factor), error))
                .unwrap();
        }
        ErrorBarRenderer::<Rgb565>::builder()
            .line_width(width)
            .margins(Margins::all(0))
            .build()
            .draw(&data, area, target)
            .is_ok()
    }

    #[cfg(feature = "line")]
    mod line {
        use super::*;
        use embedded_charts::chart::{CurveChart, LineChart, LineChartBuilder, MarkerStyle};

        fn line(
            builder: LineChartBuilder<Rgb565>,
            area: Rectangle,
            factor: f32,
            target: &mut Recorder,
        ) -> bool {
            let chart: LineChart<Rgb565> = builder.margins(Margins::all(0)).build().unwrap();
            let data = series::<256>(&VALUES, factor);
            chart.draw(&data, chart.config(), area, target).is_ok()
        }

        fn curve(markers: bool, area: Rectangle, factor: f32, target: &mut Recorder) -> bool {
            let mut builder = CurveChart::<Rgb565>::builder().margins(Margins::all(0));
            if markers {
                builder = builder.with_markers(MarkerStyle::default());
            }
            let chart = builder.build().unwrap();
            let data = series::<256>(&VALUES, factor);
            chart.draw(&data, chart.config(), area, target).is_ok()
        }

        #[test]
        fn containment() {
            const CASES: &[Case] = &[
                Case {
                    name: "line",
                    draw: |a, f, t| line(LineChart::builder(), a, f, t),
                },
                Case {
                    name: "line, filled",
                    draw: |a, f, t| line(LineChart::builder().fill_area(Rgb565::BLUE), a, f, t),
                },
                Case {
                    name: "line, smooth",
                    draw: |a, f, t| line(LineChart::builder().smooth(true), a, f, t),
                },
                Case {
                    name: "curve",
                    draw: |a, f, t| curve(false, a, f, t),
                },
            ];
            check_draws(CASES);
            check_containment(CASES, &SIZES);
        }

        #[test]
        #[ignore = "strokes wider than one pixel are not clipped to the viewport (ROBUSTNESS R2)"]
        fn containment_of_wide_lines() {
            const CASES: &[Case] = &[Case {
                name: "line, width 3",
                draw: |a, f, t| line(LineChart::builder().line_width(3), a, f, t),
            }];
            check_containment(CASES, &SIZES);
        }

        #[test]
        #[ignore = "line and curve markers are not clipped to the viewport (ROBUSTNESS R2)"]
        fn containment_of_markers() {
            const CASES: &[Case] = &[
                Case {
                    name: "line, markers",
                    draw: |a, f, t| {
                        let b = LineChart::builder().with_markers(MarkerStyle::default());
                        line(b, a, f, t)
                    },
                },
                Case {
                    name: "curve, markers",
                    draw: |a, f, t| curve(true, a, f, t),
                },
            ];
            check_containment(CASES, &SIZES);
        }
    }

    #[cfg(feature = "scatter")]
    #[test]
    #[ignore = "scatter markers are not clipped to the viewport (ROBUSTNESS R2)"]
    fn containment_of_scatter_markers() {
        use embedded_charts::chart::ScatterChart;
        const CASES: &[Case] = &[Case {
            name: "scatter",
            draw: |area, factor, target| {
                let chart: ScatterChart<Rgb565> = ScatterChart::builder()
                    .margins(Margins::all(0))
                    .build()
                    .unwrap();
                let data = series::<256>(&VALUES, factor);
                chart.draw(&data, chart.config(), area, target).is_ok()
            },
        }];
        check_containment(CASES, &SIZES);
    }

    #[cfg(feature = "bar")]
    #[test]
    fn containment_of_bars() {
        use embedded_charts::chart::{BarChart, BarOrientation};
        fn bar(o: BarOrientation, area: Rectangle, factor: f32, target: &mut Recorder) -> bool {
            let mut chart: BarChart<Rgb565> = BarChart::builder().orientation(o).build().unwrap();
            chart.set_config(ChartConfig {
                margins: Margins::all(0),
                ..Default::default()
            });
            let data = series::<256>(&VALUES, factor);
            chart.draw(&data, chart.config(), area, target).is_ok()
        }
        const CASES: &[Case] = &[
            Case {
                name: "vertical bars",
                draw: |a, f, t| bar(BarOrientation::Vertical, a, f, t),
            },
            Case {
                name: "horizontal bars",
                draw: |a, f, t| bar(BarOrientation::Horizontal, a, f, t),
            },
        ];
        check_draws(CASES);
        check_containment(CASES, &SIZES);
    }

    #[cfg(feature = "stacked-bars")]
    #[test]
    fn containment_of_stacked_bars() {
        use embedded_charts::chart::AnimatedStackedBarChart;
        const CASES: &[Case] = &[Case {
            name: "stacked bars",
            draw: |area, factor, target| {
                let config = ChartConfig {
                    margins: Margins::all(0),
                    ..Default::default()
                };
                AnimatedStackedBarChart::<Rgb565>::new()
                    .draw(&stacked_data::data(factor), &config, area, target)
                    .is_ok()
            },
        }];
        check_draws(CASES);
        check_containment(CASES, &SIZES);
    }

    #[cfg(feature = "stacked-lines")]
    #[test]
    #[ignore = "stacked line fills one row below the plot area and does not clip its outline"]
    fn containment_of_stacked_lines() {
        use embedded_charts::chart::AnimatedStackedLineChart;
        fn stacked(width: u32, area: Rectangle, factor: f32, target: &mut Recorder) -> bool {
            let config = ChartConfig {
                margins: Margins::all(0),
                ..Default::default()
            };
            let mut chart = AnimatedStackedLineChart::<Rgb565>::new();
            chart.set_line_width(width);
            chart
                .draw(&stacked_data::data(factor), &config, area, target)
                .is_ok()
        }
        const CASES: &[Case] = &[
            Case {
                name: "stacked lines, width 1",
                draw: |a, f, t| stacked(1, a, f, t),
            },
            Case {
                name: "stacked lines, width 2",
                draw: |a, f, t| stacked(2, a, f, t),
            },
        ];
        check_containment(CASES, &SIZES);
    }

    #[cfg(feature = "box-plot")]
    #[test]
    fn containment_of_box_plots() {
        use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
        const CASES: &[Case] = &[Case {
            name: "box plot",
            draw: |area, f, target| {
                let mut data = BoxPlotData::<4>::new();
                for _ in 0..3 {
                    let stats = BoxPlotStats::new(f, 2.0 * f, 3.0 * f, 4.0 * f, 5.0 * f);
                    data.push(stats.unwrap()).unwrap();
                }
                BoxPlotChart::<Rgb565>::builder()
                    .margins(Margins::all(0))
                    .build()
                    .unwrap()
                    .draw(&data, area, target)
                    .is_ok()
            },
        }];
        check_draws(CASES);
        // Slots at least as wide as the default cap of five pixels.
        check_containment(CASES, ABOVE_MARGINS);
    }

    #[cfg(feature = "box-plot")]
    #[test]
    #[ignore = "a box plot cap wider than its slot reaches past the viewport (ROBUSTNESS R2)"]
    fn containment_of_box_plot_caps() {
        use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
        const CASES: &[Case] = &[Case {
            name: "box plot",
            draw: |area, f, target| {
                let mut data = BoxPlotData::<4>::new();
                for _ in 0..3 {
                    let stats = BoxPlotStats::new(f, 2.0 * f, 3.0 * f, 4.0 * f, 5.0 * f);
                    data.push(stats.unwrap()).unwrap();
                }
                BoxPlotChart::<Rgb565>::builder()
                    .margins(Margins::all(0))
                    .build()
                    .unwrap()
                    .draw(&data, area, target)
                    .is_ok()
            },
        }];
        check_containment(CASES, BELOW_MARGINS);
    }

    #[cfg(feature = "error-bars")]
    #[test]
    fn containment_of_thin_error_bars() {
        const CASES: &[Case] = &[Case {
            name: "error bars",
            draw: |a, f, t| error_bars(1, a, f, t),
        }];
        check_draws(CASES);
        check_containment(CASES, &SIZES);
    }

    #[cfg(feature = "error-bars")]
    #[test]
    #[ignore = "wide error bar strokes are not clipped, though documented as clipped to the viewport"]
    fn containment_of_wide_error_bars() {
        const CASES: &[Case] = &[Case {
            name: "error bars, width 3",
            draw: |a, f, t| error_bars(3, a, f, t),
        }];
        check_containment(CASES, &SIZES);
    }
}
