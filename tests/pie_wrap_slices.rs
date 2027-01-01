//! Anti-aliased pies with a run of thin slices at the start angle: every slice
//! is visible wherever the run lies, also if it continues across the start
//! angle, so that it holds both the last slices and the first ones.

#![cfg(all(feature = "pie", feature = "anti-aliasing"))]

use core::convert::Infallible;
use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb888, prelude::*};

/// A square picture with the pie centre in the middle.
#[derive(PartialEq)]
struct Picture {
    side: i32,
    pixels: Vec<Option<Rgb888>>,
}

impl OriginDimensions for Picture {
    fn size(&self) -> Size {
        Size::new(self.side as u32, self.side as u32)
    }
}

impl DrawTarget for Picture {
    type Color = Rgb888;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb888>>,
    {
        for Pixel(p, color) in pixels {
            assert!((0..self.side).contains(&p.x) && (0..self.side).contains(&p.y));
            self.pixels[(p.y * self.side + p.x) as usize] = Some(color);
        }
        Ok(())
    }
}

impl Picture {
    /// The red part of the brightest red pixel.
    fn max_red(&self) -> u8 {
        self.pixels.iter().flatten().map(|c| c.r()).max().unwrap()
    }

    /// The red part of the pixel at (`dx`, `dy`) from the centre, y down.
    fn red(&self, dx: i32, dy: i32) -> u8 {
        let centre = self.side / 2;
        let index = (centre + dy) * self.side + centre + dx;
        self.pixels[index as usize].expect("drawn").r()
    }
}

/// Draw a pie in which slice `tag` is red and the others are green.
fn draw(values: &[f32], tag: usize, start: f32, radius: u32, hole: u32) -> Picture {
    let mut colors = [Rgb888::GREEN; 16];
    colors[tag] = Rgb888::RED;
    let mut builder = PieChart::builder()
        .radius(radius)
        .colors(&colors[..values.len()])
        .start_angle(start)
        .background_color(Rgb888::BLACK)
        .anti_alias(Rgb888::BLACK);
    if hole > 0 {
        builder = builder.donut(hole);
    }
    let chart: PieChart<Rgb888> = builder.build().unwrap();

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, value) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, *value)).unwrap();
    }

    let side = 2 * radius as i32 + 5;
    let mut picture = Picture {
        side,
        pixels: vec![None; (side * side) as usize],
    };
    let viewport = picture.bounding_box();
    chart
        .draw(&data, chart.config(), viewport, &mut picture)
        .unwrap();
    picture
}

/// `after` slices of `width` degrees, two wide ones, and `before` more thin
/// ones, which end at the start angle.
fn values(before: usize, after: usize, width: f32) -> Vec<f32> {
    let rest = 360.0 - width * (before + after) as f32;
    let mut values = vec![width; after];
    values.extend([0.75 * rest, 0.25 * rest]);
    values.extend(vec![width; before]);
    values
}

/// The thin slices of [`values`].
fn thin(before: usize, after: usize) -> impl Iterator<Item = usize> {
    (0..after).chain(after + 2..after + 2 + before)
}

/// Draw each thin slice at start angles all around, at several widths (in
/// pixels at the arc).
fn assert_all_visible(before: usize, after: usize) {
    for (radius, hole) in [(5, 0), (12, 0), (20, 0), (20, 10), (40, 0)] {
        for pixels in [0.002, 0.1, 0.3, 0.6, 0.9] {
            let width = (pixels / radius as f32).to_degrees();
            let values = values(before, after, width);
            for start in (0..24).map(|i| i as f32 * 15.0 + 0.2) {
                for tag in thin(before, after) {
                    assert!(
                        draw(&values, tag, start, radius, hole).max_red() > 0,
                        "slice {tag} of {before} + {after}, {pixels} pixels wide, \
                         has no pixel: start {start}, radius {radius}, hole {hole}"
                    );
                }
            }
        }
    }
}

#[test]
fn reported_pie_shows_every_slice() {
    let values = [0.1, 0.1, 269.6, 90.0, 0.1, 0.1];
    for tag in 0..values.len() {
        let red = draw(&values, tag, 150.2, 20, 0).max_red();
        assert!(red > 0, "slice {tag} has no pixel");
    }
}

#[test]
fn run_across_the_start_angle_is_visible() {
    for (before, after) in [(1, 1), (2, 2), (1, 3), (3, 1)] {
        assert_all_visible(before, after);
    }
}

#[test]
fn run_on_one_side_of_the_start_angle_is_visible() {
    for (before, after) in [(4, 0), (0, 4)] {
        assert_all_visible(before, after);
    }
}

/// Values of zero have no slice, and do not split the run.
#[test]
fn zero_values_in_the_run_change_nothing() {
    let plain = draw(&[0.1, 0.1, 269.6, 90.0, 0.1, 0.1], 0, 150.2, 20, 0);
    let zeros = [0.0, 0.1, 0.1, 269.6, 0.0, 90.0, 0.0, 0.1, 0.1, 0.0];
    assert!(draw(&zeros, 1, 150.2, 20, 0) == plain);
}

/// More thin slices than pixels for them: the last ones of the run are
/// visible and the first ones fade out, wherever the start angle cuts it. (Off
/// the axes: there one pixel at the rim can lie right on a slice.)
#[test]
fn of_too_many_thin_slices_the_later_ones_are_visible() {
    const RUN: usize = 14;
    for after in [0, 1, 7, 13] {
        let before = RUN - after;
        let values = values(before, after, 0.001);
        // The run in the order of its angles.
        let run: Vec<usize> = (after + 2..values.len()).chain(0..after).collect();
        for start in [0.2, 37.0, 150.2, 275.0] {
            let red = |tag| draw(&values, tag, start, 20, 0).max_red();
            for &tag in &run[RUN - 4..] {
                assert!(red(tag) > 0, "slice {tag}, after {after}, start {start}");
            }
            assert!(red(run[0]) < 16, "after {after}, start {start}");
        }
    }
}

/// Without a run across the start angle the last seam wins, as before: the
/// seam of a thin last slice hides that of a wide first one.
#[test]
fn last_seam_wins_without_a_run_across_the_start_angle() {
    let last_thin = draw(&[90.0, 269.9, 0.1], 0, 0.0, 20, 0);
    assert_eq!(last_thin.red(10, 0), 0);
    let first_thin = draw(&[0.1, 90.0, 269.9], 1, 0.0, 20, 0);
    assert!(first_thin.red(10, 0) > 0);
}
