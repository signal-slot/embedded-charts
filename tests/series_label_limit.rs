//! Series labels are stored in 32 bytes: longer labels are cut at a UTF-8
//! character boundary instead of being dropped.

use embedded_charts::data::point::Point2D;
use embedded_charts::data::series::{MultiSeries, StaticDataSeries};

type Series = StaticDataSeries<Point2D, 4>;

const EXACT: &str = "abcdefghijklmnopqrstuvwxyz012345";
const OVER: &str = "abcdefghijklmnopqrstuvwxyz0123456";
const LONG: &str = "Outside temperature, north wall, in degrees Celsius";
const LONG_CUT: &str = "Outside temperature, north wall,";

/// `(label, expected)`: a 2-, 3- or 4-byte character at every position where it
/// lies across byte 32 is dropped whole, together with everything after it.
const ACROSS_LIMIT: [(&str, &str); 7] = [
    // 2 bytes, starting at byte 31
    (
        "abcdefghijklmnopqrstuvwxyz01234étail",
        "abcdefghijklmnopqrstuvwxyz01234",
    ),
    // 3 bytes, starting at byte 30 and 31
    (
        "abcdefghijklmnopqrstuvwxyz0123€tail",
        "abcdefghijklmnopqrstuvwxyz0123",
    ),
    (
        "abcdefghijklmnopqrstuvwxyz01234€tail",
        "abcdefghijklmnopqrstuvwxyz01234",
    ),
    // 4 bytes, starting at byte 29, 30 and 31
    (
        "abcdefghijklmnopqrstuvwxyz012🚀tail",
        "abcdefghijklmnopqrstuvwxyz012",
    ),
    (
        "abcdefghijklmnopqrstuvwxyz0123🚀tail",
        "abcdefghijklmnopqrstuvwxyz0123",
    ),
    (
        "abcdefghijklmnopqrstuvwxyz01234🚀tail",
        "abcdefghijklmnopqrstuvwxyz01234",
    ),
    // only multi-byte characters: 11 * 3 = 33 bytes
    ("€€€€€€€€€€€", "€€€€€€€€€€"),
];

#[test]
fn static_series_keeps_exactly_32_bytes() {
    assert_eq!(EXACT.len(), 32);
    let mut series = Series::new();
    series.set_label(EXACT);
    assert_eq!(series.label(), Some(EXACT));

    // A multi-byte character ending exactly at byte 32 stays.
    let ends_at_limit = "abcdefghijklmnopqrstuvwxyz01🚀";
    assert_eq!(ends_at_limit.len(), 32);
    series.set_label(ends_at_limit);
    assert_eq!(series.label(), Some(ends_at_limit));
}

#[test]
fn static_series_cuts_33_bytes_to_32() {
    assert_eq!(OVER.len(), 33);
    let mut series = Series::new();
    series.set_label(OVER);
    assert_eq!(series.label(), Some(EXACT));
}

#[test]
fn static_series_drops_characters_lying_across_the_limit() {
    for (label, expected) in ACROSS_LIMIT {
        let mut series = Series::new();
        series.set_label(label);
        assert_eq!(series.label(), Some(expected), "label {label:?}");
    }
}

#[test]
fn static_series_long_label_replaces_existing_label() {
    let mut series = Series::with_label("old");
    series.set_label(LONG);
    assert_eq!(series.label(), Some(LONG_CUT));
}

#[test]
fn static_series_with_label_cuts_long_label() {
    assert_eq!(Series::with_label(LONG).label(), Some(LONG_CUT));
}

#[test]
fn static_series_keeps_empty_label() {
    assert_eq!(Series::with_label("").label(), Some(""));
}

#[test]
fn push_series_cuts_long_label() {
    let mut multi = MultiSeries::<Point2D, 2, 4>::new();
    assert_eq!(multi.push_series(LONG).unwrap().label(), Some(LONG_CUT));
    assert_eq!(multi.get_series(0).unwrap().label(), Some(LONG_CUT));
    assert_eq!(multi.push_series("").unwrap().label(), None);
}

/// Pushes `label` into a fresh `MultiSeries` and checks the stored label.
fn check_push_series(label: &str, expected: &str) {
    let mut multi = MultiSeries::<Point2D, 2, 4>::new();
    let pushed = multi.push_series(label).unwrap().label();
    assert_eq!(pushed, Some(expected), "label {label:?}");
    let stored = multi.get_series(0).unwrap().label();
    assert_eq!(stored, Some(expected), "label {label:?}");
}

#[test]
fn push_series_drops_characters_lying_across_the_limit() {
    for (label, expected) in ACROSS_LIMIT {
        check_push_series(label, expected);
    }
}

#[test]
fn push_series_keeps_exactly_32_bytes() {
    assert_eq!(EXACT.len(), 32);
    check_push_series(EXACT, EXACT);
}

#[test]
fn push_series_cuts_33_bytes_to_32() {
    assert_eq!(OVER.len(), 33);
    check_push_series(OVER, EXACT);
}

#[cfg(feature = "animations")]
mod sliding_window {
    use super::*;
    use embedded_charts::data::series::SlidingWindowSeries;

    type Window = SlidingWindowSeries<Point2D, 4>;

    #[test]
    fn keeps_exactly_32_bytes() {
        let mut series = Window::new();
        series.set_label(EXACT);
        assert_eq!(series.label(), Some(EXACT));
    }

    #[test]
    fn cuts_33_bytes_to_32() {
        let mut series = Window::new();
        series.set_label(OVER);
        assert_eq!(series.label(), Some(EXACT));
    }

    #[test]
    fn drops_characters_lying_across_the_limit() {
        for (label, expected) in ACROSS_LIMIT {
            let mut series = Window::new();
            series.set_label(label);
            assert_eq!(series.label(), Some(expected), "label {label:?}");
        }
    }

    #[test]
    fn long_label_replaces_existing_label() {
        let mut series = Window::with_label("old");
        series.set_label(LONG);
        assert_eq!(series.label(), Some(LONG_CUT));
    }

    #[test]
    fn with_label_cuts_long_label() {
        assert_eq!(Window::with_label(LONG).label(), Some(LONG_CUT));
    }

    #[test]
    fn keeps_empty_label() {
        assert_eq!(Window::with_label("").label(), Some(""));
    }
}
