//! `CollisionStrategy::Offset` keeps the centre of a moved point inside the
//! plot area.
//!
//! All data coordinates are 0 or 10, so every position is exact and the tests
//! hold for every math backend.
#![cfg(feature = "scatter")]

use embedded_charts::chart::traits::{Chart, Margins};
use embedded_charts::chart::{
    CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy, ConnectionStyle,
    LinePattern, PointShape, PointStyle, ScatterChart,
};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::{Line, Primitive, PrimitiveStyle, Rectangle},
    Drawable, Pixel,
};

const N: usize = 64;
/// Margins of 10 in a 64x64 viewport: the plot area is 10..=53 on both axes.
const MARGIN: u32 = 10;
const LO: i32 = 10;
const HI: i32 = 53;

/// Marker colour of each point, by its index in the data.
const COLORS: [Rgb565; 4] = [Rgb565::RED, Rgb565::BLUE, Rgb565::YELLOW, Rgb565::CYAN];
const LINE: Rgb565 = Rgb565::GREEN;

struct Fb {
    px: [Rgb565; N * N],
    /// Set if anything was drawn outside the display.
    outside: bool,
}

impl Fb {
    fn new() -> Self {
        Self {
            px: [Rgb565::BLACK; N * N],
            outside: false,
        }
    }

    /// The only pixel of the given colour.
    fn only(&self, color: Rgb565) -> Point {
        let mut found = None;
        for (i, c) in self.px.iter().enumerate() {
            if *c == color {
                assert!(found.is_none(), "{color:?} was drawn more than once");
                found = Some(Point::new((i % N) as i32, (i / N) as i32));
            }
        }
        found.unwrap_or_else(|| panic!("{color:?} was not drawn on the display"))
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(N as u32, N as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in it {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < N && (p.y as usize) < N {
                self.px[p.y as usize * N + p.x as usize] = c;
            } else {
                self.outside = true;
            }
        }
        Ok(())
    }
}

/// One-pixel markers with `Offset` collision handling.
fn draw(data: &[(f32, f32)], min_distance: u32, margins: Margins, connect: bool) -> Fb {
    let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for &(x, y) in data {
        series.push(Point2D::new(x, y)).unwrap();
    }
    let mut chart: ScatterChart<Rgb565> = ScatterChart::new();
    let mut style = chart.style().clone();
    style.point_style = PointStyle {
        shape: PointShape::Square,
        size: 1,
        color: Rgb565::WHITE,
        border: None,
        opacity: 1.0,
    };
    let mut colors = heapless::Vec::new();
    for color in COLORS {
        colors.push(color).unwrap();
    }
    style.color_mapping = Some(ColorMapping {
        colors,
        strategy: ColorMappingStrategy::IndexBased,
    });
    style.collision_detection = CollisionSettings {
        enabled: true,
        min_distance,
        strategy: CollisionStrategy::Offset,
    };
    if connect {
        style.show_connections = true;
        style.connection_style = Some(ConnectionStyle {
            color: LINE,
            width: 1,
            pattern: LinePattern::Solid,
        });
    }
    chart.set_style(style);
    let mut config = chart.config().clone();
    config.margins = margins;
    config.background_color = None;
    let viewport = Rectangle::new(Point::zero(), Size::new(N as u32, N as u32));
    let mut fb = Fb::new();
    chart.draw(&series, &config, viewport, &mut fb).unwrap();
    fb
}

fn margins(all: u32) -> Margins {
    Margins {
        top: all,
        right: all,
        bottom: all,
        left: all,
    }
}

/// Positions of the markers of two coincident points and of a third one that
/// only spans the data bounds.
fn pair(at: (f32, f32), other: (f32, f32), min_distance: u32) -> (Point, Point) {
    let fb = draw(&[at, at, other], min_distance, margins(MARGIN), false);
    assert!(!fb.outside);
    (fb.only(COLORS[0]), fb.only(COLORS[1]))
}

#[test]
fn right_edge_moves_left_and_down() {
    // Top right: only x would leave the plot.
    let (first, moved) = pair((10.0, 10.0), (0.0, 0.0), 5);
    assert_eq!(first, Point::new(HI, LO));
    assert_eq!(moved, Point::new(HI - 5, LO + 5));
}

#[test]
fn bottom_edge_moves_right_and_up() {
    // Bottom left: only y would leave the plot.
    let (first, moved) = pair((0.0, 0.0), (10.0, 10.0), 5);
    assert_eq!(first, Point::new(LO, HI));
    assert_eq!(moved, Point::new(LO + 5, HI - 5));
}

#[test]
fn corner_moves_left_and_up() {
    // Bottom right: both would leave the plot.
    let (first, moved) = pair((10.0, 0.0), (0.0, 10.0), 5);
    assert_eq!(first, Point::new(HI, HI));
    assert_eq!(moved, Point::new(HI - 5, HI - 5));
}

#[test]
fn move_that_stays_inside_is_unchanged() {
    // Top left moves right and down, up to the last pixel of the plot.
    for distance in [1, 5, (HI - LO) as u32] {
        // The point spanning the bounds comes first: at the largest distance
        // the moved point lands on it.
        let data = [(10.0, 0.0), (0.0, 10.0), (0.0, 10.0)];
        let fb = draw(&data, distance, margins(MARGIN), false);
        let (first, moved) = (fb.only(COLORS[1]), fb.only(COLORS[2]));
        assert!(!fb.outside);
        assert_eq!(first, Point::new(LO, LO));
        let d = distance as i32;
        assert_eq!(moved, Point::new(LO + d, LO + d), "{distance}");
    }
}

#[test]
fn distance_larger_than_the_plot_clamps_to_the_far_edge() {
    // Neither direction fits, on either axis. The point spanning the bounds
    // collides as well and is clamped to the same place.
    for distance in [
        (HI - LO) as u32 + 1,
        1000,
        i32::MAX as u32,
        i32::MAX as u32 + 1,
        u32::MAX,
    ] {
        let fb = draw(
            &[(0.0, 10.0), (10.0, 0.0)],
            distance,
            margins(MARGIN),
            false,
        );
        assert!(!fb.outside, "{distance}");
        assert_eq!(fb.only(COLORS[0]), Point::new(LO, LO), "{distance}");
        assert_eq!(fb.only(COLORS[1]), Point::new(HI, HI), "{distance}");
    }
}

#[test]
fn connection_lines_run_to_the_moved_markers() {
    for distance in [5, u32::MAX] {
        let data = [(10.0, 0.0), (10.0, 0.0), (0.0, 10.0)];
        let fb = draw(&data, distance, margins(MARGIN), true);
        assert!(!fb.outside);
        let markers = [COLORS[0], COLORS[1], COLORS[2]].map(|c| {
            // A later marker on the same place hides an earlier one.
            fb.px.contains(&c).then(|| fb.only(c))
        });
        let first = markers[0].unwrap_or(Point::new(HI, HI));
        let second = markers[1].unwrap_or(markers[2].unwrap());
        let third = markers[2].unwrap();

        let mut expected = Fb::new();
        for (from, to) in [(first, second), (second, third)] {
            Line::new(from, to)
                .into_styled(PrimitiveStyle::with_stroke(LINE, 1))
                .draw(&mut expected)
                .unwrap();
        }
        for (i, (got, want)) in fb.px.iter().zip(expected.px.iter()).enumerate() {
            let (x, y) = (i % N, i / N);
            if COLORS.contains(got) {
                continue;
            }
            assert_eq!(*got == LINE, *want == LINE, "{distance}: ({x}, {y})");
        }
    }
}

#[test]
fn tiny_and_empty_plot_areas_do_not_panic() {
    // Plot areas of 2x2, 1x1 and nothing.
    for margin in [31, 32, 40, u32::MAX / 2] {
        let area =
            margins(margin).apply_to(Rectangle::new(Point::zero(), Size::new(N as u32, N as u32)));
        for distance in [0, 1, 5, u32::MAX] {
            let data = [(0.0, 0.0), (0.0, 0.0), (10.0, 10.0), (10.0, 10.0)];
            let fb = draw(&data, distance, margins(margin), true);
            for (i, c) in fb.px.iter().enumerate() {
                if *c == Rgb565::BLACK {
                    continue;
                }
                let at = Point::new((i % N) as i32, (i / N) as i32);
                let inside = if area.size.width > 0 && area.size.height > 0 {
                    area.contains(at)
                } else {
                    at == area.top_left
                };
                assert!(inside, "margin {margin}, distance {distance}: {at:?}");
            }
            assert!(!fb.outside, "margin {margin}, distance {distance}");
        }
    }
}
