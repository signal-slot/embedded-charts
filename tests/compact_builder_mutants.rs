//! What `CompactLegendBuilder` does with the labels and options it is given,
//! where a mistake would pass the other tests: labels are taken as they are,
//! and the last call of an option wins.

use embedded_charts::error::ChartError;
use embedded_charts::legend::{
    CompactLegend, CompactLegendBuilder, Legend, LegendBuilder, LegendOrientation, LegendPosition,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

type Builder = CompactLegendBuilder<Rgb565>;

fn with_labels(labels: &[&str]) -> Builder {
    labels.iter().fold(Builder::new(), |builder, label| {
        builder.add_simple_entry(label, Rgb565::RED).unwrap()
    })
}

fn labels(legend: &CompactLegend<Rgb565>) -> Vec<&str> {
    legend.entries().iter().map(|e| e.label.as_str()).collect()
}

#[test]
fn an_empty_label_is_accepted() {
    assert!(Builder::new().add_simple_entry("", Rgb565::RED).is_ok());
}

#[test]
fn an_empty_label_takes_one_of_the_eight_places() {
    let full = with_labels(&["", "b", "c", "d", "e", "f", "g", "h"]);
    assert!(matches!(
        full.add_simple_entry("i", Rgb565::RED),
        Err(ChartError::InvalidConfiguration)
    ));
}

#[test]
fn build_keeps_an_entry_with_an_empty_label() {
    let legend = with_labels(&["a", "", "c"]).build().unwrap();
    assert_eq!(labels(&legend), ["a", "", "c"]);
}

#[test]
fn the_label_limit_counts_bytes_not_characters() {
    // 9 characters, 18 bytes.
    assert!(matches!(
        Builder::new().add_simple_entry("ééééééééé", Rgb565::RED),
        Err(ChartError::InvalidConfiguration)
    ));
}

#[test]
fn spaces_around_a_label_are_kept() {
    let legend = with_labels(&[" a "]).build().unwrap();
    assert_eq!(labels(&legend), [" a "]);
}

#[test]
fn entries_with_the_same_label_are_all_kept() {
    let legend = with_labels(&["a", "b", "a"]).build().unwrap();
    assert_eq!(labels(&legend), ["a", "b", "a"]);
}

#[test]
fn the_last_position_wins() {
    let legend = Builder::new()
        .position(LegendPosition::Bottom)
        .position(LegendPosition::TopLeft)
        .build()
        .unwrap();
    assert_eq!(legend.position(), LegendPosition::TopLeft);
}

#[test]
fn the_last_orientation_wins() {
    let legend = Builder::new()
        .orientation(LegendOrientation::Horizontal)
        .orientation(LegendOrientation::Vertical)
        .build()
        .unwrap();
    assert_eq!(legend.orientation(), LegendOrientation::Vertical);
}
