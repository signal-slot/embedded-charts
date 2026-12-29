//! Property tests for the value helpers of `src/style`: gradients, pattern
//! fills, palettes and colour helpers. Nothing here draws.
//!
//! None of these helpers depends on a chart or a math backend, so only the
//! colour-support ones are gated.

mod robustness_support;

use embedded_charts::error::{ChartError, DataError};
use embedded_charts::style::{
    ColorPalette, GradientDirection, LinearGradient, PatternFill, PatternType, RadialGradient,
};
use embedded_graphics::{
    geometry::Point,
    pixelcolor::{raw::RawU16, Rgb565},
};
use proptest::prelude::*;
use robustness_support::adversarial_f32;

// ---------------------------------------------------------------- strategies

fn colour() -> impl Strategy<Value = Rgb565> {
    any::<u16>().prop_map(|v| Rgb565::from(RawU16::new(v)))
}

/// A stop position or query: often in range and often repeated, but any f32.
fn position() -> impl Strategy<Value = f32> {
    prop_oneof![
        3 => 0.0f32..=1.0,
        3 => prop_oneof![
            Just(0.0f32),
            Just(-0.0f32),
            Just(f32::from_bits(1)),
            Just(f32::MIN_POSITIVE),
            Just(0.5f32),
            Just(1.0f32 - f32::EPSILON),
            Just(1.0f32),
        ],
        2 => adversarial_f32(),
    ]
}

/// Up to more stops than any tested capacity holds, in any order.
fn stops() -> impl Strategy<Value = Vec<(f32, Rgb565)>> {
    proptest::collection::vec((position(), colour()), 0..24)
}

fn any_i32() -> impl Strategy<Value = i32> {
    prop_oneof![
        Just(i32::MIN),
        Just(i32::MIN + 1),
        Just(-1),
        Just(0),
        Just(1),
        Just(i32::MAX - 1),
        Just(i32::MAX),
        -100i32..100,
        any::<i32>(),
    ]
}

fn any_u32() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(1),
        Just(2),
        Just(1u32 << 31),
        Just(u32::MAX - 1),
        Just(u32::MAX),
        0u32..100,
        any::<u32>(),
    ]
}

// ------------------------------------------------------------------ patterns

fn patterns(a: u32, b: u32) -> [PatternType; 6] {
    [
        PatternType::HorizontalLines {
            spacing: a,
            width: b,
        },
        PatternType::VerticalLines {
            spacing: a,
            width: b,
        },
        PatternType::DiagonalLines {
            spacing: a,
            width: b,
        },
        PatternType::Dots {
            spacing: a,
            radius: b,
        },
        PatternType::Checkerboard { size: a },
        PatternType::CrossHatch {
            spacing: a,
            width: b,
        },
    ]
}

/// What the documentation of `PatternType` promises, in arithmetic that cannot
/// overflow.
fn expected_foreground(pattern: PatternType, x: i32, y: i32) -> bool {
    let (x, y) = (i64::from(x), i64::from(y));
    let step = |v: u32| i64::from(v.max(1));
    let on_line = |v: i64, spacing: u32, width: u32| v.rem_euclid(step(spacing)) < i64::from(width);
    match pattern {
        PatternType::HorizontalLines { spacing, width } => on_line(y, spacing, width),
        PatternType::VerticalLines { spacing, width } => on_line(x, spacing, width),
        PatternType::DiagonalLines { spacing, width } => on_line(x + y, spacing, width),
        PatternType::Dots { spacing, radius } => {
            let n = step(spacing);
            let dx = i128::from(x.rem_euclid(n) - n / 2);
            let dy = i128::from(y.rem_euclid(n) - n / 2);
            dx * dx + dy * dy <= i128::from(radius) * i128::from(radius)
        }
        PatternType::Checkerboard { size } => {
            (x.div_euclid(step(size)) + y.div_euclid(step(size))).rem_euclid(2) == 0
        }
        PatternType::CrossHatch { spacing, width } => {
            on_line(x, spacing, width) || on_line(y, spacing, width)
        }
        _ => unreachable!("new pattern type: add it to `patterns` and here"),
    }
}

fn check_patterns(a: u32, b: u32, x: i32, y: i32) {
    for pattern in patterns(a, b) {
        let fill = PatternFill::new(Rgb565::new(31, 0, 0), Rgb565::new(0, 0, 31), pattern);
        let expected = expected_foreground(pattern, x, y);
        assert_eq!(
            fill.is_foreground(x, y),
            expected,
            "{pattern:?} at ({x}, {y})"
        );
        let colour = if expected {
            fill.foreground
        } else {
            fill.background
        };
        assert_eq!(fill.color_at(x, y), colour, "{pattern:?} at ({x}, {y})");
    }
}

#[test]
fn pattern_extreme_coordinates_and_parameters() {
    const COORDS: [i32; 7] = [i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX];
    const PARAMS: [u32; 6] = [0, 1, 2, 1 << 31, u32::MAX - 1, u32::MAX];
    for a in PARAMS {
        for b in PARAMS {
            for x in COORDS {
                for y in COORDS {
                    check_patterns(a, b, x, y);
                }
            }
        }
    }
}

proptest! {
    #[test]
    fn pattern_matches_its_documentation(a in any_u32(), b in any_u32(), x in any_i32(), y in any_i32()) {
        check_patterns(a, b, x, y);
    }
}

// ----------------------------------------------------------------- gradients

/// The stops a gradient of capacity `n` has to hold after `attempts`, sorted by
/// position, and the two gradients built from them.
fn build<const N: usize>(
    attempts: &[(f32, Rgb565)],
) -> (
    LinearGradient<Rgb565, N>,
    RadialGradient<Rgb565, N>,
    Vec<(f32, Rgb565)>,
) {
    let mut linear = LinearGradient::<Rgb565, N>::new(GradientDirection::Horizontal);
    let mut radial = RadialGradient::<Rgb565, N>::new(Point::new(i32::MIN, i32::MAX));
    let mut accepted: Vec<(f32, Rgb565)> = Vec::new();

    for &(position, colour) in attempts {
        let results = [
            linear.add_stop(position, colour),
            radial.add_stop(position, colour),
        ];
        for result in results {
            if !(0.0..=1.0).contains(&position) {
                assert!(
                    matches!(result, Err(ChartError::InvalidConfiguration)),
                    "{position}: {result:?}"
                );
            } else if accepted.len() == N {
                assert!(
                    matches!(result, Err(ChartError::MemoryFull)),
                    "{position}: {result:?}"
                );
            } else {
                assert!(result.is_ok(), "{position}: {result:?}");
            }
        }
        if (0.0..=1.0).contains(&position) && accepted.len() < N {
            accepted.push((position, colour));
        }
        assert_eq!(linear.stop_count(), accepted.len());
        assert_eq!(linear.is_valid(), accepted.len() >= 2);
        assert_eq!(radial.is_valid(), accepted.len() >= 2);
    }

    // Stable: stops at the same position keep the order they were added in.
    accepted.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("positions are in 0..=1"));
    (linear, radial, accepted)
}

/// Checks a lookup that returns the colour of the nearest stop.
///
/// Which of several stops at one position wins is left open.
fn check_nearest(stops: &[(f32, Rgb565)], query: f32, got: Option<Rgb565>) {
    if stops.len() < 2 {
        assert_eq!(got, None);
        return;
    }
    let got = got.expect("two or more stops give a colour");
    if query.is_nan() {
        assert_eq!(got, stops[0].1, "NaN gives the first stop's colour");
        return;
    }
    let query = f64::from(query.clamp(0.0, 1.0));
    let distance = |p: f32| (f64::from(p) - query).abs();
    let nearest = stops.iter().map(|s| distance(s.0)).fold(f64::MAX, f64::min);
    // The tolerance covers the rounding of the half-way point.
    assert!(
        stops
            .iter()
            .any(|s| s.1 == got && distance(s.0) <= nearest + 1.0e-6),
        "{got:?} at {query} is not the colour of a nearest stop of {stops:?}"
    );
}

fn check_capacity<const N: usize>(attempts: &[(f32, Rgb565)], queries: &[f32]) {
    let (linear, radial, stops) = build::<N>(attempts);
    let positions = stops.iter().map(|s| s.0);
    for query in queries.iter().copied().chain(positions) {
        check_nearest(&stops, query, linear.color_at(query));
        check_nearest(&stops, query, radial.color_at_distance(query));
        if !query.is_nan() {
            let clamped = query.clamp(0.0, 1.0);
            assert_eq!(linear.color_at(query), linear.color_at(clamped));
            assert_eq!(
                radial.color_at_distance(query),
                radial.color_at_distance(clamped)
            );
        }
        #[cfg(feature = "color-support")]
        {
            use embedded_charts::style::{GradientInterpolation, RadialGradientInterpolation};
            check_blend(&stops, query, linear.interpolated_color_at(query));
            check_blend(&stops, query, radial.interpolated_color_at_distance(query));
        }
    }
}

fn check_all_capacities(attempts: &[(f32, Rgb565)], queries: &[f32]) {
    check_capacity::<0>(attempts, queries);
    check_capacity::<1>(attempts, queries);
    check_capacity::<2>(attempts, queries);
    check_capacity::<3>(attempts, queries);
    check_capacity::<8>(attempts, queries);
}

const SPECIAL: [f32; 11] = [
    f32::NAN,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::MAX,
    f32::MIN,
    -1.0,
    -0.0,
    f32::from_bits(1),
    0.5,
    1.0,
    2.0,
];

#[test]
fn gradient_special_positions_and_queries() {
    let attempts: Vec<_> = SPECIAL
        .iter()
        .chain(SPECIAL.iter().rev())
        .enumerate()
        .map(|(i, &p)| (p, Rgb565::from(RawU16::new(i as u16 * 2_749))))
        .collect();
    // Every prefix, so that 0, 1, 2 and a full gradient are all queried.
    for len in 0..=attempts.len() {
        check_all_capacities(&attempts[..len], &SPECIAL);
    }
}

#[test]
fn gradient_stops_all_at_one_position() {
    for p in [0.0, 0.5, 1.0] {
        let attempts = [(p, Rgb565::new(31, 0, 0)); 9];
        check_all_capacities(&attempts, &SPECIAL);
    }
}

proptest! {
    #[test]
    fn gradient_any_stops_and_queries(
        attempts in stops(),
        queries in proptest::collection::vec(position(), 1..12),
    ) {
        check_all_capacities(&attempts, &queries);
    }
}

// ------------------------------------------------------------------ palettes

fn check_palette<const N: usize>(colours: &[Rgb565], index: usize) {
    let mut palette = ColorPalette::<Rgb565, N>::new();
    assert_eq!(palette.next_color(), None);
    assert_eq!(palette.get_color(usize::MAX), None);

    for (i, &colour) in colours.iter().enumerate() {
        let result = palette.add_color(colour);
        if i < N {
            assert!(result.is_ok());
        } else {
            assert!(matches!(result, Err(DataError::BufferFull)));
        }
        // Cycle while the palette grows.
        assert_eq!(palette.next_color().is_some(), N > 0);
    }

    let held = &colours[..colours.len().min(N)];
    assert_eq!(palette.as_slice(), held);
    assert_eq!(palette.len(), held.len());
    assert_eq!(palette.is_empty(), held.is_empty());
    for index in [index, 0, N, usize::MAX] {
        assert_eq!(palette.get_color(index), held.get(index).copied());
    }

    palette.reset();
    for i in 0..2 * held.len() + 1 {
        let expected = (!held.is_empty()).then(|| held[i % held.len()]);
        assert_eq!(palette.next_color(), expected);
    }

    match ColorPalette::<Rgb565, N>::from_colors(colours) {
        Ok(palette) => assert_eq!(palette.as_slice(), colours),
        Err(error) => {
            assert!(colours.len() > N);
            assert!(matches!(error, DataError::BufferFull));
        }
    }
}

proptest! {
    #[test]
    fn palette_any_capacity_and_index(
        colours in proptest::collection::vec(colour(), 0..20),
        index in prop_oneof![Just(usize::MAX), 0usize..24, any::<usize>()],
    ) {
        check_palette::<0>(&colours, index);
        check_palette::<1>(&colours, index);
        check_palette::<8>(&colours, index);
    }
}

// ------------------------------------------------------------ colour helpers

#[cfg(feature = "color-support")]
fn channels(c: Rgb565) -> [u8; 3] {
    use embedded_graphics::pixelcolor::RgbColor;
    [c.r(), c.g(), c.b()]
}

/// Every channel of `got` lies within the range of that channel in `ends`.
#[cfg(feature = "color-support")]
fn assert_between(got: Rgb565, ends: &[Rgb565]) {
    for (i, value) in channels(got).into_iter().enumerate() {
        let range = ends.iter().map(|&c| channels(c)[i]);
        assert!(
            range.clone().min().is_some_and(|min| min <= value)
                && range.max().is_some_and(|max| value <= max),
            "{got:?} is not between {ends:?}"
        );
    }
}

/// Checks a blended lookup against the stops on either side of the query.
#[cfg(feature = "color-support")]
fn check_blend(stops: &[(f32, Rgb565)], query: f32, got: Option<Rgb565>) {
    if stops.len() < 2 {
        assert_eq!(got, None);
        return;
    }
    let got = got.expect("two or more stops give a colour");
    if query.is_nan() {
        assert_eq!(got, stops[0].1, "NaN gives the first stop's colour");
        return;
    }
    let query = query.clamp(0.0, 1.0);
    let first = stops[0].0;
    let last = stops[stops.len() - 1].0;
    // Outside the stops, the nearest end counts.
    let at = query.max(first).min(last);
    let below = stops
        .iter()
        .map(|s| s.0)
        .filter(|&p| p <= at)
        .fold(first, f32::max);
    let above = stops
        .iter()
        .map(|s| s.0)
        .filter(|&p| p >= at)
        .fold(last, f32::min);
    let ends: Vec<_> = stops
        .iter()
        .filter(|s| s.0 == below || s.0 == above)
        .map(|s| s.1)
        .collect();
    assert_between(got, &ends);
}

#[cfg(feature = "color-support")]
mod colour_support {
    use super::*;
    use embedded_charts::style::{ColorInterpolation, ColorUtils};
    use embedded_graphics::pixelcolor::RgbColor;

    fn check_interpolate(from: Rgb565, to: Rgb565, t: f32) {
        let got = Rgb565::interpolate(from, to, t);
        assert_between(got, &[from, to]);
        if t.is_nan() || t <= 0.0 {
            assert_eq!(got, from, "t = {t}");
        } else if t >= 1.0 {
            assert_eq!(got, to, "t = {t}");
        }
    }

    #[test]
    fn interpolate_special_factors() {
        for t in SPECIAL {
            check_interpolate(Rgb565::BLACK, Rgb565::WHITE, t);
            check_interpolate(Rgb565::WHITE, Rgb565::BLACK, t);
        }
    }

    /// Multi-byte characters around the slice boundaries of the parser.
    #[test]
    fn from_hex_multi_byte() {
        for text in [
            "",
            "#",
            "é",
            "#é",
            "#é0000",
            "#0é000",
            "#000é0",
            "#0000é",
            "#€€",
            "#🎨00",
            "#00🎨",
            "é000000",
            "＃000000",
            "#０0000",
            "#+1+1+1",
            "#000000\0",
        ] {
            assert_eq!(ColorUtils::from_hex(text), None, "{text:?}");
        }
    }

    #[test]
    fn contrasting_color_of_every_rgb565() {
        for raw in 0..=u16::MAX {
            let got = ColorUtils::contrasting_color(Rgb565::from(RawU16::new(raw)));
            assert!(
                got == Rgb565::BLACK || got == Rgb565::WHITE,
                "{raw:#06x}: {got:?}"
            );
        }
    }

    /// `#` and six ASCII hex digits, the only accepted form.
    fn is_hex_colour(text: &str) -> bool {
        text.strip_prefix('#')
            .is_some_and(|d| d.len() == 6 && d.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    proptest! {
        #[test]
        fn interpolate_any_factor(from in colour(), to in colour(), t in position()) {
            check_interpolate(from, to, t);
        }

        #[test]
        fn from_hex_any_string(
            text in prop_oneof![
                any::<String>(),
                "#\\PC{0,8}",
                "#[0-9a-fA-F+é€]{0,8}",
                "#[0-9a-fA-F]{6}",
            ],
        ) {
            prop_assert_eq!(ColorUtils::from_hex(&text).is_some(), is_hex_colour(&text));
        }
    }
}
