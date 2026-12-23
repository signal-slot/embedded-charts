//! `with_title` keeps titles within the 64 bytes of `ChartConfig::title`: a
//! longer one is cut at the last character boundary that fits.

#![cfg(any(
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "scatter",
    feature = "stacked-bars",
    feature = "stacked-lines"
))]

// The stacked builders have their own `build`.
#[allow(unused_imports)]
use embedded_charts::chart::ChartBuilder;
use embedded_graphics::pixelcolor::Rgb565;

/// Titles to set, each with the title that must be stored.
fn cases() -> Vec<(String, String)> {
    let a = |n: usize| "a".repeat(n);
    vec![
        (String::new(), String::new()),
        (a(64), a(64)),
        (a(65), a(64)),
        (a(200), a(64)),
        // Two, three and four byte characters ending exactly on the limit.
        (a(62) + "é", a(62) + "é"),
        (a(61) + "€", a(61) + "€"),
        (a(60) + "😀", a(60) + "😀"),
        // The same characters across the limit are left out whole.
        (a(63) + "é", a(63)),
        (a(62) + "€", a(62)),
        (a(63) + "€", a(63)),
        (a(61) + "😀", a(61)),
        (a(63) + "😀", a(63)),
        // Nothing after the first character that does not fit is kept.
        (a(63) + "éb", a(63)),
        ("é".repeat(33), "é".repeat(32)),
        ("€".repeat(22), "€".repeat(21)),
    ]
}

/// Checks every case on a fresh builder and on one that already has a title.
macro_rules! title_tests {
    ($builder:ty) => {
        #[allow(unused_imports)]
        use super::ChartBuilder;

        #[test]
        fn sets_and_shortens() {
            for (title, expected) in cases() {
                let chart = <$builder>::new().with_title(&title).build().unwrap();
                assert_eq!(
                    chart.config().title.as_deref(),
                    Some(expected.as_str()),
                    "title of {} bytes",
                    title.len()
                );
            }
        }

        #[test]
        fn replaces_an_existing_title() {
            for (title, expected) in cases() {
                let chart = <$builder>::new()
                    .with_title("Old title")
                    .with_title(&title)
                    .build()
                    .unwrap();
                assert_eq!(
                    chart.config().title.as_deref(),
                    Some(expected.as_str()),
                    "title of {} bytes",
                    title.len()
                );
            }
        }
    };
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::chart::LineChartBuilder;

    title_tests!(LineChartBuilder<Rgb565>);
}

#[cfg(all(feature = "line", feature = "animations"))]
mod animated_line {
    use super::*;
    use embedded_charts::chart::AnimatedLineChartBuilder;

    title_tests!(AnimatedLineChartBuilder<Rgb565>);
}

#[cfg(feature = "line")]
mod curve {
    use super::*;
    use embedded_charts::chart::CurveChartBuilder;

    title_tests!(CurveChartBuilder<Rgb565>);
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::BarChartBuilder;

    title_tests!(BarChartBuilder<Rgb565>);
}

#[cfg(all(feature = "bar", feature = "animations"))]
mod animated_bar {
    use super::*;
    use embedded_charts::chart::AnimatedBarChartBuilder;

    title_tests!(AnimatedBarChartBuilder<Rgb565>);
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::PieChartBuilder;

    title_tests!(PieChartBuilder<Rgb565>);
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::ScatterChartBuilder;

    title_tests!(ScatterChartBuilder<Rgb565>);
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked_bar {
    use super::*;
    use embedded_charts::chart::AnimatedStackedBarChartBuilder;

    title_tests!(AnimatedStackedBarChartBuilder<Rgb565>);
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked_line {
    use super::*;
    use embedded_charts::chart::AnimatedStackedLineChartBuilder;

    title_tests!(AnimatedStackedLineChartBuilder<Rgb565>);
}
