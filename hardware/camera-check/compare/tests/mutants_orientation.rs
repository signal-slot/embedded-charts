//! Tests from a mutation run over the orientation warning: what
//! `orientation.rs` does not pin.

use camera_compare::compare::{compare, Params};
use camera_compare::img::Image;
use camera_compare::orientation::warning;

/// A white strip along the top, which `--ignore` leaves out, and below it
/// two blocks of brightness `level`. `mirrored` turns the blocks left to right.
fn picture(level: f32, mirrored: bool) -> Image {
    let mut img = Image::new(320, 240);
    for y in 0..240 {
        for x in 0..320 {
            let across = if mirrored { 319 - x } else { x };
            if y < 16 {
                img.set(x, y, [1.0; 3]);
            } else if (40..120).contains(&across) && (64..160).contains(&y)
                || (160..200).contains(&across) && (120..200).contains(&y)
            {
                img.set(x, y, [level; 3]);
            }
        }
    }
    img
}

/// A picture counts only when a cell outside the ignored areas is brighter
/// than the lit threshold: a faint one gives no warning however well it fits
/// the mirrored reference, also when it is exactly as bright as the threshold.
#[test]
fn a_picture_not_above_the_lit_threshold_does_not_warn() {
    let reference = picture(0.8, false);
    let mut p = Params {
        ignore: vec![[0, 0, 320, 16]],
        ..Params::default()
    };
    // The strip is as bright in both, so the blocks stay at 0.125.
    let outcome = compare(&picture(0.125, true), &reference, &p);
    let cells = outcome.normalized.block_means(p.cell);
    let brightest = cells
        .pixels
        .iter()
        .zip(&outcome.ignored)
        .filter(|(_, &ignored)| !ignored)
        .map(|(c, _)| c[0])
        .fold(0.0, f32::max);
    assert_eq!(brightest, 0.125);

    assert_eq!(warning(&outcome, &reference, &p), None);
    p.lit_threshold = 0.125;
    assert_eq!(warning(&outcome, &reference, &p), None);
    // The same picture warns as soon as it counts as lit.
    p.lit_threshold = 0.124;
    let text = warning(&outcome, &reference, &p).expect("a warning");
    assert!(text.contains("mirrored left to right"), "{text}");
}

/// A reference whose cells all have the same mean fits nothing: its
/// correlation is 0, not undefined, so a picture that fits the mirrored one
/// warns. The cells at the right edge are narrower, so mirroring changes them.
#[test]
fn a_reference_of_equal_cells_does_not_hide_a_mirrored_picture() {
    let columns = |mirrored: bool| {
        let mut img = Image::new(320, 240);
        for y in 0..240 {
            for x in 0..320 {
                let across = if mirrored { 319 - x } else { x };
                // Half of the columns of each cell: 50 of 100, or 10 of 20.
                if (50..100).contains(&(across % 100)) || across >= 310 {
                    img.set(x, y, [1.0; 3]);
                }
            }
        }
        img
    };
    let reference = columns(false);
    let p = Params {
        cell: 100,
        ..Params::default()
    };
    let means = reference.block_means(p.cell);
    assert!(means.pixels.iter().all(|&c| c == [0.5; 3]));

    let outcome = compare(&columns(true), &reference, &p);
    let text = warning(&outcome, &reference, &p).expect("a warning");
    assert!(text.contains("mirrored left to right"), "{text}");
}

/// The warning for a picture with three blocks of cells: one where the
/// reference has its only block, one mirrored from it, and one in the middle,
/// which mirroring keeps. All are centred from top to bottom, so flipping
/// changes nothing and a half turn is the same as mirroring.
fn blocks(own: f32, mirrored: f32, middle_rows: usize) -> Option<String> {
    let block = |img: &mut Image, left: usize, width: usize, rows: usize, level: f32| {
        for y in (15 - rows / 2) * 8..(15 + rows / 2) * 8 {
            for x in left * 8..(left + width) * 8 {
                img.set(x, y, [level; 3]);
            }
        }
    };
    let mut reference = Image::new(320, 240);
    block(&mut reference, 4, 6, 6, 1.0);
    let mut picture = Image::new(320, 240);
    block(&mut picture, 4, 6, 6, own);
    block(&mut picture, 30, 6, 6, mirrored);
    block(&mut picture, 14, 12, middle_rows, 1.0);

    let p = Params::default();
    let outcome = compare(&picture, &reference, &p);
    // Black and white are in both, so matching the levels changes nothing.
    assert_eq!(outcome.normalized, picture);
    warning(&outcome, &reference, &p)
}

/// Another orientation must correlate better by more than 0.05. Both pictures
/// correlate with the mirrored reference at 0.71 to 0.74.
#[test]
fn a_small_lead_does_not_warn() {
    // A lead of 0.030.
    assert_eq!(blocks(0.96, 1.0, 0), None);
    // A lead of 0.078.
    let text = blocks(0.9, 1.0, 0).expect("a warning");
    assert!(text.contains("mirrored left to right"), "{text}");
}

/// The other orientation must also fit: a correlation of 0.5 or more. The
/// block in the middle lowers it; the lead stays above 0.5 in both pictures.
#[test]
fn a_poor_fit_does_not_warn_however_large_its_lead() {
    // A correlation of 0.455 with the mirrored reference.
    assert_eq!(blocks(0.0, 1.0, 10), None);
    // A correlation of 0.559.
    let text = blocks(0.0, 1.0, 6).expect("a warning");
    assert!(text.contains("mirrored left to right"), "{text}");
}
