//! Far-away and non-finite input to the anti-aliased helpers: no panic in
//! debug or release, what crosses the display is drawn, and non-finite
//! geometry draws nothing.

#![cfg(feature = "anti-aliasing")]

use embedded_charts::render::aa::{
    draw_aa_polyline, draw_aa_polyline_iter, draw_aa_ring, fill_aa_circle, fill_aa_sector,
    AntiAlias,
};
use embedded_graphics::{pixelcolor::Rgb888, prelude::*, primitives::Rectangle, Pixel};

const SIDE: i32 = 64;
const FG: Rgb888 = Rgb888::WHITE;
const EXTREME: [f32; 5] = [3.0e9, 1.0e30, f32::MAX, f32::INFINITY, f32::NAN];
const HUGE: [f32; 3] = [3.0e9, 1.0e30, f32::MAX];

/// A 64x64 frame whose bounding box may start anywhere. `calls` counts the
/// draw calls made on it.
#[derive(Clone, Debug, PartialEq)]
struct Frame {
    origin: Point,
    px: Vec<Option<Rgb888>>,
    calls: usize,
}

impl Frame {
    fn at(origin: Point) -> Self {
        Self {
            origin,
            px: vec![None; (SIDE * SIDE) as usize],
            calls: 0,
        }
    }

    fn new() -> Self {
        Self::at(Point::zero())
    }

    fn drawn(&self) -> usize {
        self.px.iter().filter(|p| p.is_some()).count()
    }
}

impl Dimensions for Frame {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(self.origin, Size::new(SIDE as u32, SIDE as u32))
    }
}

impl DrawTarget for Frame {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb888>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.calls += 1;
        for Pixel(p, c) in pixels {
            let x = i64::from(p.x) - i64::from(self.origin.x);
            let y = i64::from(p.y) - i64::from(self.origin.y);
            assert!(
                (0..i64::from(SIDE)).contains(&x) && (0..i64::from(SIDE)).contains(&y),
                "{p:?} is outside the target"
            );
            self.px[(y * i64::from(SIDE) + x) as usize] = Some(c);
        }
        Ok(())
    }

    // Written out so that a rectangle at the edge of the `i32` range does not
    // go through `Rectangle::points`.
    fn fill_contiguous<I: IntoIterator<Item = Rgb888>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error> {
        let Point { x, y } = area.top_left;
        let Size { width, height } = area.size;
        let points = (0..height as i32)
            .flat_map(|dy| (0..width as i32).map(move |dx| Point::new(x + dx, y + dy)));
        self.draw_iter(points.zip(colors).map(|(p, c)| Pixel(p, c)))
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb888) -> Result<(), Self::Error> {
        self.fill_contiguous(area, core::iter::repeat(color))
    }
}

fn aa() -> AntiAlias<Rgb888> {
    AntiAlias::over(Rgb888::BLACK)
}

fn frame(draw: impl FnOnce(&mut Frame)) -> Frame {
    let mut f = Frame::new();
    draw(&mut f);
    f
}

fn line(points: &[(f32, f32)], width: f32) -> Frame {
    frame(|f| draw_aa_polyline(points, width, FG, &aa(), f).unwrap())
}

fn disc(center: (f32, f32), radius: f32) -> Frame {
    frame(|f| fill_aa_circle(center, radius, FG, &aa(), f).unwrap())
}

fn ring(center: (f32, f32), outer: f32, inner: f32) -> Frame {
    frame(|f| draw_aa_ring(center, outer, inner, FG, &aa(), f).unwrap())
}

fn sector(center: (f32, f32), outer: f32, inner: f32, start: f32, end: f32) -> Frame {
    frame(|f| fill_aa_sector(center, outer, inner, start, end, FG, &aa(), f).unwrap())
}

#[test]
fn no_panic_for_extreme_values_anywhere() {
    let values: Vec<f32> = EXTREME.iter().flat_map(|&v| [v, -v]).collect();
    for &v in &values {
        for p in [(v, 32.0), (32.0, v), (v, v), (v, -v)] {
            for other in [(32.0, 32.0), (-v, 32.0), (32.0, -v), (-v, -v)] {
                for width in [2.0, v] {
                    line(&[p, other], width);
                    line(&[other, p, (10.0, 10.0)], width);
                    frame(|f| draw_aa_polyline_iter([p, other], width, FG, &aa(), f).unwrap());
                }
            }
            for radius in [9.0, v] {
                disc(p, radius);
                ring(p, radius, 4.0);
                ring(p, radius, v);
                sector(p, radius, 4.0, 0.0, 1.5);
                sector((32.0, 32.0), radius, v, 0.0, 1.5);
                sector(p, radius, 0.0, v, 1.0);
                sector(p, radius, 0.0, 1.0, v);
            }
        }
    }
}

#[test]
fn huge_disc_ring_sector_and_width_cover_the_display() {
    let full = (SIDE * SIDE) as usize;
    for v in HUGE {
        assert_eq!(disc((32.0, 32.0), v).drawn(), full, "disc {v}");
        assert_eq!(ring((32.0, 32.0), v, 0.0).drawn(), full, "ring {v}");
        assert_eq!(
            sector((32.0, 32.0), v, 0.0, 0.0, 1.5).px,
            sector((32.0, 32.0), 1000.0, 0.0, 0.0, 1.5).px,
            "sector {v}"
        );
        assert_eq!(line(&[(10.0, 10.0), (20.0, 20.0)], v).drawn(), full, "{v}");
    }
}

#[test]
fn long_ray_crosses_the_display() {
    // Up to about 1.8e19 the squared length still fits an `f32`.
    let start = (32.0, 32.0);
    for v in [3.0e9, 1.0e18] {
        for (far, near) in [
            ((v, 32.0), (1000.0, 32.0)),
            ((-v, 32.0), (-1000.0, 32.0)),
            ((32.0, v), (32.0, 1000.0)),
            ((32.0, -v), (32.0, -1000.0)),
        ] {
            assert_eq!(
                line(&[start, far], 3.0).px,
                line(&[start, near], 3.0).px,
                "{far:?}"
            );
            assert_eq!(
                line(&[far, start], 3.0).px,
                line(&[near, start], 3.0).px,
                "{far:?}"
            );
        }
    }
}

#[test]
fn non_finite_geometry_draws_nothing() {
    let nothing = Frame::new();
    for v in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        for p in [(v, 32.0), (32.0, v), (v, v)] {
            assert_eq!(line(&[p, (32.0, 32.0)], 2.0), nothing, "{p:?}");
            assert_eq!(line(&[(32.0, 32.0), p], 2.0), nothing, "{p:?}");
            assert_eq!(disc(p, 9.0), nothing, "{p:?}");
            assert_eq!(ring(p, 9.0, 0.0), nothing, "{p:?}");
            assert_eq!(ring(p, 9.0, 4.0), nothing, "{p:?}");
            assert_eq!(sector(p, 9.0, 0.0, 0.0, 1.5), nothing, "{p:?}");
        }
        assert_eq!(disc((32.0, 32.0), v), nothing, "radius {v}");
        assert_eq!(ring((32.0, 32.0), v, 4.0), nothing, "radius {v}");
        assert_eq!(sector((32.0, 32.0), v, 0.0, 0.0, 1.5), nothing, "{v}");
    }
    let width = line(&[(10.0, 10.0), (20.0, 20.0)], f32::INFINITY);
    assert_eq!(width, nothing);
}

#[test]
fn segments_beside_a_non_finite_point_are_still_drawn() {
    for v in [f32::INFINITY, f32::NAN] {
        let broken = line(
            &[(2.0, 4.0), (40.0, 4.0), (v, v), (2.0, 50.0), (40.0, 50.0)],
            2.0,
        );
        let mut expected = line(&[(2.0, 4.0), (40.0, 4.0)], 2.0);
        draw_aa_polyline(&[(2.0, 50.0), (40.0, 50.0)], 2.0, FG, &aa(), &mut expected).unwrap();
        assert_eq!(broken.px, expected.px, "{v}");
    }
}

#[test]
fn target_near_the_i32_limits() {
    for origin in [
        Point::new(i32::MAX - 10, 0),
        Point::new(0, i32::MAX - 10),
        Point::new(i32::MAX - 10, i32::MAX - 10),
        Point::new(i32::MIN, i32::MIN),
    ] {
        let mut f = Frame::at(origin);
        fill_aa_circle((0.0, 0.0), f32::MAX, FG, &aa(), &mut f).unwrap();
        // Everything is covered but the column and row at `i32::MAX`.
        let side = |start: i32| (i64::from(i32::MAX) - i64::from(start)).min(64) as usize;
        assert_eq!(f.drawn(), side(origin.x) * side(origin.y), "{origin:?}");

        draw_aa_ring((0.0, 0.0), f32::MAX, 0.0, FG, &aa(), &mut f).unwrap();
        fill_aa_sector((0.0, 0.0), f32::MAX, 0.0, 0.0, 1.5, FG, &aa(), &mut f).unwrap();
        let far = (origin.x as f32 + 5.0, origin.y as f32 + 5.0);
        draw_aa_polyline(&[(0.0, 0.0), far], 2.0, FG, &aa(), &mut f).unwrap();
        draw_aa_polyline_iter([far, far], f32::MAX, FG, &aa(), &mut f).unwrap();
    }
}
