//! The detector on frames whose corners, levels and limits can be worked out
//! by hand. Written against surviving cargo-mutants mutations.

use camera_compare::detect::{components, detect, detect_with, DetectOptions, Detection};
use camera_compare::homography::Pt;
use camera_compare::img::{luma, Image};

const BG: f32 = 0.05;
const LIT: f32 = 0.45;

fn gray(w: usize, h: usize, f: impl Fn(usize, usize) -> f32) -> Image {
    let mut img = Image::new(w, h);
    for y in 0..h {
        for x in 0..w {
            img.set(x, y, [f(x, y); 3]);
        }
    }
    img
}

type Rect = (usize, usize, usize, usize);

fn inside((rx, ry, rw, rh): Rect, x: usize, y: usize) -> bool {
    (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y)
}

/// `rect` lit on a dark frame.
fn panel(w: usize, h: usize, rect: Rect) -> Image {
    gray(w, h, |x, y| if inside(rect, x, y) { LIT } else { BG })
}

fn rect_quad((x, y, w, h): Rect) -> [Pt; 4] {
    let (x0, y0, x1, y1) = (x as f64, y as f64, (x + w) as f64, (y + h) as f64);
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// Any size of screen, anywhere.
const ANY: DetectOptions = DetectOptions {
    min_area: 1e-6,
    search: None,
};

fn within(rect: [f64; 4]) -> DetectOptions {
    DetectOptions {
        search: Some(rect),
        ..ANY
    }
}

fn assert_near(d: &Detection, want: &[Pt; 4], eps: f64, what: &str) {
    for i in 0..4 {
        let e = (d.corners[i][0] - want[i][0]).hypot(d.corners[i][1] - want[i][1]);
        let got = d.corners[i];
        assert!(e < eps, "{what}: corner {i} {got:?}, not {:?}", want[i]);
    }
}

fn err(img: &Image, o: &DetectOptions) -> String {
    detect_with(img, o).map(|d| d.corners).unwrap_err()
}

#[test]
fn straight_edges_are_found_exactly_at_every_scale() {
    // The frame is reduced by 1, 1, 2 and 3 for the search; the panel edges
    // are not multiples of that, so the fit at full size has to find them.
    for (w, h, rect) in [
        (320, 240, (70, 61, 151, 113)),
        (639, 400, (200, 101, 203, 151)),
        (640, 480, (163, 121, 317, 239)),
        (720, 960, (100, 301, 401, 301)),
        (961, 700, (301, 200, 302, 226)),
    ] {
        let d = detect(&panel(w, h, rect)).unwrap();
        assert_near(&d, &rect_quad(rect), 1e-3, &format!("{w}x{h}"));
        assert!((d.background - BG).abs() < 1e-6);
        assert!((d.panel_black - LIT).abs() < 1e-6);
    }
}

/// Lit inside the convex quad `q` (clockwise on screen), each edge pixel by
/// the share of it that is covered.
fn quad(w: usize, h: usize, q: &[Pt; 4]) -> Image {
    const N: usize = 8;
    gray(w, h, |x, y| {
        let hits = (0..N * N)
            .filter(|k| {
                let px = x as f64 + ((k % N) as f64 + 0.5) / N as f64;
                let py = y as f64 + ((k / N) as f64 + 0.5) / N as f64;
                (0..4).all(|i| {
                    let (a, b) = (q[i], q[(i + 1) % 4]);
                    (b[0] - a[0]) * (py - a[1]) > (b[1] - a[1]) * (px - a[0])
                })
            })
            .count();
        BG + (LIT - BG) * hits as f32 / (N * N) as f32
    })
}

#[test]
fn slanted_edges_are_found_to_a_fraction_of_a_pixel() {
    for (w, h, q) in [
        (
            320,
            240,
            [[60.3, 50.7], [240.2, 41.4], [251.6, 180.3], [52.8, 171.5]],
        ),
        (
            320,
            240,
            [[90.0, 40.5], [250.5, 81.3], [215.2, 206.1], [55.7, 160.9]],
        ),
        (
            320,
            240,
            [[60.0, 90.0], [212.0, 38.0], [255.0, 158.0], [101.0, 205.0]],
        ),
        (
            640,
            480,
            [
                [131.0, 99.0],
                [482.5, 121.0],
                [470.0, 371.5],
                [150.5, 365.0],
            ],
        ),
        (
            960,
            720,
            [
                [310.0, 251.0],
                [611.0, 230.0],
                [622.0, 460.0],
                [301.0, 472.0],
            ],
        ),
    ] {
        let d = detect(&quad(w, h, &q)).unwrap();
        assert_near(&d, &q, 0.005, &format!("{w}x{h} {q:?}"));
    }
}

/// A 200x160 frame on which the fit of the edges cannot start, so that the
/// detector returns the corners of its coarse search, whole pixels at this
/// size. The outer 8 pixels (the ring the surroundings are measured on) are
/// 0.19, 0.20 and 0.21, which puts the threshold at
/// 0.20 + 6 * 1.4826 * 0.01 = 0.289; inside, the surroundings are at 0.26,
/// under the threshold but over the 0.25 half way between 0.20 and the
/// panel's 0.30.
fn coarse_only(lit: impl Fn(usize, usize) -> bool) -> Image {
    gray(200, 160, |x, y| {
        if lit(x, y) {
            0.30
        } else if x < 8 || y < 8 || x >= 192 || y >= 152 {
            0.19 + 0.01 * ((x + y) % 3) as f32
        } else {
            0.26
        }
    })
}

#[test]
fn coarse_corners_are_the_outer_corners_of_the_extreme_pixels() {
    let r = (43, 31, 101, 83);
    let d = detect(&coarse_only(|x, y| inside(r, x, y))).unwrap();
    assert_eq!(d.corners, rect_quad(r));
    // Every corner cut off by a diagonal of six pixels: of the pixels that
    // are equally far out, the topmost is the corner.
    let (x0, y0, x1, y1) = (43, 31, 143, 113);
    let d = detect(&coarse_only(|x, y| {
        inside(r, x, y)
            && (x - x0) + (y - y0) >= 6
            && (x1 - x) + (y - y0) >= 6
            && (x1 - x) + (y1 - y) >= 6
            && (x - x0) + (y1 - y) >= 6
    }))
    .unwrap();
    assert_eq!(
        d.corners,
        [
            [(x0 + 6) as f64, y0 as f64],
            [(x1 - 6 + 1) as f64, y0 as f64],
            [(x1 + 1) as f64, (y1 - 6 + 1) as f64],
            [x0 as f64, (y1 - 6 + 1) as f64],
        ]
    );
}

#[test]
fn a_panel_at_the_edge_of_the_frame_keeps_its_full_size() {
    for r in [
        (0, 40, 101, 83),
        (99, 40, 101, 83),
        (50, 0, 101, 83),
        (50, 77, 101, 83),
    ] {
        let d = detect(&coarse_only(|x, y| inside(r, x, y))).unwrap();
        assert_eq!(d.corners, rect_quad(r), "{r:?}");
    }
}

#[test]
fn dark_lines_of_two_pixels_are_closed_and_wider_ones_split_the_panel() {
    let r = (43, 31, 101, 83);
    for (gap, whole) in [(1, true), (2, true), (3, false)] {
        // Off the middle: the larger part is 101 x (83 - 20 - gap).
        let d = detect(&coarse_only(|x, y| {
            inside(r, x, y) && !(51..51 + gap).contains(&y)
        }))
        .unwrap();
        let want = if whole {
            r
        } else {
            (43, 51 + gap, 101, 63 - gap)
        };
        assert_eq!(d.corners, rect_quad(want), "gap {gap}");
        // A vertical line.
        let d = detect(&coarse_only(|x, y| {
            inside(r, x, y) && !(53..53 + gap).contains(&x)
        }))
        .unwrap();
        let want = if whole {
            r
        } else {
            (53 + gap, 31, 91 - gap, 83)
        };
        assert_eq!(d.corners, rect_quad(want), "gap {gap}");
    }
}

#[test]
fn the_threshold_is_six_sigma_of_the_ring_or_the_minimum_step() {
    let r = (50, 40, 100, 75);
    let at = |step: f32, noise: f32| {
        let img = gray(200, 160, |x, y| match inside(r, x, y) {
            true => 0.2 + step,
            false => 0.2 + noise * (((x + y) % 3) as f32 - 1.0),
        });
        detect(&img).map(|d| (d.background, d.panel_black))
    };
    // Noise of 0.01: 6 * 1.4826 * 0.01 = 0.0890.
    assert_eq!(at(0.0880, 0.01).unwrap_err(), "nothing lit");
    let (bg, black) = at(0.0900, 0.01).unwrap();
    assert!((bg - 0.2).abs() < 1e-6 && (black - 0.29).abs() < 1e-6);
    // No noise: the minimum step, 0.02.
    assert_eq!(at(0.0195, 0.0).unwrap_err(), "nothing lit");
    assert!(at(0.0205, 0.0).is_ok());
}

#[test]
fn the_surroundings_are_the_median_of_a_ring_along_the_border() {
    // A different level in every pixel, and a slope, so that a ring one
    // pixel wider or narrower on any side has another median.
    let level = |x: usize, y: usize| {
        let scatter = (x * 7919 + y * 104_729) % 1009;
        0.10 + 0.01 * (scatter as f32 / 1009.0) + 1e-5 * (2 * x + 3 * y) as f32
    };
    for (w, h, b) in [(200, 160, 8), (150, 220, 7), (60, 50, 2), (239, 119, 5)] {
        let r = (w / 4, h / 4, w / 2, w * 3 / 8);
        let img = gray(w, h, |x, y| match inside(r, x, y) {
            true => LIT,
            false => level(x, y),
        });
        let mut ring: Vec<f32> = (0..w * h)
            .map(|i| (i % w, i / w))
            .filter(|&(x, y)| x.min(y).min(w - 1 - x).min(h - 1 - y) < b)
            .map(|(x, y)| luma(img.get(x, y)))
            .collect();
        ring.sort_by(f32::total_cmp);
        let want = ring[((ring.len() - 1) as f32 * 0.5).round() as usize];
        assert_eq!(detect(&img).unwrap().background, want, "{w}x{h}");
    }
}

#[test]
fn panel_black_is_the_twenty_percent_level_of_the_panel() {
    // 100x80; the top `rows` rows are darker.
    let r = (50, 40, 100, 80);
    let black = |rows: usize| {
        let img = gray(200, 160, |x, y| match inside(r, x, y) {
            true if y < 40 + rows => 0.3,
            true => 0.6,
            false => BG,
        });
        detect(&img).unwrap().panel_black
    };
    assert!((black(15) - 0.6).abs() < 1e-6);
    assert!((black(17) - 0.3).abs() < 1e-6);
}

#[test]
fn holes_belong_to_the_panel_until_they_are_most_of_its_black() {
    let r = (43, 31, 100, 80);
    let hole = |hw: usize| coarse_only(|x, y| inside(r, x, y) && !inside((60, 50, hw, 40), x, y));
    // 15 % of the area: filled, the quad is the whole panel.
    let d = detect(&hole(30)).unwrap();
    assert_eq!(d.corners, rect_quad(r));
    // The hole at the level of the surroundings, 25 %: the panel's black is
    // no brighter than the frame.
    let img = |hw: usize| {
        gray(200, 160, |x, y| {
            match inside(r, x, y) && !inside((60, 50, hw, 40), x, y) {
                true => LIT,
                false => BG,
            }
        })
    };
    assert!(detect(&img(30)).is_ok());
    let e = detect(&img(50)).map(|d| d.corners).unwrap_err();
    assert_eq!(e, "panel not brighter than surroundings");
}

#[test]
fn the_smallest_area_is_a_share_of_the_frame_and_inclusive() {
    // Reduced by 1, 1 and 2; the panel is 1/16 of the frame each time.
    for (w, h, rect) in [
        (256, 192, (90, 70, 64, 48)),
        (320, 200, (90, 70, 80, 50)),
        (640, 480, (160, 120, 160, 120)),
    ] {
        let img = panel(w, h, rect);
        let o = |min_area: f64| DetectOptions {
            min_area,
            search: None,
        };
        assert!(detect_with(&img, &o(0.0625)).is_ok(), "{w}x{h}");
        let e = err(&img, &o(0.06251));
        let px = rect.2 * rect.3;
        assert_eq!(e, format!("lit area too small ({px} px)"));
        // With a search rectangle it is still a share of the whole frame.
        let o = |min_area: f64| DetectOptions {
            min_area,
            search: Some([60.0, 40.0, 340.0, 270.0]),
        };
        assert!(detect_with(&img, &o(0.0625)).is_ok(), "{w}x{h}");
        assert!(err(&img, &o(0.06251)).contains("too small"));
    }
}

#[test]
fn the_aspect_ratio_may_be_from_1_to_1_8() {
    for (w, h, ok) in [
        (99, 100, false),
        (100, 100, true),
        (90, 50, true),
        (91, 50, false),
        (50, 91, false),
    ] {
        let got = detect(&panel(200, 160, (40, 30, w, h)));
        assert_eq!(got.is_ok(), ok, "{w}x{h}");
        if let Err(e) = got {
            assert!(e.starts_with("aspect "), "{e}");
        }
    }
    // Both pairs of opposite sides count: 100 over 80 wide, 80 high.
    let trapezium = [[40.0, 30.0], [140.0, 30.0], [130.0, 110.0], [50.0, 110.0]];
    let d = detect(&quad(200, 160, &trapezium)).unwrap();
    assert_near(&d, &trapezium, 0.1, "trapezium");
    let e = detect(&quad(
        200,
        160,
        &[[40.0, 30.0], [120.0, 30.0], [105.0, 120.0], [55.0, 120.0]],
    ));
    assert!(e.unwrap_err().starts_with("aspect 0.7"));
}

#[test]
fn a_shape_that_fills_less_than_85_percent_of_its_quad_is_no_panel() {
    // 100x80 with a notch in the middle of the lower edge.
    let notch = |cut: usize| {
        let r = (50, 40, 100, 80);
        let img = gray(200, 160, |x, y| {
            // Row by row of 40 pixels, from the lower edge up.
            let cut = inside((80, 60, 40, 60), x, y) && x - 80 + 40 * (119 - y) < cut;
            if inside(r, x, y) && !cut {
                LIT
            } else {
                BG
            }
        });
        detect(&img).map(|_| ())
    };
    assert_eq!(notch(1200), Ok(())); // exactly 85 %
    assert_eq!(
        notch(1240),
        Err("lit area is not a quad (fill 0.84)".into())
    );
}

#[test]
fn frames_under_16_pixels_are_refused() {
    let r = (4, 5, 8, 6);
    assert!(detect_with(&panel(16, 16, r), &ANY).is_ok());
    for (w, h) in [(15, 16), (16, 15), (15, 40), (40, 15)] {
        assert_eq!(err(&panel(w, h, r), &ANY), "capture too small");
    }
}

#[test]
fn a_search_rectangle_is_cut_out_and_its_corners_moved_back() {
    // Another lit area to the left and one below; only rounding the
    // rectangle outwards leaves the whole panel in it.
    let r = (131, 72, 60, 45);
    let img = gray(300, 220, |x, y| {
        let lit = inside(r, x, y) || inside((0, 0, 90, 220), x, y) || y >= 150;
        if lit {
            LIT
        } else {
            BG
        }
    });
    for rect in [
        [95.0, 40.0, 240.0, 145.0],
        [95.7, 40.2, 239.3, 144.9],
        [95.0, -30.0, 900.0, 145.0],
    ] {
        let d = detect_with(&img, &within(rect)).unwrap();
        assert_near(&d, &rect_quad(r), 1e-3, &format!("{rect:?}"));
    }
    for rect in [
        [95.0, 40.0, 95.0, 145.0],
        [96.0, 40.0, 95.0, 145.0],
        [95.0, 40.0, 240.0, 40.0],
        [95.0, 41.0, 240.0, 40.0],
        [f64::NAN, 40.0, 240.0, 145.0],
        [95.0, 40.0, 240.0, f64::INFINITY],
    ] {
        let e = err(&img, &within(rect));
        assert!(e.contains("must have x1 > x0"), "{rect:?}: {e}");
    }
    for rect in [
        [300.0, 40.0, 340.0, 145.0],
        [95.0, 220.0, 240.0, 300.0],
        [-50.0, 40.0, -10.0, 145.0],
        [95.0, -50.0, 240.0, -10.0],
    ] {
        let e = err(&img, &within(rect));
        assert!(e.contains("outside the capture"), "{rect:?}: {e}");
    }
    // The rectangle's own size decides whether there is enough to look at.
    let narrow = within([125.0, 60.0, 140.0, 130.0]);
    assert_eq!(err(&img, &narrow), "capture too small");
    // Rounded outwards from 15.2 to 16 pixels each way it is enough.
    let tiny = panel(60, 60, (24, 25, 8, 6));
    let d = detect_with(&tiny, &within([20.7, 20.7, 35.9, 35.9])).unwrap();
    assert_near(&d, &rect_quad((24, 25, 8, 6)), 0.2, "tiny");
}

#[test]
fn components_are_joined_by_edges_not_corners_or_row_ends() {
    let rows = [
        "##..#", //
        "....#", //
        "#.#..", //
        "#..#.", //
        "##..#",
    ];
    let m: Vec<bool> = rows.concat().chars().map(|c| c == '#').collect();
    let mut got = components(&m, 5, 5);
    for c in &mut got {
        c.sort_unstable();
    }
    assert_eq!(
        got,
        [
            vec![0, 1],
            vec![4, 9],
            vec![10, 15, 20, 21],
            vec![12],
            vec![18],
            vec![24],
        ]
    );
    assert!(components(&[false; 6], 3, 2).is_empty());
}

/// `rect` with every corner cut off by a diagonal of `cut` pixels. The
/// coarse corners sit where a cut starts, `cut` pixels from where the edges
/// would meet.
fn cut_corners(w: usize, h: usize, rect: Rect, cut: usize) -> Image {
    let (x1, y1) = (rect.0 + rect.2 - 1, rect.1 + rect.3 - 1);
    gray(w, h, |x, y| {
        let lit = inside(rect, x, y) && {
            let (l, r, t, b) = (x - rect.0, x1 - x, y - rect.1, y1 - y);
            l.min(r) + t.min(b) >= cut
        };
        if lit {
            LIT
        } else {
            BG
        }
    })
}

#[test]
fn the_fit_reaches_a_little_over_two_search_pixels() {
    // The search runs on the frame reduced by f = 1, 2 and 3. The fit looks
    // 2 f + 4 pixels to each side of a coarse edge: 6, 8 and 10. The coarse
    // lower edge is `far` pixels inside the real one.
    for (w, h, rect, reached, missed, far) in [
        (320, 240, (60, 50, 160, 120), 6, 7, 7.0),
        (640, 480, (120, 100, 320, 240), 10, 11, 10.0),
        (960, 720, (180, 150, 480, 360), 13, 14, 12.0),
    ] {
        let d = detect(&cut_corners(w, h, rect, reached)).unwrap();
        assert_near(&d, &rect_quad(rect), 1e-3, &format!("cut {reached}"));
        // Out of reach: the coarse corners, on the cuts, stay.
        let d = detect(&cut_corners(w, h, rect, missed)).unwrap();
        let mut want = rect_quad(rect);
        want[0][0] += far;
        want[1][0] -= far;
        want[2][1] -= far;
        want[3][1] -= far;
        assert_eq!(d.corners, want, "cut {missed}");
    }
}

#[test]
fn a_fit_with_a_bad_aspect_ratio_is_not_used() {
    // Reduced by 2, the 201x202 panel is 101x101 pixels, a ratio of 1. The
    // exact edges are just under that, so the coarse corners stay.
    let d = detect(&panel(640, 480, (200, 100, 201, 202))).unwrap();
    assert_eq!(d.corners, rect_quad((200, 100, 202, 202)));
    let d = detect(&panel(640, 480, (200, 100, 202, 201))).unwrap();
    assert_near(&d, &rect_quad((200, 100, 202, 201)), 1e-3, "202x201");
}

#[test]
fn a_dent_in_an_edge_does_not_turn_the_fitted_line() {
    // 12 of the 100 to 160 pixels of an edge are 5 pixels too deep, near one
    // end of it: left out of the line, not averaged into it.
    let r = (60, 50, 160, 120);
    for dent in [
        (80, 50, 12, 5),
        (215, 65, 5, 12),
        (190, 165, 12, 5),
        (60, 140, 5, 12),
    ] {
        let img = gray(320, 240, |x, y| {
            if inside(r, x, y) && !inside(dent, x, y) {
                LIT
            } else {
                BG
            }
        });
        let d = detect(&img).unwrap();
        assert_near(&d, &rect_quad(r), 0.15, &format!("{dent:?}"));
    }
}

/// [`coarse_only`]'s levels with dark surroundings, except for a band of
/// 0.26 above the panel over the columns `glow`: there the scan for the
/// upper edge starts in the light and finds nothing.
fn glow_above(glow: std::ops::Range<usize>, lit: impl Fn(usize, usize) -> bool) -> Image {
    gray(200, 160, |x, y| {
        if lit(x, y) {
            0.30
        } else if x < 8 || y < 8 || x >= 192 || y >= 152 {
            0.19 + 0.01 * ((x + y) % 3) as f32
        } else if y < 60 && glow.contains(&x) {
            0.26
        } else {
            0.20
        }
    })
}

#[test]
fn an_edge_needs_a_quarter_of_its_samples() {
    // Corners cut by 5 pixels, so that the fit and the coarse corners differ.
    let r = (43, 41, 120, 85);
    let cut = cut_corners(200, 160, r, 5);
    let lit = |x: usize, y: usize| cut.get(x, y)[0] == LIT;
    // 64 samples between 10 % and 90 % of the edge, x 59 to 147.
    let d = detect(&glow_above(43..120, lit)).unwrap();
    assert_near(&d, &rect_quad(r), 2.0, "a third is left");
    let d = detect(&glow_above(43..135, lit)).unwrap();
    let mut coarse = rect_quad(r);
    coarse[0][0] += 5.0;
    coarse[1][0] -= 5.0;
    coarse[2][1] -= 5.0;
    coarse[3][1] -= 5.0;
    assert_eq!(d.corners, coarse, "an eighth is left");
}

#[test]
fn a_fit_far_from_the_coarse_corners_is_not_used() {
    // The right third of the upper edge rises by 1 in 5 and is all the fit
    // can see: its line ends 17 pixels under the top-left corner.
    let d = detect(&glow_above(43..127, |x, y| {
        inside((43, 34, 120, 92), x, y) && y >= 41 - x.saturating_sub(127).div_ceil(5)
    }))
    .unwrap();
    assert_eq!(
        d.corners,
        [[43.0, 41.0], [163.0, 34.0], [163.0, 126.0], [43.0, 126.0]]
    );
}

#[test]
fn a_notch_open_to_the_frame_border_is_not_a_hole() {
    // The panel touches one border; the notch is 17 % of it and reaches the
    // same border, so it is part of the surroundings, not filled.
    for (r, notch, hole) in [
        ((50, 0, 100, 80), (80, 0, 40, 34), (80, 1, 40, 34)),
        ((50, 80, 100, 80), (80, 126, 40, 34), (80, 125, 40, 34)),
        ((0, 40, 100, 80), (0, 60, 34, 40), (1, 60, 34, 40)),
        ((100, 40, 100, 80), (166, 60, 34, 40), (165, 60, 34, 40)),
    ] {
        let img = |dark: Rect| {
            gray(200, 160, |x, y| {
                if inside(r, x, y) && !inside(dark, x, y) {
                    LIT
                } else {
                    BG
                }
            })
        };
        let e = detect(&img(notch)).map(|d| d.corners).unwrap_err();
        assert_eq!(e, "lit area is not a quad (fill 0.83)", "{r:?}");
        // Closed by one lit pixel at the border it is a hole.
        assert!(detect(&img(hole)).is_ok(), "{r:?}");
    }
}

#[test]
fn the_fit_may_move_a_corner_by_9_pixels_at_full_scale() {
    // As above with a smooth slope of `drop` pixels over the 84 to the left
    // edge. The light at the end of the glow lifts the line a little: the
    // corner lands 1.5 pixels less than `drop` under the coarse (43, 41).
    let top_left = |drop: f32| {
        let edge = |x: usize| 41.0 - (x as f32 + 0.5 - 127.0).max(0.0) * drop / 84.0;
        let mut img = glow_above(43..127, |x, y| {
            inside((43, 20, 120, 106), x, y) && y as f32 >= edge(x).ceil()
        });
        for x in 127..163 {
            let e = edge(x);
            let y = e.floor() as usize;
            let v = 0.20 + 0.10 * (y as f32 + 1.0 - e);
            img.set(x, y, [v; 3]);
        }
        detect(&img).unwrap().corners[0]
    };
    let [x, y] = top_left(10.0);
    assert!((x - 43.0).abs() < 0.2 && (y - 49.5).abs() < 0.2, "{x} {y}");
    assert_eq!(top_left(11.0), [43.0, 41.0]);
}
