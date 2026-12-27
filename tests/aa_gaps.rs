//! What the anti-aliased helpers promise about targets, clipping, draw calls
//! and sector edges.

#![cfg(feature = "anti-aliasing")]

use core::f32::consts::{FRAC_PI_2, PI, TAU};
use embedded_charts::render::aa::{
    draw_aa_polyline, draw_aa_ring, fill_aa_circle, fill_aa_sector, AntiAlias,
};
use embedded_graphics::pixelcolor::Rgb888;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::Pixel;
use std::collections::BTreeMap;

const FG: Rgb888 = Rgb888::WHITE;

/// The red level of every pixel written.
type Picture = BTreeMap<(i32, i32), u8>;

/// A draw target that records the pixels, the calls and the writes outside
/// its area.
struct Recorder {
    area: Rectangle,
    px: Picture,
    /// Calls of `draw_iter`, `fill_contiguous` and `fill_solid`.
    calls: [usize; 3],
    outside: usize,
}

impl Recorder {
    fn put(&mut self, p: Point, c: Rgb888) {
        if !self.area.contains(p) {
            self.outside += 1;
        }
        self.px.insert((p.x, p.y), c.r());
    }
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb888>>,
    {
        self.calls[0] += 1;
        for Pixel(p, c) in pixels {
            self.put(p, c);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb888>,
    {
        self.calls[1] += 1;
        for (p, c) in area.points().zip(colors) {
            self.put(p, c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb888) -> Result<(), Self::Error> {
        self.calls[2] += 1;
        for p in area.points() {
            self.put(p, color);
        }
        Ok(())
    }
}

fn aa() -> AntiAlias<Rgb888> {
    AntiAlias::over(Rgb888::BLACK)
}

/// Record what `draw` does to a `side` x `side` target at `(origin, origin)`.
fn record(origin: i32, side: u32, draw: impl FnOnce(&mut Recorder)) -> Recorder {
    let mut target = Recorder {
        area: Rectangle::new(Point::new(origin, origin), Size::new(side, side)),
        px: Picture::new(),
        calls: [0; 3],
        outside: 0,
    };
    draw(&mut target);
    target
}

fn line(origin: i32, points: [(f32, f32); 2], width: f32) -> Recorder {
    record(origin, 64, |t| {
        draw_aa_polyline(&points, width, FG, &aa(), t).unwrap()
    })
}

fn disc(origin: i32, center: (f32, f32), radius: f32) -> Recorder {
    record(origin, 64, |t| {
        fill_aa_circle(center, radius, FG, &aa(), t).unwrap()
    })
}

fn ring(center: (f32, f32), outer: f32, inner: f32) -> Recorder {
    record(0, 64, |t| {
        draw_aa_ring(center, outer, inner, FG, &aa(), t).unwrap()
    })
}

fn sector(side: u32, center: (f32, f32), radius: f32, start: f32, end: f32) -> Recorder {
    record(0, side, |t| {
        fill_aa_sector(center, radius, 0.0, start, end, FG, &aa(), t).unwrap()
    })
}

fn level(picture: &Picture, x: i32, y: i32) -> u8 {
    picture.get(&(x, y)).copied().unwrap_or(0)
}

/// The largest difference between `moved`, shifted back by 32 pixels, and
/// `base`.
fn shifted_difference(moved: &Picture, base: &Picture) -> u8 {
    let back: Picture = moved
        .iter()
        .map(|(&(x, y), &v)| ((x + 32, y + 32), v))
        .collect();
    back.keys()
        .chain(base.keys())
        .map(|&(x, y)| level(&back, x, y).abs_diff(level(base, x, y)))
        .max()
        .unwrap_or(0)
}

#[test]
fn target_with_a_negative_origin_shows_the_same_picture() {
    for i in 0..16 {
        let o = i as f32 * 0.25;
        let points = |d: f32| [(d + 10.0 + o, d + 9.0 + o), (d + 40.0, d + 33.0 + o)];
        let base = line(0, points(0.0), 4.0);
        let moved = line(-32, points(-32.0), 4.0);
        let d = shifted_difference(&moved.px, &base.px);
        assert!(d <= 1, "line, offset {o}: {d}");

        let base = disc(0, (20.0 + o, 21.0 + o), 9.0);
        let moved = disc(-32, (o - 12.0, o - 11.0), 9.0);
        let d = shifted_difference(&moved.px, &base.px);
        assert!(d <= 1, "disc, offset {o}: {d}");
    }
}

#[test]
fn line_with_an_infinite_squared_length_paints_nothing() {
    let t = line(0, [(-3e19, -3e19), (3e19, 3e19)], 3.0);
    assert_eq!(t.px.len(), 0);
}

#[test]
fn ring_with_a_full_run_on_the_last_column_stays_inside_the_target() {
    for (center, outer, inner) in [
        ((30.988914, 43.984337), 39.625095, 36.80585),
        ((28.911617, 44.366432), 38.828167, 32.94997),
        ((30.869625, -3.2867832), 38.409424, 33.04666),
    ] {
        let t = ring(center, outer, inner);
        assert_eq!(t.outside, 0, "center {center:?}");
    }
}

#[test]
fn fully_covered_target_is_one_fill_solid() {
    let t = disc(0, (32.0, 32.0), 200.0);
    assert_eq!(t.calls, [0, 0, 1]);
}

#[test]
fn fully_covered_row_of_a_line_is_a_fill_solid() {
    let t = line(0, [(10.0, 20.0), (40.0, 20.0)], 5.0);
    assert_eq!(t.calls[2], 1, "{:?}", t.calls);
}

/// The calls the cheaper emitter needs for the drawn pixels, row by row:
/// `runs` is one per run of full pixels plus one per batch of partial pixels
/// (a batch ends only at a full pixel), `stretches` one per stretch of
/// covered pixels.
fn calls_needed(picture: &Picture) -> usize {
    let mut total = 0;
    for y in 0..64 {
        let (mut runs, mut stretches, mut previous, mut batch) = (0, 0, 0, false);
        for x in 0..64 {
            let class = match picture.get(&(x, y)) {
                None => 0,
                Some(255) => 2,
                Some(_) => 1,
            };
            stretches += usize::from(class != 0 && previous == 0);
            if class == 2 {
                runs += usize::from(previous != 2);
                batch = false;
            } else if class == 1 && !batch {
                runs += 1;
                batch = true;
            }
            previous = class;
        }
        total += runs.min(stretches);
    }
    total
}

#[test]
fn lines_and_rings_take_no_more_calls_per_row_than_the_cheaper_emitter() {
    let check = |t: Recorder, what: &str| {
        let calls: usize = t.calls.iter().sum();
        let needed = calls_needed(&t.px);
        assert!(
            calls <= needed,
            "{what}: {calls} calls {:?}, {needed} needed",
            t.calls
        );
    };
    for i in 0..64 {
        let a = i as f32 * TAU / 64.0;
        let end = (32.25 + 28.0 * a.cos(), 31.75 + 28.0 * a.sin());
        for width in [1.0, 2.0, 3.0, 4.0] {
            check(line(0, [(32.25, 31.75), end], width), "line");
        }
    }
    for i in 0..80 {
        let r = 4.0 + i as f32 * 0.3;
        for hole in [r - 0.75, r - 2.0, r - 5.0, r * 0.5] {
            check(ring((31.75, 32.25), r, hole), "ring");
        }
    }
}

#[test]
fn end_one_whole_turn_below_start_draws_nothing() {
    let t = sector(64, (32.0, 32.0), 20.0, TAU, 0.0);
    assert_eq!(t.px.len(), 0);
}

#[test]
fn narrow_half_turn_and_nearly_full_sectors_match_the_documented_coverage() {
    let (c, r) = ((10.25f32, 9.75f32), 6.0f32);
    for sweep in [0.01, 0.1, 0.5, 1.0, PI, TAU - 1.0, TAU - 0.5, TAU - 0.01] {
        for i in 0..72 {
            let s = i as f32 * TAU / 72.0 + 0.013;
            let t = sector(20, c, r, s, s + sweep);
            // The sweep as the function sees it, after `f32` rounding.
            let w = (s + sweep) - s;
            let (sx, sy) = (s.cos(), -s.sin());
            let (ex, ey) = ((s + w).cos(), -(s + w).sin());
            for y in 0..20 {
                for x in 0..20 {
                    let (dx, dy) = (x as f32 - c.0, y as f32 - c.1);
                    let radial = (r + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0);
                    let a = (dx * sy - dy * sx + 0.5).clamp(0.0, 1.0);
                    let b = (dy * ex - dx * ey + 0.5).clamp(0.0, 1.0);
                    let tip = if w.min(TAU - w) < PI / 3.0 {
                        let (mx, my) = (sx + ex, sy + ey);
                        ((dx * mx + dy * my) / mx.hypot(my) + 1.0).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let angular = if w <= PI {
                        a.min(b).min(tip)
                    } else if tip < 1.0 {
                        a.max(b).max(1.0 - tip)
                    } else {
                        a.max(b)
                    };
                    let want = (radial.min(angular) * 255.0 + 0.5) as u8;
                    let got = level(&t.px, x, y);
                    assert!(
                        got.abs_diff(want) <= 4,
                        "sweep {sweep} start {s} at ({x}, {y}): {got}, expected {want}"
                    );
                }
            }
        }
    }
}

/// The red level of every pixel of a `SIDE` x `SIDE` target at the origin, row
/// by row. For pictures too large to compare through a [`Picture`].
struct Grid(Vec<u8>);

impl Grid {
    const SIDE: usize = 408;
}

impl OriginDimensions for Grid {
    fn size(&self) -> Size {
        Size::new_equal(Self::SIDE as u32)
    }
}

impl DrawTarget for Grid {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb888>>,
    {
        for Pixel(p, c) in pixels {
            let (x, y) = (p.x as usize, p.y as usize);
            if x < Self::SIDE && y < Self::SIDE {
                self.0[y * Self::SIDE + x] = c.r();
            }
        }
        Ok(())
    }
}

#[test]
fn sector_mirrored_in_the_diagonal_is_the_mirrored_sector() {
    let full = |start, end| {
        let mut t = Grid(vec![0; Grid::SIDE * Grid::SIDE]);
        fill_aa_sector((204.0, 204.0), 200.0, 0.0, start, end, FG, &aa(), &mut t).unwrap();
        t.0
    };
    let mut worst = 0;
    for i in 0..72 {
        let s = i as f32 * TAU / 72.0 + 0.013;
        let e = s + 1.3;
        let a = full(s, e);
        // Screen y points down, so swapping x and y turns angle θ into
        // 3π/2 - θ.
        let b = full(3.0 * FRAC_PI_2 - e, 3.0 * FRAC_PI_2 - s);
        for (y, row) in a.chunks(Grid::SIDE).enumerate() {
            let column = b[y..].iter().step_by(Grid::SIDE);
            for (&va, &vb) in row.iter().zip(column) {
                worst = worst.max(va.abs_diff(vb));
            }
        }
    }
    assert!(worst <= 8, "{worst}");
}

#[test]
fn reversing_a_line_with_both_ends_far_off_screen_changes_nothing() {
    for i in 0..32 {
        let angle = i as f32 * PI / 32.0 + 0.01;
        let (dx, dy) = (angle.cos(), angle.sin());
        let near = (32.0 - 1.2e6 * dx, 32.0 - 1.2e6 * dy);
        let far = (32.0 + 9.0e6 * dx, 32.0 + 9.0e6 * dy);
        let a = line(0, [near, far], 3.0);
        let b = line(0, [far, near], 3.0);
        assert_eq!(a.px, b.px, "angle {angle}");
    }
}
