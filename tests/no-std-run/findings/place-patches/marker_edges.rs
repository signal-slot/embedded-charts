//! A marker that reaches into the target from outside must be drawn there.
//! See `README.md` next to this file; `check.sh` copies it to `tests/` of a
//! scratch copy of the library.

#![cfg(feature = "scatter")]

use embedded_charts::chart::traits::{Chart, Margins};
use embedded_charts::chart::{BorderStyle, PointShape, ScatterChart};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle, Pixel};

/// A target that covers `area`, with a bounding box to match, as
/// `display.clipped(&area)` has. `None` was not drawn.
struct Frame {
    area: Rectangle,
    px: Vec<Option<Rgb565>>,
}

impl Frame {
    fn new(area: Rectangle) -> Self {
        let pixels = area.size.width * area.size.height;
        Self {
            area,
            px: vec![None; pixels as usize],
        }
    }

    fn index(&self, p: Point) -> Option<usize> {
        let d = p - self.area.top_left;
        self.area
            .contains(p)
            .then(|| d.y as usize * self.area.size.width as usize + d.x as usize)
    }
}

impl Dimensions for Frame {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if let Some(i) = self.index(p) {
                self.px[i] = Some(c);
            }
        }
        Ok(())
    }
}

/// Counts the areas around the marker of (0, 0), whose centre is at (0, 20),
/// where the clipped picture is not the full picture inside the area.
fn wrong_areas(shape: PointShape, size: u32, border: u32, aa: bool) -> (u32, u32) {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    data.push(Point2D::new(0.0, 0.0)).unwrap();
    data.push(Point2D::new(1.0, 1.0)).unwrap();
    let mut builder = ScatterChart::builder()
        .margins(Margins::all(0))
        .point_color(Rgb565::RED)
        .point_shape(shape)
        .point_size(size);
    if border > 0 {
        builder = builder.point_border(BorderStyle {
            color: Rgb565::GREEN,
            width: border,
        });
    }
    #[cfg(feature = "anti-aliasing")]
    if aa {
        builder = builder.anti_alias(Rgb565::BLACK);
    }
    let _ = aa;
    let chart = builder.build().unwrap();
    let viewport = Rectangle::new(Point::zero(), Size::new(41, 21));
    let mut full = Frame::new(Rectangle::new(Point::new(-48, -48), Size::new(140, 140)));
    chart
        .draw(&data, chart.config(), viewport, &mut full)
        .unwrap();

    let (mut wrong, mut areas) = (0, 0);
    let side = 8;
    // Every position from "beyond the marker" to "beyond it on the other side".
    let reach = (size / 2 + border + 3) as i32;
    for dy in -reach - side..=reach {
        for dx in -reach - side..=reach {
            let area = Rectangle::new(Point::new(dx, 20 + dy), Size::new_equal(side as u32));
            let mut got = Frame::new(area);
            chart
                .draw(&data, chart.config(), viewport, &mut got)
                .unwrap();
            let same = area
                .points()
                .zip(&got.px)
                .all(|(p, got)| *got == full.px[full.index(p).unwrap()]);
            areas += 1;
            wrong += u32::from(!same);
        }
    }
    (wrong, areas)
}

const SHAPES: [PointShape; 7] = [
    PointShape::Circle,
    PointShape::Square,
    PointShape::Diamond,
    PointShape::Triangle,
    PointShape::Cross,
    PointShape::X,
    PointShape::Star,
];

fn check(borders: &[u32], aa: bool) {
    let mut bad = 0;
    for shape in SHAPES {
        for &border in borders {
            let (mut wrong, mut areas) = (0, 0);
            for size in [1, 2, 3, 4, 5, 8, 11] {
                let (w, a) = wrong_areas(shape, size, border, aa);
                wrong += w;
                areas += a;
            }
            println!("{shape:?}, border {border}: wrong in {wrong} of {areas} areas");
            bad += wrong;
        }
    }
    assert_eq!(bad, 0);
}

#[test]
fn strokes_are_not_cut_off() {
    check(&[0], false);
}

#[test]
fn borders_are_not_cut_off() {
    check(&[1, 2, 3, 6, 9], false);
}

/// Only circles are drawn anti-aliased, with the border inside the radius; the
/// other shapes are drawn as above.
#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_markers_are_not_cut_off() {
    check(&[0, 1, 3], true);
}
