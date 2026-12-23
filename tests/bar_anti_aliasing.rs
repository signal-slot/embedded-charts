//! Bars are axis-aligned integer rectangles, so with the `anti-aliasing`
//! feature on they must stay crisp: every pixel is a bar, border or
//! background color, never a blend, and each bar is an exact rectangle.
#![cfg(all(feature = "anti-aliasing", feature = "bar"))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        BarChart, BarOrientation, BarWidth,
    },
    data::{point::Point2D, series::StaticDataSeries},
    style::{BorderStyle, LineStyle},
};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb888, prelude::*, primitives::Rectangle,
};

const BG: Rgb888 = Rgb888::new(250, 250, 250);
const RED: Rgb888 = Rgb888::new(220, 20, 20);
const GREEN: Rgb888 = Rgb888::new(20, 200, 20);
const BORDER: Rgb888 = Rgb888::new(0, 0, 0);
const W: u32 = 64;
const H: u32 = 64;

fn render(orientation: BarOrientation, border: bool) -> MockDisplay<Rgb888> {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for &(x, y) in &[(0.0, 10.0), (1.0, 20.0)] {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let mut builder = BarChart::builder()
        .orientation(orientation)
        .bar_width(BarWidth::Fixed(12))
        .spacing(6)
        .colors(&[RED, GREEN]);
    if border {
        builder = builder.with_border(BorderStyle::new(LineStyle::solid(BORDER).width(1)));
    }
    let chart = builder.build().unwrap();
    let config: ChartConfig<Rgb888> = ChartConfig {
        background_color: Some(BG),
        // The plot area `check` expects. `draw` uses these margins, not the
        // chart's stored ones.
        margins: Margins::all(10),
        show_grid: false,
        ..ChartConfig::default()
    };

    let mut display = MockDisplay::<Rgb888>::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    chart
        .draw(
            &data,
            &config,
            Rectangle::new(Point::zero(), Size::new(W, H)),
            &mut display,
        )
        .unwrap();
    display
}

fn pixels(d: &MockDisplay<Rgb888>, color: Rgb888) -> Vec<Point> {
    let mut v = Vec::new();
    for y in 0..H as i32 {
        for x in 0..W as i32 {
            if d.get_pixel(Point::new(x, y)) == Some(color) {
                v.push(Point::new(x, y));
            }
        }
    }
    v
}

fn bbox(p: &[Point]) -> (Point, Point) {
    let minx = p.iter().map(|q| q.x).min().unwrap();
    let maxx = p.iter().map(|q| q.x).max().unwrap();
    let miny = p.iter().map(|q| q.y).min().unwrap();
    let maxy = p.iter().map(|q| q.y).max().unwrap();
    (Point::new(minx, miny), Point::new(maxx, maxy))
}

fn check(orientation: BarOrientation, border: bool) {
    let d = render(orientation, border);
    // Every pixel of the display is one of the exact colors: no blends.
    let counted: usize = [BG, RED, GREEN, BORDER]
        .iter()
        .map(|&c| pixels(&d, c).len())
        .sum();
    assert_eq!(counted, (W * H) as usize, "blended pixel found");
    if !border {
        assert!(pixels(&d, BORDER).is_empty());
    }

    // The tall bar (GREEN) is an exact, solid rectangle.
    let fill = pixels(&d, GREEN);
    let (lo, hi) = bbox(&fill);
    let area = ((hi.x - lo.x + 1) * (hi.y - lo.y + 1)) as usize;
    assert_eq!(fill.len(), area, "fill is not a full rectangle");

    // Outer edge of the bar including its 1px border.
    let grow = i32::from(border);
    let (olo, ohi) = (lo - Point::new(grow, grow), hi + Point::new(grow, grow));
    // Bar thickness is 12px, and it sits on the plot-area baseline
    // (10px margin: row 53 for vertical, column 10 for horizontal).
    match orientation {
        BarOrientation::Vertical => {
            assert_eq!(ohi.x - olo.x + 1, 12, "bar width");
            assert_eq!((olo.x, ohi.y), (28, 53));
        }
        BarOrientation::Horizontal => {
            assert_eq!(ohi.y - olo.y + 1, 12, "bar height");
            assert_eq!((olo.x, olo.y), (10, 28));
        }
    }
    if border {
        // The border is exactly the one-pixel ring around the fill.
        let ring = pixels(&d, BORDER)
            .into_iter()
            .filter(|q| q.x >= olo.x && q.x <= ohi.x && q.y >= olo.y && q.y <= ohi.y)
            .count();
        let outer = ((ohi.x - olo.x + 1) * (ohi.y - olo.y + 1)) as usize;
        assert_eq!(ring, outer - area, "border is not a crisp 1px ring");
    }
}

#[test]
fn vertical_bars_stay_crisp() {
    check(BarOrientation::Vertical, false);
}

#[test]
fn vertical_bars_with_border_stay_crisp() {
    check(BarOrientation::Vertical, true);
}

#[test]
fn horizontal_bars_stay_crisp() {
    check(BarOrientation::Horizontal, false);
}

#[test]
fn horizontal_bars_with_border_stay_crisp() {
    check(BarOrientation::Horizontal, true);
}
