//! Boot-pattern search on hand-drawn stills: squares of known size, place
//! and chroma on black, so every centre, area, pixel count and corner is
//! known by arithmetic. Written against the mutants cargo-mutants leaves
//! alive in `src/boot.rs` (see the test names for what each one pins).
//!
//! Tolerance: 1e-3 capture px for centres and corners (the chroma weights
//! are f32), 1e-6 degrees for angles.

use camera_calibrate::boot::{find_squares, hsc, hue_class, locate, orientation, Blob, Colour};
use camera_compare::homography::Pt;
use camera_compare::img::Image;

const TOL: f64 = 1e-3;

const W: usize = 400;
const H: usize = 300;

/// `[x, y, w, h]` in capture pixels.
type Rect = [usize; 4];

/// A fully saturated pixel of `k` with chroma `c`.
fn paint(k: Colour, c: f32) -> [f32; 3] {
    match k {
        Colour::Red => [c, 0.0, 0.0],
        Colour::Green => [0.0, c, 0.0],
        Colour::Blue => [0.0, 0.0, c],
        Colour::Yellow => [c, c, 0.0],
    }
}

fn fill(img: &mut Image, [x, y, w, h]: Rect, c: [f32; 3]) {
    for yy in y..y + h {
        for xx in x..x + w {
            img.set(xx, yy, c);
        }
    }
}

/// Full-chroma rectangles, red green blue yellow, on black.
fn scene(rects: [Rect; 4]) -> Image {
    let mut img = Image::new(W, H);
    for (r, k) in rects.into_iter().zip(Colour::ALL) {
        fill(&mut img, r, paint(k, 1.0));
    }
    img
}

/// The boot pattern's squares at one capture px per panel px, with panel
/// (0, 0) at capture (30, 20).
const UPRIGHT: [Rect; 4] = [
    [30, 20, 12, 12],
    [338, 20, 12, 12],
    [338, 248, 12, 12],
    [30, 248, 12, 12],
];
const UPRIGHT_CORNERS: [Pt; 4] = [[30.0, 20.0], [350.0, 20.0], [350.0, 260.0], [30.0, 260.0]];

#[track_caller]
fn assert_pt(got: Pt, want: Pt, what: &str) {
    assert!(
        (got[0] - want[0]).abs() <= TOL && (got[1] - want[1]).abs() <= TOL,
        "{what}: got {got:?}, want {want:?}"
    );
}

#[track_caller]
fn blobs(img: &Image) -> [Blob; 4] {
    find_squares(img, None).unwrap().0
}

// ---- colour classes ----

#[test]
fn hue_saturation_and_chroma_by_hand() {
    for (p, h, s, c) in [
        ([0.9, 0.3, 0.1], 15.0, 8.0 / 9.0, 0.8),  // red highest
        ([0.9, 0.1, 0.5], 330.0, 8.0 / 9.0, 0.8), // ... hue wraps
        ([0.2, 0.8, 0.4], 140.0, 0.75, 0.6),      // green highest
        ([0.4, 0.8, 0.2], 100.0, 0.75, 0.6),
        ([0.1, 0.4, 0.9], 217.5, 8.0 / 9.0, 0.8), // blue highest
        ([0.6, 0.2, 0.8], 280.0, 0.75, 0.6),
        ([0.5, 0.5, 0.5], 0.0, 0.0, 0.0), // grey
    ] {
        let got = hsc(p);
        assert!(
            (got.0 - h).abs() < 1e-3 && (got.1 - s).abs() < 1e-5 && (got.2 - c).abs() < 1e-5,
            "{p:?}: got {got:?}, want ({h}, {s}, {c})"
        );
    }
}

#[test]
fn hue_bins_start_at_their_lower_limit() {
    for (h, want) in [
        (0.0, Some(Colour::Red)),
        (39.99, Some(Colour::Red)),
        (40.0, Some(Colour::Yellow)),
        (89.99, Some(Colour::Yellow)),
        (90.0, Some(Colour::Green)),
        (169.99, Some(Colour::Green)),
        (170.0, Some(Colour::Blue)),
        (289.99, Some(Colour::Blue)),
        (290.0, None),
        (319.99, None),
        (320.0, Some(Colour::Red)),
        (359.99, Some(Colour::Red)),
    ] {
        assert_eq!(hue_class(h), want, "hue {h}");
    }
}

// ---- measuring a blob ----

#[test]
fn exact_squares_give_exact_blobs_and_corners() {
    let l = locate(&scene(UPRIGHT), None).unwrap();
    for ((b, k), [x, y, ..]) in l.blobs.iter().zip(Colour::ALL).zip(UPRIGHT) {
        assert_eq!((b.colour, b.pixels, b.peak), (k, 144, 1.0));
        assert_pt(b.centre, [x as f64 + 6.0, y as f64 + 6.0], k.name());
    }
    for (g, w) in l.corners.iter().zip(UPRIGHT_CORNERS) {
        assert_pt(*g, w, "corner");
    }
}

#[test]
fn region_offsets_are_added_back_and_hide_what_is_outside() {
    // A red square just as good as the real one, left of the region.
    let mut img = scene(UPRIGHT);
    fill(&mut img, [5, 20, 12, 12], paint(Colour::Red, 1.0));
    let l = locate(&img, Some([25, 11, 1000, 1000])).unwrap();
    for (g, w) in l.corners.iter().zip(UPRIGHT_CORNERS) {
        assert_pt(*g, w, "corner");
    }
}

#[test]
fn faint_pixels_up_to_two_px_from_the_blob_count_with_their_weight() {
    // Three lines of chroma 0.38 (below the seed floor 0.4, weight
    // (0.38 - 0.3) / 0.4 = 0.2) next to one side of the red square: those 1
    // and 2 px away count, the third does not.
    let [x, y, s, _] = UPRIGHT[0];
    let (mid_x, mid_y) = (x as f64 + 6.0, y as f64 + 6.0);
    // Two lines of 12 px, 6 + 0.5 and 6 + 1.5 px from the middle.
    let shift = 0.2 * 12.0 * (6.5 + 7.5) / (144.0 + 0.2 * 24.0);
    for (faint, want) in [
        ([x + s, y, 3, s], [mid_x + shift, mid_y]),
        ([x - 3, y, 3, s], [mid_x - shift, mid_y]),
        ([x, y + s, s, 3], [mid_x, mid_y + shift]),
        ([x, y - 3, s, 3], [mid_x, mid_y - shift]),
    ] {
        let mut img = scene(UPRIGHT);
        fill(&mut img, faint, paint(Colour::Red, 0.38));
        let red = &blobs(&img)[0];
        assert_eq!((red.pixels, red.peak), (144, 1.0), "{faint:?}");
        assert_pt(red.centre, want, "red centre");
    }
}

#[test]
fn weight_is_a_half_at_half_the_peak_and_one_from_seventy_percent() {
    let [x, y, s, _] = UPRIGHT[0];
    for (chroma, weight) in [(0.5, 0.5), (0.6, 0.75), (0.8, 1.0)] {
        let mut img = scene(UPRIGHT);
        fill(&mut img, [x + s, y, 1, s], paint(Colour::Red, chroma));
        let red = &blobs(&img)[0];
        assert_eq!((red.pixels, red.peak), (156, 1.0), "{chroma}");
        let shift = weight * 12.0 * 6.5 / (144.0 + weight * 12.0);
        assert_pt(
            red.centre,
            [x as f64 + 6.0 + shift, y as f64 + 6.0],
            "red centre",
        );
    }
}

#[test]
fn peak_is_the_ninetieth_percentile() {
    // 144 different chromas: rank 143 * 9 / 10 = 128 is the peak.
    let chroma = |i: usize| 0.5 + 0.003 * i as f32;
    let mut img = scene(UPRIGHT);
    let [x, y, s, _] = UPRIGHT[0];
    for i in 0..s * s {
        img.set(x + i % s, y + i / s, paint(Colour::Red, chroma(i)));
    }
    let red = &blobs(&img)[0];
    assert_eq!((red.pixels, red.peak), (144, chroma(128)));
}

// ---- seeds and connectivity ----

/// Green, blue and yellow squares plus the given red pixels: the pixel
/// count of the strongest red blob as the "no combination" error states it,
/// or `None` when red is reported missing. (None of the red shapes used
/// has an area that fits the pattern.)
#[track_caller]
fn strongest_red(red: &[(usize, usize, f32)]) -> Option<usize> {
    let mut img = scene(UPRIGHT);
    fill(&mut img, UPRIGHT[0], [0.0; 3]);
    for &(x, y, c) in red {
        img.set(x, y, paint(Colour::Red, c));
    }
    let err = find_squares(&img, None).unwrap_err();
    if err.contains("missing red (found: green, blue, yellow;") {
        return None;
    }
    let rest = err.split("strongest: red (").nth(1).expect(&err);
    let n = rest.split(") ").nth(1).unwrap().split(' ').next().unwrap();
    Some(n.parse().unwrap())
}

fn full(p: &[(usize, usize)]) -> Vec<(usize, usize, f32)> {
    p.iter().map(|&(x, y)| (x, y, 1.0)).collect()
}

#[test]
fn blobs_are_eight_connected_up_to_the_image_edges() {
    let (r, b) = (W - 1, H - 1);
    for (p, want) in [
        (vec![(50, 50), (51, 51), (52, 52)], Some(3)),
        (vec![(52, 50), (51, 51), (50, 52)], Some(3)),
        (vec![(50, 50), (51, 50), (52, 50)], Some(3)),
        (vec![(50, 50), (50, 51), (50, 52)], Some(3)),
        // The right arm of a V is reached going up from its foot.
        (
            vec![(50, 50), (50, 51), (51, 52), (52, 51), (52, 50)],
            Some(5),
        ),
        // Two pixels are noise; one-pixel gaps separate.
        (vec![(50, 50), (51, 50)], None),
        (vec![(50, 50), (52, 50), (54, 50)], None),
        (vec![(50, 50), (50, 52), (50, 54)], None),
        // Along each edge of the image.
        (vec![(0, 50), (0, 51), (0, 52)], Some(3)),
        (vec![(1, 50), (0, 51), (1, 52)], Some(3)),
        (vec![(50, 0), (51, 0), (52, 0)], Some(3)),
        (vec![(r, 50), (r, 51), (r, 52)], Some(3)),
        (vec![(50, b), (51, b), (52, b)], Some(3)),
        (vec![(r, b), (r - 1, b), (r, b - 1)], Some(3)),
        // The end of one row does not touch the start of the next.
        (vec![(r, 50), (r, 51), (0, 52)], None),
        (vec![(r, 50), (0, 51), (0, 52)], None),
    ] {
        assert_eq!(strongest_red(&full(&p)), want, "{p:?}");
    }
}

#[test]
fn seed_floor_is_forty_percent_of_the_colours_peak() {
    let with = |c: f32| {
        let mut p = full(&[(50, 50), (51, 50), (52, 50)]);
        p.push((53, 50, c));
        strongest_red(&p)
    };
    assert_eq!(with(0.41), Some(4));
    assert_eq!(with(0.39), Some(3));
}

#[test]
fn a_colour_below_a_quarter_of_the_strongest_is_absent() {
    let line = |c: f32| strongest_red(&[(50, 50, c), (51, 50, c), (52, 50, c)]);
    assert_eq!(line(0.26), Some(3));
    assert_eq!(line(0.24), None);
}

#[test]
fn chroma_floor_is_a_tenth_however_dim_the_pattern() {
    for (c, found) in [(0.11, true), (0.09, false)] {
        let mut img = Image::new(W, H);
        for (r, k) in UPRIGHT.into_iter().zip(Colour::ALL) {
            fill(&mut img, r, paint(k, c));
        }
        assert_eq!(locate(&img, None).is_ok(), found, "chroma {c}");
    }
}

#[test]
fn strongest_blob_is_by_summed_chroma_not_by_scan_order_or_pixels() {
    // 4 px of 0.6 (2.4) scanned first, then 3 px of 1.0 (3.0).
    let mut p = full(&[(50, 80), (51, 80), (52, 80)]);
    p.extend([(50, 50, 0.6), (51, 50, 0.6), (52, 50, 0.6), (53, 50, 0.6)]);
    assert_eq!(strongest_red(&p), Some(3));
    // Same chroma: 5 px beat the 3 px scanned first.
    let mut p = full(&[(50, 50), (51, 50), (52, 50)]);
    p.extend((0..5).map(|i| (50 + i, 80, 1.0)));
    assert_eq!(strongest_red(&p), Some(5));
}

// ---- which combination is the pattern ----

/// `[x, y, w, h]` whose centre is `c`.
fn around(c: [usize; 2], w: usize, h: usize) -> Rect {
    [c[0] - w / 2, c[1] - h / 2, w, h]
}

#[test]
fn area_may_differ_from_the_predicted_one_by_a_factor_of_four() {
    // Centres on a sheared, turned parallelogram: panel (308, 0) goes to
    // (120, 90) and (0, 228) to (-66, 88), so a 12x12 square covers
    // 144 * (120 * 88 + 90 * 66) / (308 * 228) = 33.83 capture px.
    // Allowed: 8.46 to 135.3 px. Each colour in turn gets the odd size.
    let tl = [150, 60];
    let c = [
        tl,
        [tl[0] + 120, tl[1] + 90],
        [tl[0] + 120 - 66, tl[1] + 90 + 88],
        [tl[0] - 66, tl[1] + 88],
    ];
    for odd in 0..4 {
        for (w, h, ok) in [
            (3, 3, true),    // 9
            (2, 4, false),   // 8
            (11, 12, true),  // 132
            (11, 13, false), // 143
        ] {
            let mut rects = c.map(|c| around(c, 6, 6));
            rects[odd] = around(c[odd], w, h);
            let r = find_squares(&scene(rects), None);
            assert_eq!(r.is_ok(), ok, "square {odd} of {w}x{h}: {r:?}");
        }
    }
}

#[test]
fn predicted_area_holds_for_a_turned_panel_larger_than_life() {
    // Panel (308, 0) goes to (100, 400) and (0, 228) to (-300, 100): more
    // than one capture px per panel px along both turned axes. A square
    // covers 144 * (100 * 100 + 400 * 300) / (308 * 228) = 266.6 px;
    // allowed up to 1066 px.
    let c = [[350, 50], [450, 450], [150, 550], [50, 150]];
    for (w, h, ok) in [(22, 46, true), (22, 52, false)] {
        let mut img = Image::new(500, 600);
        for (i, k) in Colour::ALL.into_iter().enumerate() {
            let (w, h) = if i == 0 { (w, h) } else { (16, 16) };
            fill(&mut img, around(c[i], w, h), paint(k, 1.0));
        }
        let r = find_squares(&img, None);
        assert_eq!(r.is_ok(), ok, "{w}x{h}: {r:?}");
    }
}

#[test]
fn best_fitting_red_wins_over_the_strongest() {
    // A 16x16 red square (1.8 times the area) near the true one also makes
    // an acceptable pattern, but fits worse.
    let mut img = scene(UPRIGHT);
    fill(&mut img, [45, 35, 16, 16], paint(Colour::Red, 1.0));
    let mut only = img.clone();
    fill(&mut only, UPRIGHT[0], [0.0; 3]);
    assert_eq!(blobs(&only)[0].pixels, 256);
    let l = locate(&img, None).unwrap();
    assert_eq!(l.blobs[0].pixels, 144);
    for (g, w) in l.corners.iter().zip(UPRIGHT_CORNERS) {
        assert_pt(*g, w, "corner");
    }
}

#[test]
fn convex_quads_fit_in_every_turn_and_handedness_and_others_do_not() {
    let find = |c: [[usize; 2]; 4]| {
        // Areas near the prediction for a quad of about 150 x 110 px.
        find_squares(&scene(c.map(|c| around(c, 6, 6))), None).map(|(b, _)| b)
    };
    let convex = [[60, 50], [210, 60], [200, 170], [50, 150]];
    let dented = [
        // Each corner in turn pushed past the diagonal of its neighbours.
        [[150, 130], [210, 60], [200, 170], [50, 150]],
        [[60, 50], [110, 120], [200, 170], [50, 150]],
        [[60, 50], [210, 60], [110, 90], [50, 150]],
        [[60, 50], [210, 60], [200, 170], [150, 90]],
    ];
    // Crossing sides.
    let bow = [[60, 50], [200, 170], [210, 60], [50, 150]];
    for turn in 0..4 {
        for mirror in [false, true] {
            for shift in [[0, 0], [150, 100]] {
                let place = |mut c: [[usize; 2]; 4]| {
                    if mirror {
                        c.swap(1, 3);
                    }
                    c.rotate_left(turn);
                    c.map(|p| [p[0] + shift[0], p[1] + shift[1]])
                };
                let what = format!("turn {turn} mirror {mirror} shift {shift:?}");
                let c = place(convex);
                let b = find(c).unwrap_or_else(|e| panic!("{what}: {e}"));
                for (b, c) in b.iter().zip(c) {
                    assert_pt(b.centre, c.map(|v| v as f64), &what);
                }
                for q in dented.into_iter().chain([bow]) {
                    let e = find(place(q)).expect_err(&what);
                    assert!(e.contains("no combination"), "{what}: {e}");
                }
            }
        }
    }
}

// ---- messages ----

#[test]
fn error_texts_state_what_was_found() {
    let mut img = scene(UPRIGHT);
    fill(&mut img, UPRIGHT[1], [0.0; 3]);
    fill(&mut img, UPRIGHT[3], [0.0; 3]);
    assert_eq!(
        find_squares(&img, Some([1, 2, 390, 5000])).unwrap_err(),
        "boot pattern: found 2 of the 4 corner squares; missing green, yellow \
         (found: red, blue; searched x 1..390, y 2..300). Is the boot pattern \
         on the panel, the exposure fixed and the region right?"
    );
    let err = find_squares(&Image::new(W, H), None).unwrap_err();
    assert!(
        err.contains("found 0 of the 4") && err.contains("(found: none;"),
        "{err}"
    );
    // Red and blue swapped with their neighbours: the sides cross.
    let err = find_squares(
        &scene([UPRIGHT[0], UPRIGHT[2], UPRIGHT[1], UPRIGHT[3]]),
        None,
    )
    .unwrap_err();
    assert!(
        err.contains(
            "strongest: red (36.0, 26.0) 144 px, green (344.0, 254.0) 144 px, \
             blue (344.0, 26.0) 144 px, yellow (36.0, 254.0) 144 px."
        ),
        "{err}"
    );
}

#[test]
fn an_empty_region_is_refused_as_such() {
    let img = scene(UPRIGHT);
    for r in [
        [10, 10, 10, 200],
        [10, 10, 200, 10],
        [200, 10, 10, 200],
        [10, 200, 200, 10],
        [W, 0, W + 10, H],
        [0, H, W, H + 10],
    ] {
        assert_eq!(
            find_squares(&img, Some(r)).unwrap_err(),
            "--region is empty or outside the capture",
            "{r:?}"
        );
    }
}

// ---- orientation ----

#[test]
fn orientation_of_uneven_quads_by_hand() {
    // Sides of different length and direction: +x is the sum of the top and
    // bottom sides, +y the sum of the left and right sides.
    let q: [Pt; 4] = [[110.0, 57.0], [290.0, 81.0], [277.0, 212.0], [93.0, 190.0]];
    // Top (180, 24) + bottom (184, 22).
    let base = 46.0f64.atan2(364.0).to_degrees();
    let turn = |p: Pt, k: usize| {
        // 90 degrees clockwise in the still (y down), k times.
        (0..k).fold(p, |[x, y], _| [500.0 - y, x])
    };
    let origins = ["top-left", "top-right", "bottom-right", "bottom-left"];
    for (k, origin) in origins.into_iter().enumerate() {
        let o = orientation(&q.map(|p| turn(p, k)));
        let want = base + 90.0 * k as f64;
        assert!((o.rotation - want).abs() < 1e-6, "{k}: {o:?}, want {want}");
        assert_eq!(
            (o.quarter, o.mirrored, o.origin),
            (90 * k as u32, false, origin),
            "turn {k}"
        );
        // Mirrored about the diagonal: +x and +y change places.
        // Left (-17, 133) + right (-13, 131).
        let m = [q[0], q[3], q[2], q[1]].map(|p| turn(p, k));
        let o = orientation(&m);
        let want = (264.0f64.atan2(-30.0).to_degrees() + 90.0 * k as f64).rem_euclid(360.0);
        assert!((o.rotation - want).abs() < 1e-6, "{k}: {o:?}, want {want}");
        assert_eq!(
            (o.quarter, o.mirrored, o.origin),
            (90 * ((k as u32 + 1) % 4), true, origin),
            "mirrored, turn {k}"
        );
    }
}

#[test]
fn mirroring_is_right_for_strongly_slanted_panels() {
    // +x is (100, 100) and +y (80, 150): 100 * 150 - 100 * 80 > 0, so not
    // mirrored, by a margin that every side of the quad is needed for.
    let q: [Pt; 4] = [
        [100.0, 100.0],
        [200.0, 200.0],
        [280.0, 350.0],
        [180.0, 250.0],
    ];
    assert!(!orientation(&q).mirrored);
    // x and y exchanged is the mirror image.
    assert!(orientation(&q.map(|[x, y]| [y, x])).mirrored);
}

#[test]
fn just_short_of_a_full_turn_is_quarter_zero() {
    let q: [Pt; 4] = [[10.0, 40.0], [210.0, 10.0], [230.0, 160.0], [30.0, 190.0]];
    let o = orientation(&q);
    assert!(o.rotation > 350.0 && o.rotation < 352.0, "{o:?}");
    assert_eq!((o.quarter, o.mirrored, o.origin), (0, false, "top-left"));
}

#[test]
fn a_corner_exactly_in_the_middle_is_right_or_bottom() {
    // Panel turned by 45 degrees: (0,0) straight above, then left of, the
    // middle. The tie goes to right and bottom.
    let q: [Pt; 4] = [[50.0, 0.0], [100.0, 50.0], [50.0, 100.0], [0.0, 50.0]];
    assert_eq!(orientation(&q).origin, "top-right");
    let q: [Pt; 4] = [q[3], q[0], q[1], q[2]];
    assert_eq!(orientation(&q).origin, "bottom-left");
}
