//! Tests from a mutation run over the check that corners do not reach past
//! the screen (`Detection::doubtful`): which strips inside an edge are
//! compared, and with what limit. `edge_warning.rs` covers only something lit
//! above an upright panel.

use camera_compare::detect::detect;
use camera_compare::img::Image;

const PANEL: f32 = 0.45;

/// A lit `w` x `h` panel, turned by `deg`, in the middle of a picture of
/// `scale` times 320x240. On it lie areas of another brightness, each given by
/// its depth from side `side` (0 top, 1 right, 2 bottom, 3 left) and its part
/// of that side's length, clockwise.
struct Scene {
    scale: usize,
    size: [f64; 2],
    deg: f64,
    around: f32,
    side: usize,
    areas: &'static [([f64; 2], [f64; 2], f32)],
}

const UPRIGHT: Scene = Scene {
    scale: 1,
    size: [64.0, 48.0],
    deg: 0.0,
    around: 0.05,
    side: 0,
    areas: &[],
};

fn doubtful(s: &Scene) -> bool {
    let (width, height) = (320 * s.scale, 240 * s.scale);
    let (sin, cos) = s.deg.to_radians().sin_cos();
    let [w, h] = s.size;
    let mut img = Image::filled(width, height, [s.around; 3]);
    for y in 0..height {
        for x in 0..width {
            let dx = x as f64 + 0.5 - width as f64 / 2.0;
            let dy = y as f64 + 0.5 - height as f64 / 2.0;
            let u = dx * cos + dy * sin + w / 2.0;
            let v = dy * cos - dx * sin + h / 2.0;
            if !(0.0..w).contains(&u) || !(0.0..h).contains(&v) {
                continue;
            }
            let (depth, along) = [
                (v, u / w),
                (w - u, v / h),
                (h - v, 1.0 - u / w),
                (u, 1.0 - v / h),
            ][s.side];
            let area = s
                .areas
                .iter()
                .find(|(d, a, _)| (d[0]..d[1]).contains(&depth) && (a[0]..a[1]).contains(&along));
            img.set(x, y, [area.map_or(PANEL, |a| a.2); 3]);
        }
    }
    let d = detect(&img).unwrap();
    assert!(d.refined);
    d.doubtful
}

/// On a panel this small the strips lie up to 10 px deep.
#[test]
fn a_darker_strip_along_each_side_is_noticed() {
    for side in 0..4 {
        assert!(!doubtful(&Scene { side, ..UPRIGHT }), "side {side}: clean");
        let strip = Scene {
            side,
            areas: &[([7.0, 9.0], [0.25, 1.0], 0.34)],
            ..UPRIGHT
        };
        assert!(doubtful(&strip), "side {side}");
    }
}

#[test]
fn a_change_deeper_than_the_strips_does_not_count() {
    for side in 0..4 {
        let inner = Scene {
            size: [96.0, 72.0],
            side,
            areas: &[([11.0, 41.0], [0.0, 0.3], 0.34)],
            ..UPRIGHT
        };
        assert!(!doubtful(&inner), "side {side}");
    }
}

/// In a larger picture the strips lie deeper, also on a small panel.
#[test]
fn the_depth_grows_with_the_picture() {
    let strip = Scene {
        scale: 2,
        size: [100.0, 75.0],
        areas: &[([11.0, 16.0], [0.0, 1.0], 0.6)],
        ..UPRIGHT
    };
    assert!(doubtful(&strip));
}

#[test]
fn a_change_deep_inside_a_large_turned_panel_is_noticed() {
    let turned = |areas| Scene {
        scale: 2,
        size: [256.0, 256.0],
        deg: -8.0,
        side: 3,
        areas,
        ..UPRIGHT
    };
    assert!(!doubtful(&turned(&[])));
    assert!(doubtful(&turned(&[([12.0, 18.0], [0.7, 1.0], 0.39)])));
}

/// The strip next to the deepest one is left out from 1 px on: a bright line
/// beside a dark one there evens out at every depth that is compared.
#[test]
fn no_strip_lies_within_a_pixel_of_the_deepest_one() {
    const LINES: &[([f64; 2], [f64; 2], f32)] = &[
        ([13.0, 14.0], [0.0, 1.0], 0.85),
        ([14.0, 15.0], [0.0, 1.0], 0.05),
    ];
    // The deepest strip at 13.8 px and at 14 px, the left out one at 13 px.
    for (scale, size) in [(1, [150.0, 115.0]), (3, [150.0, 115.0])] {
        let lines = Scene {
            scale,
            size,
            areas: LINES,
            ..UPRIGHT
        };
        assert!(!doubtful(&lines), "scale {scale}");
    }
}

/// The limit is a share of 0.12 of the step from the surroundings to the
/// panel, and a change of exactly that size is allowed: 3/64 of 25/64.
#[test]
fn a_change_of_exactly_the_limit_is_allowed() {
    let along_the_top = |level: f32| {
        let mut img = Image::filled(320, 240, [0.0625; 3]);
        for y in 60..180 {
            for x in 80..240 {
                img.set(x, y, [if y < 70 { level } else { 0.453125 }; 3]);
            }
        }
        let d = detect(&img).unwrap();
        assert!(d.refined);
        assert_eq!(d.panel_black - d.background, 25.0 / 64.0);
        d.doubtful
    };
    assert!(!along_the_top(0.453125 + 3.0 / 64.0));
    assert!(along_the_top(0.501));
}

/// The strips start close to the edge: a bright line one pixel inside it
/// reaches the first one, at 2.5 px, but none from 3 px on.
#[test]
fn a_line_one_pixel_inside_an_edge_is_noticed() {
    for side in 0..4 {
        let line = Scene {
            side,
            areas: &[([1.0, 2.0], [0.0, 1.0], 0.65)],
            ..UPRIGHT
        };
        assert!(doubtful(&line), "side {side}");
    }
}
