//! Gradient and pattern fills reach the target as one call per row (or column),
//! with the same pixels as a per-pixel reference.

#![cfg(feature = "color-support")]

use core::convert::Infallible;
use embedded_charts::{
    render::ChartRenderer,
    style::{
        FillStyle, GradientDirection, LinearGradient, PatternFill, PatternType, RadialGradient,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 48;
const H: usize = 40;

struct Counting {
    px: [[Option<Rgb565>; W]; H],
    draw_iter: usize,
    fill_solid: usize,
    fill_contiguous: usize,
}

impl Counting {
    fn new() -> Self {
        Self {
            px: [[None; W]; H],
            draw_iter: 0,
            fill_solid: 0,
            fill_contiguous: 0,
        }
    }
    fn set(&mut self, p: Point, c: Rgb565) {
        if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
            self.px[p.y as usize][p.x as usize] = Some(c);
        }
    }
    fn calls(&self) -> usize {
        self.draw_iter + self.fill_solid + self.fill_contiguous
    }
}

impl OriginDimensions for Counting {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Counting {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Infallible> {
        self.draw_iter += 1;
        for Pixel(p, c) in it {
            self.set(p, c);
        }
        Ok(())
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Infallible> {
        self.fill_contiguous += 1;
        let mut it = colors.into_iter();
        for p in area.points() {
            let c = it.next().expect("fill_contiguous needs area-many colours");
            self.set(p, c);
        }
        assert!(it.next().is_none(), "too many colours for area");
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        self.fill_solid += 1;
        for p in area.points() {
            self.set(p, color);
        }
        Ok(())
    }
}

fn reference(rect: Rectangle, f: impl Fn(i32, i32, i32, i32) -> Rgb565) -> Counting {
    let mut r = Counting::new();
    for y in 0..rect.size.height as i32 {
        for x in 0..rect.size.width as i32 {
            r.set(
                rect.top_left + Point::new(x, y),
                f(x, y, rect.size.width as i32, rect.size.height as i32),
            );
        }
    }
    r
}

fn same(a: &Counting, b: &Counting) {
    assert!(a.px == b.px, "pixels differ");
}

// Includes a rectangle that is partly outside the target.
const RECTS: [Rectangle; 2] = [
    Rectangle::new(Point::new(4, 3), Size::new(30, 20)),
    Rectangle::new(Point::new(-5, -3), Size::new(20, 12)),
];

#[test]
fn pattern_fill_is_one_call_per_row() {
    let patterns = [
        PatternType::HorizontalLines {
            spacing: 4,
            width: 2,
        },
        PatternType::VerticalLines {
            spacing: 5,
            width: 2,
        },
        PatternType::DiagonalLines {
            spacing: 6,
            width: 2,
        },
        PatternType::Dots {
            spacing: 6,
            radius: 2,
        },
        PatternType::Checkerboard { size: 3 },
        PatternType::CrossHatch {
            spacing: 7,
            width: 1,
        },
    ];
    for rect in RECTS {
        for pt in patterns {
            let pat = PatternFill::new(Rgb565::RED, Rgb565::BLUE, pt);
            let mut t = Counting::new();
            ChartRenderer::draw_filled_rectangle(rect, &FillStyle::pattern(pat), &mut t).unwrap();
            assert_eq!(t.draw_iter, 0);
            assert!(
                t.calls() <= rect.size.height as usize,
                "{} calls",
                t.calls()
            );
            same(&t, &reference(rect, |x, y, _, _| pat.color_at(x, y)));
        }
    }
}

#[test]
fn radial_gradient_is_one_call_per_row() {
    for rect in RECTS {
        let g = RadialGradient::simple(Rgb565::WHITE, Rgb565::BLACK, Point::new(50, 50)).unwrap();
        let mut t = Counting::new();
        ChartRenderer::draw_filled_rectangle(rect, &FillStyle::radial_gradient(g.clone()), &mut t)
            .unwrap();
        assert_eq!(t.draw_iter, 0);
        assert!(t.calls() <= rect.size.height as usize);

        let (w, h) = (rect.size.width as i32, rect.size.height as i32);
        let (cx, cy) = (rect.top_left.x + w / 2, rect.top_left.y + h / 2);
        let max_dx = (rect.top_left.x - cx)
            .abs()
            .max((rect.top_left.x + w - cx).abs()) as f32;
        let max_dy = (rect.top_left.y - cy)
            .abs()
            .max((rect.top_left.y + h - cy).abs()) as f32;
        let max_dist = (max_dx * max_dx + max_dy * max_dy).sqrt();
        let expect = reference(rect, |x, y, _, _| {
            let dx = (rect.top_left.x + x - cx) as f32;
            let dy = (rect.top_left.y + y - cy) as f32;
            let t = ((dx * dx + dy * dy).sqrt() / max_dist).clamp(0.0, 1.0);
            g.color_at_distance(t).unwrap()
        });
        same(&t, &expect);
    }
}

#[test]
fn linear_gradient_runs_are_single_calls() {
    for rect in RECTS {
        for dir in [GradientDirection::Horizontal, GradientDirection::Vertical] {
            let g = LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, dir).unwrap();
            let mut t = Counting::new();
            ChartRenderer::draw_filled_rectangle(
                rect,
                &FillStyle::linear_gradient(g.clone()),
                &mut t,
            )
            .unwrap();
            assert_eq!(t.draw_iter, 0);
            // Columns and rows that are off the target are not handed over.
            let visible = rect.intersection(&t.bounding_box()).size;
            let runs = if dir == GradientDirection::Horizontal {
                visible.width
            } else {
                visible.height
            } as usize;
            assert_eq!(t.fill_solid, runs);
            assert_eq!(t.calls(), runs);
            same(
                &t,
                &reference(rect, |x, y, w, h| {
                    let t = if dir == GradientDirection::Horizontal {
                        x as f32 / (w - 1) as f32
                    } else {
                        y as f32 / (h - 1) as f32
                    };
                    g.color_at(t).unwrap()
                }),
            );
        }
    }
}
