//! `BarChart` and `AnimatedBarChart` lay their bars out with the margins of the
//! config passed to `draw`, not with those of the config stored in the chart.
#![cfg(feature = "bar")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        BarChart, BarOrientation, BarWidth,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::ChartError,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const ORIENTATIONS: [BarOrientation; 2] = [BarOrientation::Vertical, BarOrientation::Horizontal];
const WIDTHS: [BarWidth; 3] = [
    BarWidth::Fixed(10),
    BarWidth::Percentage(0.5),
    BarWidth::Auto,
];

/// Records every non-empty rectangle filled; without a background or a border a
/// bar is exactly one.
#[derive(Default)]
struct Fills(Vec<Rectangle>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(200, 200)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        panic!("bars without a border are drawn with fill_solid only");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        if area.size.width > 0 && area.size.height > 0 {
            self.0.push(*area);
        }
        Ok(())
    }
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::new(5, 7), Size::new(100, 80))
}

/// Draw area `(17, 11)`, 82 x 68 inside [`viewport`].
fn passed() -> Margins {
    Margins::new(4, 6, 8, 12)
}

fn config(margins: Margins) -> ChartConfig<Rgb565> {
    ChartConfig {
        margins,
        ..ChartConfig::default()
    }
}

/// Values 0, 1, 2: bars of 1 pixel, half and all of the draw area.
fn data() -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for i in 0..3 {
        data.push(Point2D::new(i as f32, i as f32)).unwrap();
    }
    data
}

fn chart(o: BarOrientation, w: BarWidth, stored: Margins) -> BarChart<Rgb565> {
    let mut chart: BarChart<Rgb565> = BarChart::builder()
        .orientation(o)
        .bar_width(w)
        .spacing(2)
        .build()
        .unwrap();
    chart.set_config(config(stored));
    chart
}

fn bars(o: BarOrientation, w: BarWidth, stored: Margins, passed: Margins) -> Vec<Rectangle> {
    let mut fills = Fills::default();
    chart(o, w, stored)
        .draw(&data(), &config(passed), viewport(), &mut fills)
        .unwrap();
    fills.0
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

#[test]
fn bars_fill_the_draw_area_of_the_passed_margins() {
    let fixed = BarWidth::Fixed(10);
    assert_eq!(
        bars(BarOrientation::Vertical, fixed, Margins::all(10), passed()),
        [
            rect(17, 78, 10, 1),
            rect(29, 45, 10, 34),
            rect(41, 11, 10, 68)
        ]
    );
    assert_eq!(
        bars(
            BarOrientation::Horizontal,
            fixed,
            Margins::all(10),
            passed()
        ),
        [
            rect(17, 11, 1, 10),
            rect(17, 23, 41, 10),
            rect(17, 35, 82, 10)
        ]
    );
}

#[test]
fn stored_margins_make_no_difference() {
    for o in ORIENTATIONS {
        for w in WIDTHS {
            for margins in [passed(), Margins::all(0), Margins::all(10)] {
                let agreeing = bars(o, w, margins, margins);
                assert_eq!(agreeing.len(), 3, "{o:?} {w:?} {margins:?}");
                for stored in [
                    Margins::all(0),
                    Margins::all(10),
                    Margins::new(1, 30, 2, 40),
                ] {
                    assert_eq!(
                        bars(o, w, stored, margins),
                        agreeing,
                        "{o:?} {w:?}, stored {stored:?}, passed {margins:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn passed_margins_that_leave_no_draw_area_draw_no_bar() {
    for o in ORIENTATIONS {
        for w in WIDTHS {
            assert_eq!(
                bars(o, w, Margins::all(0), Margins::all(50)),
                [],
                "{o:?} {w:?}"
            );
        }
    }
}

#[cfg(feature = "animations")]
#[test]
fn animated_bar_chart_uses_the_passed_margins() {
    use embedded_charts::{
        animation::Progress,
        chart::{traits::AnimatedChart, AnimatedBarChart},
    };

    for o in ORIENTATIONS {
        for w in WIDTHS {
            let mut animated: AnimatedBarChart<Rgb565> = AnimatedBarChart::builder()
                .orientation(o)
                .bar_width(w)
                .spacing(2)
                .build()
                .unwrap();
            animated.set_config(config(Margins::new(1, 30, 2, 40)));
            let expected = bars(o, w, passed(), passed());

            let mut fills = Fills::default();
            animated
                .draw(&data(), &config(passed()), viewport(), &mut fills)
                .unwrap();
            assert_eq!(fills.0, expected, "draw, {o:?} {w:?}");

            let mut fills = Fills::default();
            animated
                .draw_animated(
                    &data(),
                    &config(passed()),
                    viewport(),
                    &mut fills,
                    Progress::from(128u8),
                )
                .unwrap();
            assert_eq!(fills.0, expected, "draw_animated, {o:?} {w:?}");
        }
    }
}

// The limits documented on `BarWidth` and `BarChartStyle::bar_colors`.

#[test]
fn at_most_16_colors_are_kept() {
    let chart: BarChart<Rgb565> = BarChart::builder()
        .colors(&[Rgb565::RED; 20])
        .build()
        .unwrap();
    assert_eq!(chart.style().bar_colors.len(), 16);
}

#[test]
fn an_empty_color_list_fails_only_when_there_is_a_bar_to_draw() {
    let chart: BarChart<Rgb565> = BarChart::builder().colors(&[]).build().unwrap();
    let draw = |data: &StaticDataSeries<Point2D, 256>, margins| {
        chart.draw(data, &config(margins), viewport(), &mut Fills::default())
    };
    assert_eq!(
        draw(&data(), passed()),
        Err(ChartError::InvalidConfiguration)
    );
    assert_eq!(draw(&data(), Margins::all(50)), Ok(()));
}

#[test]
fn fixed_and_auto_bars_past_the_draw_area_are_not_drawn() {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..20 {
        data.push(Point2D::new(i as f32, i as f32)).unwrap();
    }
    // Draw area 40 wide. Fixed: bars 10 wide every 12 pixels. Auto: the slot is
    // 0, so the 1 pixel minimum applies, every 3 pixels: 14 bars start inside.
    let area = Rectangle::new(Point::zero(), Size::new(40, 40));
    for (w, expected) in [
        (BarWidth::Fixed(10), &[10, 10, 10, 4][..]),
        (BarWidth::Auto, &[1; 14][..]),
    ] {
        let mut fills = Fills::default();
        chart(BarOrientation::Vertical, w, Margins::all(0))
            .draw(&data, &config(Margins::all(0)), area, &mut fills)
            .unwrap();
        let widths: Vec<u32> = fills.0.iter().map(|r| r.size.width).collect();
        assert_eq!(widths, expected, "{w:?}");
    }
}
