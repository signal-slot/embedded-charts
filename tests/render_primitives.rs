//! Render helpers: outlines of triangles and diamonds.

use core::convert::Infallible;
use embedded_charts::{
    render::{ChartRenderer, PrimitiveRenderer},
    style::{FillStyle, LineStyle, StrokeStyle},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: i32 = 96;
const STROKE: Rgb565 = Rgb565::GREEN;
const FILL: Rgb565 = Rgb565::BLUE;

/// Records the pixels; drawing off the canvas is an error of the test.
#[derive(Clone, PartialEq)]
struct Canvas(Vec<Option<Rgb565>>);

impl Canvas {
    fn drawn(f: impl FnOnce(&mut Canvas)) -> Self {
        let mut canvas = Self(vec![None; (SIDE * SIDE) as usize]);
        f(&mut canvas);
        canvas
    }

    fn at(&self, p: Point) -> Option<Rgb565> {
        self.0[(p.y * SIDE + p.x) as usize]
    }

    /// Rows of `area`, `#` for a drawn pixel
    fn rows(&self, area: Rectangle) -> Vec<String> {
        area.rows()
            .map(|y| {
                area.columns()
                    .map(|x| match self.at(Point::new(x, y)) {
                        Some(_) => '#',
                        None => '.',
                    })
                    .collect()
            })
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
            assert!(self.bounding_box().contains(p), "{p} is off the canvas");
            self.0[(p.y * SIDE + p.x) as usize] = Some(c);
        }
        Ok(())
    }
}

fn triangle(corners: [Point; 3], stroke: Option<u32>, fill: bool) -> Canvas {
    let stroke = stroke.map(|width| StrokeStyle::new(STROKE, width));
    let fill = fill.then(|| FillStyle::solid(FILL));
    let [a, b, c] = corners;
    Canvas::drawn(|t| {
        PrimitiveRenderer::draw_triangle(a, b, c, stroke.as_ref(), fill.as_ref(), t).unwrap()
    })
}

fn diamond(center: Point, size: u32, stroke: Option<u32>, fill: bool) -> Canvas {
    let stroke = stroke.map(|width| StrokeStyle::new(STROKE, width));
    let fill = fill.then(|| FillStyle::solid(FILL));
    Canvas::drawn(|t| {
        PrimitiveRenderer::draw_diamond(center, size, stroke.as_ref(), fill.as_ref(), t).unwrap()
    })
}

/// The closed outline through `corners`, one line per edge
fn outline(corners: &[Point], width: u32) -> Canvas {
    let style = LineStyle::solid(STROKE).width(width);
    Canvas::drawn(|t| {
        for (i, start) in corners.iter().enumerate() {
            let end = corners[(i + 1) % corners.len()];
            ChartRenderer::draw_line(*start, end, &style, t).unwrap();
        }
    })
}

/// `top` where it has a pixel, `below` elsewhere
fn over(top: &Canvas, below: &Canvas) -> Canvas {
    Canvas(top.0.iter().zip(&below.0).map(|(t, b)| t.or(*b)).collect())
}

fn triangles() -> [[Point; 3]; 6] {
    let p = Point::new;
    [
        [p(10, 60), p(40, 9), p(75, 33)],
        [p(70, 10), p(12, 25), p(33, 80)],
        // Flat top, flat bottom, a line and a point
        [p(10, 10), p(50, 10), p(20, 40)],
        [p(10, 40), p(50, 40), p(20, 10)],
        [p(10, 10), p(50, 10), p(20, 10)],
        [p(10, 10), p(10, 10), p(10, 10)],
    ]
}

#[test]
fn triangle_outline_is_on_top_of_the_fill() {
    for corners in triangles() {
        let fill = triangle(corners, None, true);
        for width in [1, 2, 3, 6] {
            let edges = outline(&corners, width);
            let both = triangle(corners, Some(width), true);
            assert!(
                both == over(&edges, &fill),
                "{corners:?} with a {width} px outline"
            );
            assert!(triangle(corners, Some(width), false) == edges);
        }
    }
}

const DIAMOND_CENTER: Point = Point::new(45, 44);
const DIAMOND_SIZES: [u32; 8] = [0, 1, 2, 3, 5, 8, 20, 61];

fn diamond_corners(size: u32) -> [Point; 4] {
    let half = size as i32 / 2;
    [(0, -half), (half, 0), (0, half), (-half, 0)].map(|(x, y)| DIAMOND_CENTER + Point::new(x, y))
}

#[test]
fn diamond_outline_has_no_line_through_the_middle() {
    let canvas = diamond(DIAMOND_CENTER, 20, Some(1), false);
    assert_eq!(canvas.at(DIAMOND_CENTER), None);
    for size in DIAMOND_SIZES {
        for width in [1, 2, 3, 6] {
            assert!(
                diamond(DIAMOND_CENTER, size, Some(width), false)
                    == outline(&diamond_corners(size), width),
                "size {size} with a {width} px outline"
            );
        }
    }
}

#[test]
fn diamond_outline_is_on_top_of_the_fill() {
    for size in DIAMOND_SIZES {
        let fill = diamond(DIAMOND_CENTER, size, None, true);
        for width in [1, 2, 3, 6] {
            assert!(
                diamond(DIAMOND_CENTER, size, Some(width), true)
                    == over(&outline(&diamond_corners(size), width), &fill),
                "size {size} with a {width} px outline"
            );
        }
    }
}

/// Line and scatter markers are fill-only triangles and diamonds. The missing
/// base row of the triangle is known and kept.
#[test]
fn fill_only_pixels_are_unchanged() {
    let p = Point::new;
    let area = Rectangle::new(p(5, 5), Size::new_equal(9));
    assert_eq!(
        triangle([p(9, 5), p(5, 13), p(13, 13)], None, true).rows(area),
        [
            "....#....",
            "....#....",
            "...###...",
            "...###...",
            "..#####..",
            "..#####..",
            ".#######.",
            ".#######.",
            ".........",
        ]
    );
    assert_eq!(
        diamond(p(9, 9), 8, None, true).rows(area),
        [
            "....#....",
            "...###...",
            "..#####..",
            ".#######.",
            "#########",
            ".#######.",
            "..#####..",
            "...###...",
            "....#....",
        ]
    );

    // FNV-1a over the coverage of larger and degenerate shapes, recorded before
    // the outline fixes.
    let hash = |canvas: Canvas| {
        canvas.0.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, c| {
            (h ^ c.is_some() as u64).wrapping_mul(0x0100_0000_01b3)
        })
    };
    assert_eq!(
        triangles().map(|corners| hash(triangle(corners, None, true))),
        [
            0x2d2e_cab2_93f1_df53,
            0x5ee3_708c_ec2c_69a5,
            0x5b81_874e_045c_a768,
            0xe598_ecd6_6a91_b319,
            0xf81e_db9d_d97f_c334,
            0x1cf7_d9da_72de_4a2c
        ]
    );
    assert_eq!(
        DIAMOND_SIZES.map(|size| hash(diamond(DIAMOND_CENTER, size, None, true))),
        [
            0x1ec2_93d9_e83d_d2ba,
            0x1ec2_93d9_e83d_d2ba,
            0x6167_373b_17df_c21e,
            0x6167_373b_17df_c21e,
            0x0343_98fd_a137_c226,
            0xbad1_aece_10bd_7b62,
            0x1928_b5fd_476f_1bf6,
            0xb638_41ad_65c8_fd5e
        ]
    );
}
