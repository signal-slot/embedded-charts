//! Scores, regions and the PASS rule on hand-made grids whose answer can be
//! counted by eye. Written against surviving cargo-mutants mutations.

use camera_compare::compare::{compare, diff_image, normalize, Outcome, Params};
use camera_compare::img::Image;

const GW: usize = 14;
const GH: usize = 10;
const CELL: usize = 4;
const WHITE: [f32; 3] = [1.0; 3];
const RED: [f32; 3] = [1.0, 0.0, 0.0];

type Cell = (usize, usize, [f32; 3]);

/// A 14x10 grid of 4x4-pixel cells, black but for `cells` and four white
/// cells in the ignored top-left corner. Those make black 0 and white 1 the
/// 10 % and 99 % levels of every channel, so matching black level and gain
/// changes nothing and the cells keep the values given here.
fn board(cells: &[Cell]) -> Image {
    let mut img = Image::new(GW * CELL, GH * CELL);
    let anchor = (0..4).map(|x| (x, 0, WHITE));
    for (cx, cy, c) in anchor.chain(cells.iter().copied()) {
        for y in cy * CELL..(cy + 1) * CELL {
            for x in cx * CELL..(cx + 1) * CELL {
                img.set(x, y, c);
            }
        }
    }
    img
}

fn params() -> Params {
    Params {
        cell: CELL,
        lit_threshold: 0.25,
        min_region_cells: 1,
        ignore: vec![[0, 0, 4 * CELL, CELL]],
        ..Params::default()
    }
}

fn run(capture: &[Cell], reference: &[Cell], p: &Params) -> Outcome {
    let cap = board(capture);
    let o = compare(&cap, &board(reference), p);
    assert_eq!(
        o.normalized, cap,
        "the anchor cells keep levels as they are"
    );
    o
}

#[test]
fn documented_defaults() {
    let p = Params::default();
    assert_eq!((p.cell, p.min_region_cells), (8, 3));
    assert_eq!((p.lit_threshold, p.layout_min), (0.15, 0.70));
    assert_eq!((p.colour_tolerance, p.colour_min), (0.12, 0.75));
    assert_eq!(p.present_ratio, 0.40);
    assert!(p.ignore.is_empty());
}

#[test]
fn a_lit_cell_matches_within_one_cell_and_no_further() {
    // The middle, the four edges and two corners: a neighbourhood that wraps
    // to the next row or runs off the grid shows at the edges.
    for (rx, ry) in [(6, 5), (0, 5), (13, 5), (7, 0), (6, 9), (13, 9), (0, 9)] {
        for i in 0..GW * GH {
            let (x, y) = (i % GW, i / GW);
            if x <= 4 && y <= 1 {
                continue; // the anchor cells and their neighbours
            }
            let o = run(&[(x, y, WHITE)], &[(rx, ry, WHITE)], &params());
            let near = x.abs_diff(rx) <= 1 && y.abs_diff(ry) <= 1;
            let at = format!("reference ({rx},{ry}) capture ({x},{y})");
            let want = if near { 1.0 } else { 0.0 };
            assert_eq!((o.layout, o.colour), (want, want), "{at}");
            for (j, &got) in o.mismatch.iter().enumerate() {
                let want = match j {
                    _ if near => None,
                    _ if j == ry * GW + rx => Some(true),
                    _ if j == i => Some(false),
                    _ => None,
                };
                assert_eq!(got, want, "{at}, cell {j}");
            }
        }
    }
}

#[test]
fn layout_is_the_smaller_of_recall_and_precision() {
    let at = |xs: &[usize], y: usize| -> Vec<Cell> { xs.iter().map(|&x| (x, y, WHITE)).collect() };
    let four = at(&[1, 4, 7, 10], 4);
    // Three of four reference cells found; nothing extra.
    let o = run(&four[..3], &four, &params());
    assert_eq!((o.layout, o.colour), (0.75, 0.75));
    // All found, but three extra cells: 4 of 7 are explained.
    let more = [four.clone(), at(&[1, 4, 7], 8)].concat();
    let o = run(&more, &four, &params());
    assert_eq!((o.layout, o.colour), (4.0 / 7.0, 1.0));
    // The other way round: 4 of 7 found.
    let o = run(&four, &more, &params());
    assert_eq!((o.layout, o.colour), (4.0 / 7.0, 4.0 / 7.0));
    // Nothing on either side is a perfect match, but there is no region.
    let o = run(&[], &[], &params());
    assert_eq!((o.layout, o.colour), (1.0, 1.0));
    assert_eq!((o.present, o.regions, o.pass), (0, 0, false));
    assert_eq!(o.grid, (GW, GH));
}

#[test]
fn a_cell_at_the_lit_threshold_is_dark() {
    let lit = |c: [f32; 3], r: [f32; 3]| run(&[(6, 5, c)], &[(6, 5, r)], &params());
    let above = [0.0, 0.25 + 1.0 / 1024.0, 0.0];
    // Reference side: a dark reference cell needs no light in the capture.
    assert_eq!(lit([0.0; 3], [0.25; 3]).layout, 1.0);
    assert_eq!(lit([0.0; 3], above).layout, 0.0);
    // Capture side: a dark capture cell is not extra light.
    assert_eq!(lit([0.25; 3], [0.0; 3]).layout, 1.0);
    assert_eq!(lit(above, [0.0; 3]).layout, 0.0);
    // The brightest channel decides, whichever it is.
    for c in 0..3 {
        let mut p = [0.0; 3];
        p[c] = 0.5;
        assert_eq!(lit([0.0; 3], p).layout, 0.0, "channel {c}");
    }
}

#[test]
fn colour_distance_is_half_the_l1_distance_of_the_chromaticities() {
    for (a, b, d) in [
        (RED, [0.5, 0.5, 0.0], 0.5),
        ([0.5, 0.25, 0.25], [0.25, 0.25, 0.5], 0.25),
        // Not normalised: 1/2 1/4 1/4 against 1/8 3/8 4/8.
        ([0.8, 0.4, 0.4], [0.2, 0.6, 0.8], 0.375),
        ([0.3, 0.9, 0.0], [0.6, 0.1, 0.1], 0.625),
        // Brightness alone is no colour difference.
        ([0.9, 0.6, 0.3], [0.45, 0.3, 0.15], 0.0),
    ] {
        for (cap, reference) in [(a, b), (b, a)] {
            let score = |tolerance: f32| {
                let p = Params {
                    colour_tolerance: tolerance,
                    ..params()
                };
                run(&[(6, 5, cap)], &[(6, 5, reference)], &p).colour
            };
            assert_eq!(score(d + 1e-4), 1.0, "{cap:?} {reference:?}");
            assert_eq!(score(d - 1e-4), 0.0, "{cap:?} {reference:?}");
        }
    }
    // Exactly at the tolerance still counts (0.5 is exact in f32).
    let p = Params {
        colour_tolerance: 0.5,
        ..params()
    };
    let o = run(&[(6, 5, [0.5, 0.5, 0.0])], &[(6, 5, RED)], &p);
    assert_eq!(o.colour, 1.0);
}

#[test]
fn black_counts_as_grey() {
    // Only a negative threshold makes black cells lit; they have no colour,
    // which matches grey and not red.
    let p = Params {
        lit_threshold: -1.0,
        ..params()
    };
    assert_eq!(run(&[], &[(6, 5, WHITE)], &p).colour, 1.0);
    assert_eq!(run(&[], &[(6, 5, RED)], &p).colour, 0.0);
}

#[test]
fn colour_is_weighted_by_the_reference_brightness() {
    let r = [
        (2, 5, RED),
        (6, 5, [0.5, 0.0, 0.0]),
        (10, 5, [0.0, 0.75, 0.0]),
    ];
    let mut c = r;
    // Green filmed as blue: 1.5 of 2.25 is right.
    c[2].2 = [0.0, 0.0, 0.75];
    let o = run(&c, &r, &params());
    assert_eq!((o.layout, o.colour), (1.0, 1.5 / 2.25));
    // The right colour one cell further is good enough.
    let o = run(&[c[0], c[1], c[2], (11, 6, [0.0, 0.5, 0.0])], &r, &params());
    assert_eq!((o.layout, o.colour), (1.0, 1.0));
}

#[test]
fn regions_are_groups_of_lit_cells_with_a_gap_of_at_most_two() {
    let count = |cells: &[(usize, usize)], min: usize| {
        let r: Vec<Cell> = cells.iter().map(|&(x, y)| (x, y, WHITE)).collect();
        let p = Params {
            min_region_cells: min,
            ..params()
        };
        let o = run(&r, &r, &p);
        assert_eq!(o.present, o.regions);
        assert_eq!(o.pass, o.regions > 0);
        o.regions
    };
    assert_eq!(count(&[(2, 5), (5, 5)], 1), 1);
    assert_eq!(count(&[(2, 5), (6, 5)], 1), 2);
    assert_eq!(count(&[(6, 3), (6, 6)], 1), 1);
    assert_eq!(count(&[(6, 3), (6, 7)], 1), 2);
    // The end of one row does not touch the start of the next.
    assert_eq!(count(&[(13, 4), (0, 6)], 1), 2);
    // The smallest size that counts is inclusive, and only lit cells count,
    // not the ring grown around them.
    let sizes = [(2, 4), (2, 5), (7, 4), (7, 5), (7, 6), (12, 8)];
    for (min, want) in [(1, 3), (2, 2), (3, 1), (4, 0)] {
        assert_eq!(count(&sizes, min), want, "min {min}");
    }
}

#[test]
fn a_region_is_present_at_the_given_share_of_its_light() {
    let r = [(6, 4, WHITE), (6, 5, WHITE), (6, 6, [0.5; 3])]; // light 2.5
    let present = |c: &[Cell], ratio: f32| {
        let p = Params {
            present_ratio: ratio,
            ..params()
        };
        let o = run(c, &r, &p);
        assert_eq!(o.regions, 1);
        o.present
    };
    let half = [(6, 4, WHITE), (6, 6, [0.25; 3])]; // light 1.25
    assert_eq!(present(&half, 0.5), 1); // exactly at the ratio
    assert_eq!(present(&half, 0.501), 0);
    // Light in the ring of one cell belongs to the region, light beyond not.
    assert_eq!(present(&[(7, 7, WHITE), (5, 3, [0.25; 3])], 0.5), 1);
    assert_eq!(present(&[(8, 5, WHITE), (6, 8, WHITE)], 0.1), 0);
    // Every region is counted, not only the first.
    let three = [(2, 5, WHITE), (7, 5, WHITE), (12, 5, WHITE)];
    let o = run(&three[1..], &three, &params());
    assert_eq!((o.present, o.regions), (2, 3));
}

#[test]
fn pass_needs_every_criterion_and_accepts_the_exact_minimum() {
    let r: Vec<Cell> = [1, 4, 7, 10].iter().map(|&x| (x, 4, RED)).collect();
    let base = Params {
        layout_min: 0.75,
        colour_min: 0.75,
        ..params()
    };
    let pass = |c: &[Cell], p: &Params| run(c, &r, p).pass;
    // One cell missing: layout and colour are 0.75; the four cells are one
    // region, which is present.
    assert!(pass(&r[..3], &base));
    let layout = Params {
        layout_min: 0.76,
        ..base.clone()
    };
    assert!(!pass(&r[..3], &layout));
    let colour = Params {
        colour_min: 0.76,
        ..base.clone()
    };
    assert!(!pass(&r[..3], &colour));
    let present = Params {
        present_ratio: 0.76,
        ..base.clone()
    };
    assert!(!pass(&r[..3], &present));
    // Only the colour is wrong.
    let blue: Vec<Cell> = r.iter().map(|&(x, y, _)| (x, y, [0.0, 0.0, 1.0])).collect();
    let o = run(&blue, &r, &base);
    assert_eq!((o.layout, o.colour, o.present, o.regions), (1.0, 0.0, 1, 1));
    assert!(!o.pass);
    // No region that counts.
    let none = Params {
        min_region_cells: 5,
        ..base.clone()
    };
    let o = run(&r, &r, &none);
    assert_eq!(
        (o.layout, o.colour, o.regions, o.pass),
        (1.0, 1.0, 0, false)
    );
}

#[test]
fn ignored_rectangles_cover_every_cell_they_touch() {
    let ignored = |rect: [usize; 4]| -> Vec<(usize, usize)> {
        let p = Params {
            ignore: vec![rect],
            ..params()
        };
        let o = compare(&board(&[]), &board(&[]), &p);
        (0..GW * GH)
            .filter(|&i| o.ignored[i])
            .map(|i| (i % GW, i / GW))
            .collect()
    };
    // Cell (3, 5) is the pixels x 12..16, y 20..24.
    assert_eq!(ignored([12, 20, 4, 4]), [(3, 5)]);
    assert_eq!(ignored([13, 21, 1, 1]), [(3, 5)]);
    assert_eq!(ignored([15, 20, 1, 4]), [(3, 5)]);
    assert_eq!(ignored([15, 23, 2, 1]), [(3, 5), (4, 5)]);
    assert_eq!(ignored([15, 23, 1, 2]), [(3, 5), (3, 6)]);
    assert_eq!(ignored([11, 20, 2, 1]), [(2, 5), (3, 5)]);
    assert_eq!(ignored([12, 19, 1, 2]), [(3, 4), (3, 5)]);
    // Any of several rectangles.
    let p = Params {
        ignore: vec![[0, 0, 1, 1], [55, 39, 1, 1]],
        ..params()
    };
    let o = compare(&board(&[]), &board(&[]), &p);
    assert_eq!(o.ignored.iter().filter(|&&i| i).count(), 2);
    assert!(o.ignored[0] && o.ignored[GW * GH - 1]);
}

#[test]
fn ignored_cells_leave_every_score() {
    // A reference cell and an extra capture cell under the ignored strip.
    let r = [(6, 5, WHITE), (9, 9, WHITE)];
    let c = [(6, 5, WHITE), (2, 9, WHITE)];
    let strip = [0, 9 * CELL, GW * CELL, CELL];
    let mut p = params();
    let o = run(&c, &r, &p);
    assert_eq!((o.layout, o.colour), (0.5, 0.5));
    assert_eq!((o.present, o.regions, o.pass), (1, 2, false));
    p.ignore.push(strip);
    let o = run(&c, &r, &p);
    assert_eq!((o.layout, o.colour), (1.0, 1.0));
    assert_eq!((o.present, o.regions, o.pass), (1, 1, true));
    assert!(o.mismatch.iter().all(Option::is_none));
}

/// 10x10 pixels: 20 of `lo`, 60 of `mid`, 20 of `hi`, so `lo` and `hi` are
/// the levels that are matched.
fn levels(lo: [f32; 3], mid: [f32; 3], hi: [f32; 3]) -> Image {
    let mut img = Image::filled(10, 10, mid);
    img.pixels[..20].fill(lo);
    img.pixels[80..].fill(hi);
    img
}

fn assert_levels(got: &Image, lo: [f32; 3], mid: [f32; 3], hi: [f32; 3]) {
    assert_eq!((got.width, got.height), (10, 10));
    for (i, (g, w)) in got
        .pixels
        .iter()
        .zip(&levels(lo, mid, hi).pixels)
        .enumerate()
    {
        for c in 0..3 {
            assert!((g[c] - w[c]).abs() < 1e-5, "pixel {i}: {g:?} {w:?}");
        }
    }
}

#[test]
fn black_level_and_gain_are_matched_per_channel() {
    // Gains 2, 0.5 and 4, each with its own black level.
    let cap = levels([0.1, 0.2, 0.3], [0.2, 0.6, 0.35], [0.4, 1.0, 0.45]);
    let want = levels([0.2, 0.1, 0.0], [0.2, 0.1, 0.0], [0.8, 0.5, 0.6]);
    let n = normalize(&cap, &want);
    assert_levels(&n, [0.2, 0.1, 0.0], [0.4, 0.3, 0.2], [0.8, 0.5, 0.6]);
}

#[test]
fn gain_is_limited_in_both_directions() {
    // A step of 0.05 would need a gain of 20 to fill 0..1; 8 is the most.
    let cap = levels([0.2; 3], [0.225; 3], [0.25; 3]);
    let full = levels([0.0; 3], [0.0; 3], [1.0; 3]);
    assert_levels(&normalize(&cap, &full), [0.0; 3], [0.2; 3], [0.4; 3]);
    // The other way round it would be 1/20; 1/8 is the least.
    let flat = levels([0.2; 3], [0.2; 3], [0.25; 3]);
    let n = normalize(&levels([0.0; 3], [0.4; 3], [1.0; 3]), &flat);
    assert_levels(&n, [0.2; 3], [0.25; 3], [0.325; 3]);
}

#[test]
fn a_flat_channel_takes_the_gain_of_the_brightness() {
    // Blue has no spread in the capture, then none in the reference. The
    // luma step is 0.886 of the red and green step on both sides.
    let cap = levels([0.1, 0.1, 0.3], [0.2, 0.2, 0.31], [0.3, 0.3, 0.32]);
    let r = levels([0.0; 3], [0.0; 3], [0.4, 0.4, 0.0]);
    let g = (0.886 * 0.4) / (0.886 * 0.2 + 0.114 * 0.02);
    let blue = |v: f32| (v - 0.3) * g;
    let n = normalize(&cap, &r);
    assert_levels(
        &n,
        [0.0, 0.0, 0.0],
        [0.2, 0.2, blue(0.31)],
        [0.4, 0.4, blue(0.32)],
    );
    let cap = levels([0.1; 3], [0.2; 3], [0.3; 3]);
    let n = normalize(&cap, &r);
    let g = 0.886 * 0.4 / 0.2;
    assert_levels(&n, [0.0; 3], [0.2, 0.2, 0.1 * g], [0.4, 0.4, 0.2 * g]);
}

#[test]
fn a_flat_picture_is_shifted_but_not_stretched() {
    // Steps of 0.03 are below the minimum range: only the black level moves,
    // so noise on a dark panel does not grow into a chart.
    let cap = levels([0.10; 3], [0.12; 3], [0.13; 3]);
    let r = levels([0.5; 3], [0.5; 3], [1.0; 3]);
    assert_levels(&normalize(&cap, &r), [0.5; 3], [0.52; 3], [0.53; 3]);
    // The same for a flat reference.
    let n = normalize(&r, &cap);
    assert_levels(&n, [0.1; 3], [0.1; 3], [0.6; 3]);
    // 0.0625 is above it and is stretched by 0.5 / 0.0625 = 8.
    let cap = levels([0.0; 3], [0.03125; 3], [0.0625; 3]);
    assert_levels(&normalize(&cap, &r), [0.5; 3], [0.75; 3], [1.0; 3]);
}

#[test]
fn difference_picture_shows_missing_extra_and_ignored_cells() {
    let r = [(6, 5, [0.5, 0.25, 1.0]), (9, 2, [0.75, 0.5, 0.25])];
    let c = [(6, 5, [0.25, 1.0, 0.5]), (12, 8, [0.5, 0.5, 0.25])];
    let (cap, reference) = (board(&c), board(&r));
    let o = compare(&cap, &reference, &params());
    let d = diff_image(&o, &reference, CELL);
    assert_eq!((d.width, d.height), (GW * CELL, GH * CELL));
    for y in 0..GH * CELL {
        for x in 0..GW * CELL {
            let want = match (x / CELL, y / CELL) {
                (0..=3, 0) => [0.25; 3],           // ignored: grey
                (6, 5) => [0.25, 0.75, 0.5],       // matched: the difference
                (9, 2) => [1.0, 0.5, 0.25],        // missing: red, capped
                (12, 8) => [0.5, 0.5, 0.25 + 0.6], // extra: blue
                _ => [0.0; 3],
            };
            assert_eq!(d.get(x, y), want, "({x}, {y})");
        }
    }
}
