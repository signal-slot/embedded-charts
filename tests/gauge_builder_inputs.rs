//! Inputs of `GaugeChartBuilder`: titles longer than the title buffer.
#![cfg(feature = "gauge")]

use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::Rgb565;

/// The title the builder stores after each of `titles` is set in turn.
fn title_after(titles: &[&str]) -> Option<String> {
    let mut builder = GaugeChart::<Rgb565>::builder();
    for title in titles {
        builder = builder.with_title(title);
    }
    let chart = builder.build().unwrap();
    chart.config().title.as_deref().map(str::to_owned)
}

#[test]
fn title_of_64_bytes_is_kept_whole() {
    let title = "a".repeat(64);
    assert_eq!(title_after(&[&title]), Some(title));
}

#[test]
fn title_of_65_bytes_is_cut_to_64() {
    let title = format!("{}b", "a".repeat(64));
    assert_eq!(title_after(&[&title]), Some("a".repeat(64)));
}

#[test]
fn title_is_cut_before_a_character_that_crosses_the_limit() {
    // A 2, 3 and 4 byte character starting at every offset that crosses
    // byte 64.
    for c in ['é', '€', '🚀'] {
        for before in (65 - c.len_utf8())..64 {
            let head = "a".repeat(before);
            let title = format!("{head}{c}tail");
            assert_eq!(title_after(&[&title]), Some(head), "{c} at {before}");
        }
    }
}

#[test]
fn character_ending_on_the_limit_is_kept() {
    for c in ['é', '€', '🚀'] {
        let kept = format!("{}{c}", "a".repeat(64 - c.len_utf8()));
        let title = format!("{kept}tail");
        assert_eq!(title_after(&[&title]), Some(kept), "{c}");
    }
}

#[test]
fn empty_title_is_stored() {
    assert_eq!(title_after(&[""]), Some(String::new()));
}

#[test]
fn a_later_title_replaces_the_earlier_one() {
    let long = "n".repeat(100);
    assert_eq!(title_after(&["old", &long]), Some("n".repeat(64)));
    assert_eq!(title_after(&["old", ""]), Some(String::new()));
    assert_eq!(title_after(&[&long, "new"]), Some("new".to_owned()));
}
