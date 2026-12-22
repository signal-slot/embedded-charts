//! Behaviour of the render helpers that no other test notices a change of,
//! found by a mutation survey of `src/render/base.rs`.
//!
//! Three tests pin a present choice and may be changed on purpose:
//! `thick_dashed_diagonal_is_cut_along_y` (at exactly 45 degrees the dashes
//! could as well be cut along x) and the two `rgb565_*_gradient_pixels` tests
//! (the 3x3 block size). The colour tests compare with the gradient's own
//! interpolation, so they need no tolerance on any maths backend; the radial
//! distance is computed in `f32` on all of them.
#![cfg(all(feature = "color-support", feature = "animations"))]
use core::convert::Infallible;
use embedded_charts::{
    chart::traits::AnimationRenderer,
    render::{AnimationFrameRenderer, ChartRenderer},
    style::{
        FillStyle, GradientDirection, GradientInterpolation, LinePattern, LineStyle,
        LinearGradient, RadialGradient, RadialGradientInterpolation,
    },
};
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};

const SIDE: i32 = 64;

/// Clips like a display and counts the fills that reach outside it.
struct Canvas {
    px: Vec<Option<Rgb565>>,
    outside: usize,
}

impl Canvas {
    fn drawn(f: impl FnOnce(&mut Canvas)) -> Self {
        let mut canvas = Canvas {
            px: vec![None; (SIDE * SIDE) as usize],
            outside: 0,
        };
        f(&mut canvas);
        canvas
    }
    fn at(&self, x: i32, y: i32) -> Option<Rgb565> {
        self.px[(y * SIDE + x) as usize]
    }
    fn set(&self) -> Vec<(i32, i32)> {
        (0..SIDE)
            .flat_map(|y| (0..SIDE).map(move |x| (x, y)))
            .filter(|&(x, y)| self.at(x, y).is_some())
            .collect()
    }
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new_equal(SIDE as u32)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, c) in pixels {
            if self.bounding_box().contains(p) {
                self.px[(p.y * SIDE + p.x) as usize] = Some(c);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        if area.intersection(&self.bounding_box()) != *area {
            self.outside += 1;
        }
        self.draw_iter(area.points().map(|p| Pixel(p, color)))
    }
}

fn dashed(width: u32) -> LineStyle<Rgb565> {
    LineStyle::solid(Rgb565::WHITE)
        .width(width)
        .pattern(LinePattern::Dashed)
}

fn p(x: i32, y: i32) -> Point {
    Point::new(x, y)
}

#[test]
fn vertical_gradient_rows_span_the_whole_gradient() {
    let gradient: LinearGradient<Rgb565, 4> =
        LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, GradientDirection::Vertical).unwrap();
    let fill = FillStyle::linear_gradient(
        LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, GradientDirection::Vertical).unwrap(),
    );
    for h in 2..=16u32 {
        let c = Canvas::drawn(|t| {
            ChartRenderer::draw_filled_rectangle(Rectangle::new(p(3, 3), Size::new(4, h)), &fill, t)
                .unwrap()
        });
        for y in 0..h {
            let expected = gradient.color_at(y as f32 / (h - 1) as f32);
            assert_eq!(c.at(3, 3 + y as i32), expected, "height {h} row {y}");
        }
    }
}

#[test]
fn thick_dashed_diagonal_is_cut_along_y() {
    let (start, end) = (p(5, 5), p(45, 45));
    let c = Canvas::drawn(|t| ChartRenderer::draw_line(start, end, &dashed(3), t).unwrap());
    let mut expected: Vec<(i32, i32)> = Line::new(start, end)
        .into_styled(PrimitiveStyle::with_stroke(Rgb565::WHITE, 3))
        .pixels()
        .filter(|Pixel(q, _)| (q.y - start.y).clamp(0, 40) % 18 < 12)
        .map(|Pixel(q, _)| (q.x, q.y))
        .collect();
    expected.sort_by_key(|&(x, y)| (y, x));
    assert_eq!(c.set(), expected);
}

#[test]
fn dashes_that_cross_the_target_edge_are_cut_to_it() {
    // Every start offset, so that each phase of the pattern meets the edge.
    for s in 0..6 {
        for (start, end) in [
            (p(s, 2), p(200, 2)),
            (p(200, 2), p(s, 2)),
            (p(2, s), p(2, 200)),
            (p(2, 200), p(2, s)),
        ] {
            let c = Canvas::drawn(|t| ChartRenderer::draw_line(start, end, &dashed(1), t).unwrap());
            assert_eq!(c.outside, 0, "{start} {end}");
        }
    }
}

#[test]
fn a_dashed_line_with_one_visible_pixel_draws_it() {
    let c = Canvas::drawn(|t| ChartRenderer::draw_line(p(-12, 0), p(0, 0), &dashed(1), t).unwrap());
    assert_eq!(c.set(), [(0, 0)]);
}

#[test]
fn a_dashed_polyline_runs_on_along_a_right_to_left_line() {
    let style = dashed(1);
    let line = Canvas::drawn(|t| ChartRenderer::draw_line(p(30, 0), p(0, 0), &style, t).unwrap());
    let poly = Canvas::drawn(|t| {
        ChartRenderer::draw_polyline(&[p(30, 0), p(20, 0), p(0, 0)], &style, t).unwrap()
    });
    assert_eq!(poly.set(), line.set());
}

#[test]
fn a_polyline_of_two_points_is_a_line() {
    let style = LineStyle::solid(Rgb565::WHITE).width(1);
    let line = Canvas::drawn(|t| ChartRenderer::draw_line(p(1, 2), p(9, 7), &style, t).unwrap());
    let poly =
        Canvas::drawn(|t| ChartRenderer::draw_polyline(&[p(1, 2), p(9, 7)], &style, t).unwrap());
    assert!(!line.set().is_empty());
    assert_eq!(poly.set(), line.set());
}

#[test]
fn a_dashed_polyline_of_width_zero_draws_nothing() {
    let c = Canvas::drawn(|t| {
        ChartRenderer::draw_polyline(&[p(1, 1), p(9, 9), p(20, 9)], &dashed(0), t).unwrap()
    });
    assert!(c.set().is_empty());
}

#[test]
fn a_dashed_grid_of_width_zero_draws_nothing() {
    let c = Canvas::drawn(|t| {
        ChartRenderer::draw_grid(
            Rectangle::new(p(1, 1), Size::new(20, 1)),
            Size::new(5, 5),
            &dashed(0),
            t,
        )
        .unwrap()
    });
    assert!(c.set().is_empty());
}

#[test]
fn reset_drops_pending_frames_and_the_last_time() {
    let mut frames = AnimationFrameRenderer::new(60);
    assert!(!frames.update(0));
    assert!(frames.update(1000)); // one more frame is pending
    frames.reset();
    assert!(!frames.update(5000));
    assert!(!frames.update(5000));
}

struct Needs(bool);

impl AnimationRenderer<Rgb565> for Needs {
    fn needs_frame_update(&self) -> bool {
        self.0
    }
    fn frame_rate(&self) -> u32 {
        60
    }
    fn set_frame_rate(&mut self, _: u32) {}
}

#[test]
fn charts_need_update_if_any_chart_does() {
    let frames = AnimationFrameRenderer::new(60);
    let (idle, busy) = (Needs(false), Needs(true));
    assert!(!frames.charts_need_update::<Rgb565>(&[]));
    assert!(!frames.charts_need_update::<Rgb565>(&[&idle]));
    assert!(frames.charts_need_update::<Rgb565>(&[&idle, &busy]));
}

// No other test compares the colours of the two rgb565 functions.
#[test]
fn rgb565_linear_gradient_pixels() {
    use GradientDirection::*;
    let (w, h) = (20u32, 14u32);
    let rect = Rectangle::new(p(3, 5), Size::new(w, h));
    for direction in [Horizontal, Vertical, Diagonal, ReverseDiagonal] {
        let g: LinearGradient<Rgb565, 4> =
            LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, direction).unwrap();
        let c = Canvas::drawn(|t| {
            ChartRenderer::draw_linear_gradient_rect_rgb565(rect, &g, t).unwrap()
        });
        assert_eq!(c.set().len(), (w * h) as usize);
        assert_eq!(c.outside, 0);
        for y in 0..h {
            for x in 0..w {
                let (bx, by) = (x / 3 * 3, y / 3 * 3);
                let (n, d) = match direction {
                    Horizontal => (x, w - 1),
                    Vertical => (y, h - 1),
                    Diagonal => (bx + by, w + h - 2),
                    ReverseDiagonal => ((w - 1 - bx) + by, w + h - 2),
                    _ => unreachable!(),
                };
                assert_eq!(
                    c.at(3 + x as i32, 5 + y as i32),
                    g.interpolated_color_at(n as f32 / d as f32),
                    "{direction:?} {x},{y}"
                );
            }
        }
    }
}

#[test]
fn rgb565_radial_gradient_pixels() {
    let (w, h) = (20i32, 14i32);
    let rect = Rectangle::new(p(3, 5), Size::new(w as u32, h as u32));
    let g: RadialGradient<Rgb565, 4> =
        RadialGradient::simple(Rgb565::RED, Rgb565::BLUE, p(50, 50)).unwrap();
    let c =
        Canvas::drawn(|t| ChartRenderer::draw_radial_gradient_rect_rgb565(rect, &g, t).unwrap());
    assert_eq!(c.set().len(), (w * h) as usize);
    let max = (10.0f32 * 10.0 + 7.0 * 7.0).sqrt();
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = ((x / 3 * 3 - 10) as f32, (y / 3 * 3 - 7) as f32);
            let t = ((dx * dx + dy * dy).sqrt() / max).min(1.0);
            assert_eq!(
                c.at(3 + x, 5 + y),
                g.interpolated_color_at_distance(t),
                "{x},{y}"
            );
        }
    }
}
