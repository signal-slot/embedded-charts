//! Readability checks for the colour themes in `src/style/themes.rs`.
//!
//! All measurements start from the `Rgb565` value a display receives, with
//! each 5/6/5-bit channel scaled to 8 bits, and use `std`'s `f64`, so the
//! results do not depend on the library's maths backend.
//!
//! # Thresholds
//!
//! **Text** (a): WCAG 2.x contrast ratio against the background of at least
//! 4.5 (success criterion 1.4.3, normal-size text).
//!
//! **Data lines against the background** (b): contrast ratio of at least 3.0,
//! the WCAG 2.1 minimum for graphical objects that are needed to understand
//! the content (success criterion 1.4.11). A luminance ratio is the right
//! measure here because a thin line is mostly seen by its lightness; the eye
//! resolves hue poorly in narrow strokes.
//!
//! **Primary against secondary** (b): two series may have equal lightness and
//! still be easy to tell apart by hue, so a luminance ratio is the wrong
//! measure. The distance is taken in CIELAB (D65), with each axis divided by
//! the just noticeable difference measured for thin lines: D. A. Szafir,
//! "Modeling Color Difference for Visualization Design", IEEE TVCG 24(1),
//! 2018, table 2, the thinnest line (0.05 degrees, 2 px on the study's
//! screens). A 1 or 2 px line on a small embedded panel is no wider than that.
//! The values are L* 15.35, a* 13.92 and b* 19.47, and each is the difference
//! that 50 % of viewers notice. The paper's model is proportional (notice rate
//! = slope x difference), so a normalised distance of 2 is where it predicts
//! that practically every viewer sees the difference. That is the threshold.
//! It does not model colour vision deficiencies.
//!
//! **Status colours against the background** (e): `accent`, `success`,
//! `warning` and `error` draw highlights and state marks, so they are graphical
//! objects too, and the 3.0 of (b) applies to each of them.
//!
//! **Grid** (c): only has to differ from the background; it is meant to be
//! faint.
//!
//! A theme that misses a threshold is marked `#[ignore = "known: ..."]` with
//! the measured value, and `cargo test --test theme_palettes -- --ignored`
//! runs those cases. No case is marked today.

use embedded_charts::style::themes::Theme;
use embedded_graphics::pixelcolor::{BinaryColor, Rgb565, RgbColor, WebColors};

const TEXT_CONTRAST: f64 = 4.5;
const LINE_CONTRAST: f64 = 3.0;
const SERIES_DISTANCE: f64 = 2.0;
/// Just noticeable differences (L*, a*, b*) for the thinnest line studied.
const LINE_JND: [f64; 3] = [15.35, 13.92, 19.47];

/// Linear-light sRGB channels of an `Rgb565` colour.
fn linear_rgb(color: Rgb565) -> [f64; 3] {
    let channel = |value: u8, max: u8| {
        let eight_bit = (f64::from(value) * 255.0 / f64::from(max)).round();
        let s = eight_bit / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    [
        channel(color.r(), Rgb565::MAX_R),
        channel(color.g(), Rgb565::MAX_G),
        channel(color.b(), Rgb565::MAX_B),
    ]
}

fn luminance(color: Rgb565) -> f64 {
    let [r, g, b] = linear_rgb(color);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(a: Rgb565, b: Rgb565) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn lab(color: Rgb565) -> [f64; 3] {
    let [r, g, b] = linear_rgb(color);
    // XYZ relative to the D65 white point.
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f64| {
        if t > (6.0f64 / 29.0).powi(3) {
            t.cbrt()
        } else {
            t / (3.0 * (6.0f64 / 29.0).powi(2)) + 4.0 / 29.0
        }
    };
    [
        116.0 * f(y) - 16.0,
        500.0 * (f(x) - f(y)),
        200.0 * (f(y) - f(z)),
    ]
}

/// CIELAB distance in units of the thin-line just noticeable difference.
fn line_distance(a: Rgb565, b: Rgb565) -> f64 {
    let (a, b) = (lab(a), lab(b));
    (0..3)
        .map(|i| ((a[i] - b[i]) / LINE_JND[i]).powi(2))
        .sum::<f64>()
        .sqrt()
}

fn text_is_readable(theme: Theme<Rgb565>) {
    let ratio = contrast(theme.text, theme.background);
    assert!(ratio >= TEXT_CONTRAST, "text contrast {ratio:.2}");
}

fn primary_shows_on_background(theme: Theme<Rgb565>) {
    let ratio = contrast(theme.primary, theme.background);
    assert!(ratio >= LINE_CONTRAST, "primary contrast {ratio:.2}");
}

fn secondary_shows_on_background(theme: Theme<Rgb565>) {
    let ratio = contrast(theme.secondary, theme.background);
    assert!(ratio >= LINE_CONTRAST, "secondary contrast {ratio:.2}");
}

fn accent_shows_on_background(theme: Theme<Rgb565>) {
    let ratio = contrast(theme.accent, theme.background);
    assert!(ratio >= LINE_CONTRAST, "accent contrast {ratio:.2}");
}

fn success_shows_on_background(theme: Theme<Rgb565>) {
    let ratio = contrast(theme.success, theme.background);
    assert!(ratio >= LINE_CONTRAST, "success contrast {ratio:.2}");
}

fn warning_shows_on_background(theme: Theme<Rgb565>) {
    let ratio = contrast(theme.warning, theme.background);
    assert!(ratio >= LINE_CONTRAST, "warning contrast {ratio:.2}");
}

fn error_shows_on_background(theme: Theme<Rgb565>) {
    let ratio = contrast(theme.error, theme.background);
    assert!(ratio >= LINE_CONTRAST, "error contrast {ratio:.2}");
}

fn series_are_distinct(theme: Theme<Rgb565>) {
    let distance = line_distance(theme.primary, theme.secondary);
    assert!(
        distance >= SERIES_DISTANCE,
        "primary to secondary distance {distance:.2}"
    );
}

fn grid_differs_from_background(theme: Theme<Rgb565>) {
    assert_ne!(theme.grid, theme.background);
}

fn one_bit_text_differs(theme: Theme<BinaryColor>) {
    assert_ne!(theme.text, theme.background, "text vanishes on 1-bit");
}

fn one_bit_primary_differs(theme: Theme<BinaryColor>) {
    assert_ne!(theme.primary, theme.background, "primary vanishes on 1-bit");
}

/// Declares one test: `check` applied to the theme built by `constructor`.
macro_rules! case {
    ($(#[$attr:meta])* $name:ident, $check:ident, $constructor:ident) => {
        #[test]
        $(#[$attr])*
        fn $name() {
            $check(Theme::$constructor());
        }
    };
}

// (a) text against background
case!(light_text, text_is_readable, light);
case!(dark_text, text_is_readable, dark);
case!(vibrant_text, text_is_readable, vibrant);
case!(pastel_text, text_is_readable, pastel);
case!(nature_text, text_is_readable, nature);
case!(ocean_text, text_is_readable, ocean);
case!(sunset_text, text_is_readable, sunset);
case!(cyberpunk_text, text_is_readable, cyberpunk);
case!(minimal_text, text_is_readable, minimal);
case!(retro_text, text_is_readable, retro);

// (b) primary against background
case!(light_primary, primary_shows_on_background, light);
case!(dark_primary, primary_shows_on_background, dark);
case!(vibrant_primary, primary_shows_on_background, vibrant);
case!(pastel_primary, primary_shows_on_background, pastel);
case!(nature_primary, primary_shows_on_background, nature);
case!(ocean_primary, primary_shows_on_background, ocean);
case!(sunset_primary, primary_shows_on_background, sunset);
case!(cyberpunk_primary, primary_shows_on_background, cyberpunk);
case!(minimal_primary, primary_shows_on_background, minimal);
case!(retro_primary, primary_shows_on_background, retro);

// (b) secondary against background
case!(light_secondary, secondary_shows_on_background, light);
case!(dark_secondary, secondary_shows_on_background, dark);
case!(vibrant_secondary, secondary_shows_on_background, vibrant);
case!(pastel_secondary, secondary_shows_on_background, pastel);
case!(nature_secondary, secondary_shows_on_background, nature);
case!(ocean_secondary, secondary_shows_on_background, ocean);
case!(sunset_secondary, secondary_shows_on_background, sunset);
case!(
    cyberpunk_secondary,
    secondary_shows_on_background,
    cyberpunk
);
case!(minimal_secondary, secondary_shows_on_background, minimal);
case!(retro_secondary, secondary_shows_on_background, retro);

// (b) primary against secondary
case!(light_series, series_are_distinct, light);
case!(dark_series, series_are_distinct, dark);
case!(vibrant_series, series_are_distinct, vibrant);
case!(pastel_series, series_are_distinct, pastel);
case!(nature_series, series_are_distinct, nature);
case!(ocean_series, series_are_distinct, ocean);
case!(sunset_series, series_are_distinct, sunset);
case!(cyberpunk_series, series_are_distinct, cyberpunk);
case!(minimal_series, series_are_distinct, minimal);
case!(retro_series, series_are_distinct, retro);

// (e) accent against background
case!(light_accent, accent_shows_on_background, light);
case!(dark_accent, accent_shows_on_background, dark);
case!(vibrant_accent, accent_shows_on_background, vibrant);
case!(pastel_accent, accent_shows_on_background, pastel);
case!(nature_accent, accent_shows_on_background, nature);
case!(ocean_accent, accent_shows_on_background, ocean);
case!(sunset_accent, accent_shows_on_background, sunset);
case!(cyberpunk_accent, accent_shows_on_background, cyberpunk);
case!(minimal_accent, accent_shows_on_background, minimal);
case!(retro_accent, accent_shows_on_background, retro);

// (e) success against background
case!(light_success, success_shows_on_background, light);
case!(dark_success, success_shows_on_background, dark);
case!(vibrant_success, success_shows_on_background, vibrant);
case!(pastel_success, success_shows_on_background, pastel);
case!(nature_success, success_shows_on_background, nature);
case!(ocean_success, success_shows_on_background, ocean);
case!(sunset_success, success_shows_on_background, sunset);
case!(cyberpunk_success, success_shows_on_background, cyberpunk);
case!(minimal_success, success_shows_on_background, minimal);
case!(retro_success, success_shows_on_background, retro);

// (e) warning against background
case!(light_warning, warning_shows_on_background, light);
case!(dark_warning, warning_shows_on_background, dark);
case!(vibrant_warning, warning_shows_on_background, vibrant);
case!(pastel_warning, warning_shows_on_background, pastel);
case!(nature_warning, warning_shows_on_background, nature);
case!(ocean_warning, warning_shows_on_background, ocean);
case!(sunset_warning, warning_shows_on_background, sunset);
case!(cyberpunk_warning, warning_shows_on_background, cyberpunk);
case!(minimal_warning, warning_shows_on_background, minimal);
case!(retro_warning, warning_shows_on_background, retro);

// (e) error against background
case!(light_error, error_shows_on_background, light);
case!(dark_error, error_shows_on_background, dark);
case!(vibrant_error, error_shows_on_background, vibrant);
case!(pastel_error, error_shows_on_background, pastel);
case!(nature_error, error_shows_on_background, nature);
case!(ocean_error, error_shows_on_background, ocean);
case!(sunset_error, error_shows_on_background, sunset);
case!(cyberpunk_error, error_shows_on_background, cyberpunk);
case!(minimal_error, error_shows_on_background, minimal);
case!(retro_error, error_shows_on_background, retro);

// (c) grid against background
case!(light_grid, grid_differs_from_background, light);
case!(dark_grid, grid_differs_from_background, dark);
case!(vibrant_grid, grid_differs_from_background, vibrant);
case!(pastel_grid, grid_differs_from_background, pastel);
case!(nature_grid, grid_differs_from_background, nature);
case!(ocean_grid, grid_differs_from_background, ocean);
case!(sunset_grid, grid_differs_from_background, sunset);
case!(cyberpunk_grid, grid_differs_from_background, cyberpunk);
case!(minimal_grid, grid_differs_from_background, minimal);
case!(retro_grid, grid_differs_from_background, retro);

// 1-bit displays: text
case!(light_one_bit_text, one_bit_text_differs, light);
case!(dark_one_bit_text, one_bit_text_differs, dark);
case!(vibrant_one_bit_text, one_bit_text_differs, vibrant);
case!(pastel_one_bit_text, one_bit_text_differs, pastel);
case!(nature_one_bit_text, one_bit_text_differs, nature);
case!(ocean_one_bit_text, one_bit_text_differs, ocean);
case!(sunset_one_bit_text, one_bit_text_differs, sunset);
case!(cyberpunk_one_bit_text, one_bit_text_differs, cyberpunk);
case!(minimal_one_bit_text, one_bit_text_differs, minimal);
case!(retro_one_bit_text, one_bit_text_differs, retro);

// 1-bit displays: primary
case!(light_one_bit_primary, one_bit_primary_differs, light);
case!(dark_one_bit_primary, one_bit_primary_differs, dark);
case!(vibrant_one_bit_primary, one_bit_primary_differs, vibrant);
case!(pastel_one_bit_primary, one_bit_primary_differs, pastel);
case!(nature_one_bit_primary, one_bit_primary_differs, nature);
case!(ocean_one_bit_primary, one_bit_primary_differs, ocean);
case!(sunset_one_bit_primary, one_bit_primary_differs, sunset);
case!(
    cyberpunk_one_bit_primary,
    one_bit_primary_differs,
    cyberpunk
);
case!(minimal_one_bit_primary, one_bit_primary_differs, minimal);
case!(retro_one_bit_primary, one_bit_primary_differs, retro);

/// The nine colours of a theme, in declaration order.
fn fields<C: embedded_graphics::pixelcolor::PixelColor>(theme: &Theme<C>) -> [C; 9] {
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

fn built_in<C>() -> [(&'static str, Theme<C>); 10]
where
    C: embedded_graphics::pixelcolor::PixelColor + From<Rgb565>,
{
    [
        ("light", Theme::light()),
        ("dark", Theme::dark()),
        ("vibrant", Theme::vibrant()),
        ("pastel", Theme::pastel()),
        ("nature", Theme::nature()),
        ("ocean", Theme::ocean()),
        ("sunset", Theme::sunset()),
        ("cyberpunk", Theme::cyberpunk()),
        ("minimal", Theme::minimal()),
        ("retro", Theme::retro()),
    ]
}

// (d) no two themes are identical
#[test]
fn no_two_themes_are_identical() {
    let themes = built_in::<Rgb565>();
    for (i, (name, theme)) in themes.iter().enumerate() {
        for (other_name, other) in &themes[i + 1..] {
            assert_ne!(
                fields(theme),
                fields(other),
                "{name} and {other_name} are identical"
            );
        }
    }
}

#[test]
fn one_bit_theme_is_the_converted_rgb565_theme() {
    for ((name, color), (_, one_bit)) in built_in::<Rgb565>()
        .iter()
        .zip(built_in::<BinaryColor>().iter())
    {
        assert_eq!(
            fields(one_bit),
            fields(color).map(BinaryColor::from),
            "{name}"
        );
    }
}

const BACKGROUND: Rgb565 = Rgb565::CSS_BLACK;
const PRIMARY: Rgb565 = Rgb565::CSS_RED;
const SECONDARY: Rgb565 = Rgb565::CSS_LIME;
const TEXT: Rgb565 = Rgb565::CSS_WHITE;
const GRID: Rgb565 = Rgb565::CSS_GRAY;
const OVERRIDE: Rgb565 = Rgb565::CSS_BLUE;

fn custom() -> Theme<Rgb565> {
    Theme::new(BACKGROUND, PRIMARY, SECONDARY, TEXT, GRID)
}

/// The fields of [`custom`], in the order of [`fields`].
const CUSTOM: [Rgb565; 9] = [
    BACKGROUND, PRIMARY, SECONDARY, TEXT, GRID, PRIMARY, PRIMARY, SECONDARY, SECONDARY,
];

#[test]
fn new_derives_the_remaining_colors_from_primary_and_secondary() {
    assert_eq!(fields(&custom()), CUSTOM);
}

/// Asserts that `theme` is [`custom`] with only the field at `index` replaced.
fn assert_only_changes(theme: Theme<Rgb565>, index: usize) {
    let mut expected = CUSTOM;
    expected[index] = OVERRIDE;
    assert_eq!(fields(&theme), expected);
}

#[test]
fn with_accent_changes_only_accent() {
    assert_only_changes(custom().with_accent(OVERRIDE), 5);
}

#[test]
fn with_success_changes_only_success() {
    assert_only_changes(custom().with_success(OVERRIDE), 6);
}

#[test]
fn with_warning_changes_only_warning() {
    assert_only_changes(custom().with_warning(OVERRIDE), 7);
}

#[test]
fn with_error_changes_only_error() {
    assert_only_changes(custom().with_error(OVERRIDE), 8);
}
