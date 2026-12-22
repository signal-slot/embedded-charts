//! `Padding` and `Margins` totals of the legend style saturate at `u32::MAX`.

use embedded_charts::legend::style::{Margins, Padding};

const PADDING_HORIZONTAL: u32 = Padding::new(1, u32::MAX, 2, u32::MAX).horizontal();
const PADDING_VERTICAL: u32 = Padding::new(u32::MAX, 1, u32::MAX, 2).vertical();
const MARGINS_HORIZONTAL: u32 = Margins::new(1, u32::MAX, 2, u32::MAX).horizontal();
const MARGINS_VERTICAL: u32 = Margins::new(u32::MAX, 1, u32::MAX, 2).vertical();

#[test]
fn totals_of_ordinary_values_are_sums() {
    let padding = Padding::new(1, 2, 3, 4);
    assert_eq!((padding.horizontal(), padding.vertical()), (6, 4));

    let margins = Margins::new(5, 6, 7, 8);
    assert_eq!((margins.horizontal(), margins.vertical()), (14, 12));

    let exact = Padding::new(u32::MAX - 1, u32::MAX, 1, 0);
    assert_eq!((exact.horizontal(), exact.vertical()), (u32::MAX, u32::MAX));
}

#[test]
fn padding_saturates_with_one_side_at_max() {
    for padding in [
        Padding::new(u32::MAX, u32::MAX, 1, 1),
        Padding::new(1, 1, u32::MAX, u32::MAX),
    ] {
        assert_eq!(padding.horizontal(), u32::MAX);
        assert_eq!(padding.vertical(), u32::MAX);
    }
}

#[test]
fn margins_saturate_with_one_side_at_max() {
    for margins in [
        Margins::new(u32::MAX, u32::MAX, 1, 1),
        Margins::new(1, 1, u32::MAX, u32::MAX),
    ] {
        assert_eq!(margins.horizontal(), u32::MAX);
        assert_eq!(margins.vertical(), u32::MAX);
    }
}

#[test]
fn totals_saturate_with_both_sides_at_max() {
    let padding = Padding::all(u32::MAX);
    assert_eq!(padding.horizontal(), u32::MAX);
    assert_eq!(padding.vertical(), u32::MAX);

    let margins = Margins::all(u32::MAX);
    assert_eq!(margins.horizontal(), u32::MAX);
    assert_eq!(margins.vertical(), u32::MAX);
}

#[test]
fn totals_saturate_in_a_const() {
    assert_eq!(PADDING_HORIZONTAL, u32::MAX);
    assert_eq!(PADDING_VERTICAL, u32::MAX);
    assert_eq!(MARGINS_HORIZONTAL, u32::MAX);
    assert_eq!(MARGINS_VERTICAL, u32::MAX);
}
