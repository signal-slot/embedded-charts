//! Scatter charts with two markers and collision strategy `Hide`: the number of
//! markers drawn, against the rule documented on `CollisionStrategy`. See
//! README.md. No allocator, no `std`.
#![no_std]

use core::convert::Infallible;
use core::fmt::{self, Write};
use core::hint::black_box;

use embedded_charts::chart::traits::{Chart, Margins};
use embedded_charts::chart::{CollisionSettings, CollisionStrategy, PointShape, ScatterChart};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::Rgb565,
    primitives::Rectangle,
    Pixel,
};

/// `(dx, dy, required)`: two markers of size 1 whose centres are `(dx, dy)`
/// pixels apart and must be `required` pixels apart (`min_distance` is
/// `required - 1`). The last one is a control: with `dx` above 20 the library
/// takes the other branch, which is correct.
pub const CASES: [(u32, u32, u32); 5] = [(1, 0, 6), (3, 4, 6), (3, 4, 5), (20, 0, 21), (21, 0, 24)];

/// Counts the square markers: each is one `fill_solid` of one pixel.
#[derive(Default)]
struct Markers {
    count: u32,
    places: [Point; 2],
    other: bool,
}

impl OriginDimensions for Markers {
    fn size(&self) -> Size {
        Size::new(64, 64)
    }
}

impl DrawTarget for Markers {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.other |= pixels.into_iter().next().is_some();
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        match self.places.get_mut(self.count as usize) {
            Some(place) if area.size == Size::new(1, 1) => *place = area.top_left,
            _ => self.other = true,
        }
        self.count += 1;
        Ok(())
    }
}

/// Draws the two markers. `None` if anything but the expected markers was drawn
/// or the chart reported an error.
fn draw(dx: u32, dy: u32, required: u32) -> Option<u32> {
    let chart = ScatterChart::<Rgb565>::builder()
        .point_shape(PointShape::Square)
        .point_size(1)
        .margins(Margins::all(0))
        .with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: required - 1,
            strategy: CollisionStrategy::Hide,
        })
        .build()
        .ok()?;
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    data.push(Point2D::new(0.0, 0.0)).ok()?;
    data.push(Point2D::new(black_box(dx) as f32, black_box(dy) as f32))
        .ok()?;
    let viewport = Rectangle::new(Point::zero(), Size::new(dx + 1, dy + 1));
    let mut markers = Markers::default();
    chart
        .draw(&data, chart.config(), viewport, &mut markers)
        .ok()?;
    // Two markers must really be `(dx, dy)` apart, or the case shows nothing.
    let [a, b] = markers.places;
    let apart = markers.count != 2 || (a.x.abs_diff(b.x), a.y.abs_diff(b.y)) == (dx, dy);
    (!markers.other && apart).then_some(markers.count)
}

/// Writes the backend line, one line per case and a last line `done`.
pub fn report(out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "backend={}",
        core::any::type_name_of_val(&embedded_charts::math::Math::backend())
    )?;
    for (dx, dy, required) in CASES {
        // Closer than required: the second marker is hidden.
        let correct = if dx * dx + dy * dy < required * required {
            1
        } else {
            2
        };
        write!(out, "case ({dx}, {dy}) required {required}: ")?;
        match draw(dx, dy, required) {
            Some(n) if n == correct => writeln!(out, "OK {n} markers")?,
            // The known fault: both markers where one is right.
            Some(2) if correct == 1 => writeln!(out, "WRONG 2 markers, 1 is right")?,
            Some(n) => writeln!(out, "UNEXPECTED {n} markers, {correct} right")?,
            None => writeln!(out, "UNEXPECTED draw failed or drew something else")?,
        }
    }
    writeln!(out, "done {}", CASES.len())
}
