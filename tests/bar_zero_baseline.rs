//! Bars start at the value zero, so the length of a bar is proportional to its
//! value: positive bars grow up (or right), negative ones down (or left), all
//! from one common line.
#![cfg(feature = "bar")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        BarChart, BarOrientation, BarWidth,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const ORIENTATIONS: [BarOrientation; 2] = [BarOrientation::Vertical, BarOrientation::Horizontal];
const LENGTHS: [u32; 6] = [120, 97, 64, 33, 7, 2];
const BAR: u32 = 10;
const SPACING: u32 = 2;
const MARGIN: u32 = 4;

/// Records every rectangle filled; without a background or a border a bar is
/// exactly one.
#[derive(Default)]
struct Fills(Vec<Rectangle>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(400, 400)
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
        self.0.push(*area);
        Ok(())
    }
}

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for (i, &y) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, y)).unwrap();
    }
    data
}

fn config() -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: Margins::all(MARGIN),
        ..ChartConfig::default()
    }
}

/// The plot area is `length` pixels along the value axis and wide enough for
/// every bar across it.
fn plot(o: BarOrientation, length: u32) -> Rectangle {
    let size = match o {
        BarOrientation::Vertical => Size::new(200, length),
        BarOrientation::Horizontal => Size::new(length, 200),
    };
    Rectangle::new(Point::new(15, 27), size)
}

/// A bar: its slot, and the pixels it covers along the value axis as
/// `start..end`, counted from the low end (bottom or left) of the plot area.
type Bar = (usize, i32, i32);

fn to_bars(o: BarOrientation, plot: Rectangle, fills: &Fills) -> Vec<Bar> {
    fills
        .0
        .iter()
        .map(|r| {
            let (x, y) = (r.top_left.x, r.top_left.y);
            let (w, h) = (r.size.width as i32, r.size.height as i32);
            let bottom = plot.top_left.y + plot.size.height as i32;
            let (across, thickness, start, end) = match o {
                BarOrientation::Vertical => (x - plot.top_left.x, w, bottom - y - h, bottom - y),
                BarOrientation::Horizontal => (
                    y - plot.top_left.y,
                    h,
                    x - plot.top_left.x,
                    x - plot.top_left.x + w,
                ),
            };
            assert_eq!(thickness, BAR as i32);
            (across as usize / (BAR + SPACING) as usize, start, end)
        })
        .collect()
}

fn bars(o: BarOrientation, length: u32, values: &[f32]) -> Vec<Bar> {
    let chart: BarChart<Rgb565> = BarChart::builder()
        .orientation(o)
        .bar_width(BarWidth::Fixed(BAR))
        .spacing(SPACING)
        .build()
        .unwrap();
    let plot = plot(o, length);
    let mut fills = Fills::default();
    chart
        .draw(
            &series(values),
            &config(),
            plot.offset(MARGIN as i32),
            &mut fills,
        )
        .unwrap();
    let bars = to_bars(o, plot, &fills);
    for bar in &bars {
        assert!(
            0 <= bar.1 && bar.1 < bar.2 && bar.2 <= length as i32,
            "{bar:?} is empty or leaves the plot, {o:?} {length} {values:?}"
        );
    }
    bars
}

/// `(start, end)` of every bar, all of which must have been drawn.
fn spans(o: BarOrientation, length: u32, values: &[f32]) -> Vec<(i32, i32)> {
    let bars = bars(o, length, values);
    let slots: Vec<usize> = bars.iter().map(|b| b.0).collect();
    assert_eq!(slots, (0..values.len()).collect::<Vec<_>>());
    bars.iter().map(|b| (b.1, b.2)).collect()
}

#[test]
fn positive_bars_have_lengths_proportional_to_their_values() {
    let values = [30.0, 50.0, 20.0, 60.0, 40.0];
    for o in ORIENTATIONS {
        assert_eq!(
            spans(o, 120, &values),
            [(0, 60), (0, 100), (0, 40), (0, 120), (0, 80)],
            "{o:?}"
        );
        for length in LENGTHS {
            for ((start, end), value) in spans(o, length, &values).into_iter().zip(values) {
                let exact = value / 60.0 * length as f32;
                assert_eq!(start, 0);
                assert!(
                    (end as f32 - exact).abs() <= 1.0,
                    "{o:?} {length}: {value} is {end} long, not {exact}"
                );
            }
        }
    }
}

#[test]
fn mixed_signs_grow_in_opposite_directions_from_one_line() {
    let values = [30.0, -10.0, 60.0, -30.0, 15.0];
    for o in ORIENTATIONS {
        assert_eq!(
            spans(o, 90, &values),
            [(30, 60), (20, 30), (30, 90), (0, 30), (30, 45)],
            "{o:?}"
        );
        for length in LENGTHS {
            let spans = spans(o, length, &values);
            let zero = spans[0].0;
            for ((start, end), value) in spans.into_iter().zip(values) {
                assert_eq!(if value > 0.0 { start } else { end }, zero);
                let exact = value.abs() / 90.0 * length as f32;
                assert!(
                    ((end - start) as f32 - exact).abs() <= 1.0,
                    "{o:?} {length}: {value} is {start}..{end}, not {exact} long"
                );
            }
        }
    }
}

#[test]
fn negative_bars_hang_from_the_far_end() {
    for o in ORIENTATIONS {
        assert_eq!(
            spans(o, 120, &[-30.0, -50.0, -20.0, -60.0, -40.0]),
            [(60, 120), (20, 120), (80, 120), (0, 120), (40, 120)],
            "{o:?}"
        );
    }
}

#[test]
fn equal_values_fill_the_plot() {
    for o in ORIENTATIONS {
        for length in LENGTHS {
            let full = (0, length as i32);
            assert_eq!(spans(o, length, &[7.0; 3]), [full; 3], "{o:?}");
            assert_eq!(spans(o, length, &[-7.0; 3]), [full; 3], "{o:?}");
            assert_eq!(spans(o, length, &[7.0]), [full], "{o:?}");
        }
    }
}

#[test]
fn zero_is_one_pixel_at_the_baseline_inside_the_plot() {
    for o in ORIENTATIONS {
        for zero in [0.0, -0.0] {
            assert_eq!(spans(o, 60, &[zero, 5.0])[0], (0, 1), "{o:?}");
            assert_eq!(spans(o, 60, &[zero, 5.0, -5.0])[0], (30, 31), "{o:?}");
            assert_eq!(spans(o, 60, &[zero, -5.0])[0], (59, 60), "{o:?}");
            assert_eq!(spans(o, 60, &[zero; 3]), [(0, 1); 3], "{o:?}");
        }
    }
}

#[test]
fn values_too_small_for_a_pixel_stay_visible_on_their_side() {
    for o in ORIENTATIONS {
        assert_eq!(spans(o, 60, &[-0.001, 100.0]), [(0, 1), (1, 60)], "{o:?}");
        assert_eq!(spans(o, 60, &[0.001, -100.0]), [(59, 60), (0, 59)], "{o:?}");
        // One pixel cannot show two directions; `bars` checks that both bars
        // are drawn in it.
        assert_eq!(spans(o, 1, &[5.0, -5.0]), [(0, 1); 2], "{o:?}");
    }
}

#[test]
fn values_that_are_not_finite_are_skipped_and_do_not_change_the_others() {
    for o in ORIENTATIONS {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for values in [[bad, 30.0, 60.0, -30.0], [bad, 30.0, 60.0, 15.0]] {
                let without: Vec<Bar> = bars(o, 90, &values[1..])
                    .into_iter()
                    .map(|(slot, start, end)| (slot + 1, start, end))
                    .collect();
                assert_eq!(bars(o, 90, &values), without, "{o:?} {values:?}");
            }
        }
        assert_eq!(bars(o, 90, &[f32::INFINITY, f32::NEG_INFINITY]), []);
    }
}

#[test]
fn huge_and_tiny_values_keep_their_proportions() {
    for o in ORIENTATIONS {
        assert_eq!(
            spans(o, 80, &[f32::MAX, f32::MIN, f32::MAX / 2.0]),
            [(40, 80), (0, 40), (40, 60)],
            "{o:?}"
        );
        let tiny = f32::MIN_POSITIVE / 1024.0;
        assert_eq!(
            spans(o, 80, &[tiny, -tiny, tiny / 2.0]),
            [(40, 80), (0, 40), (40, 60)],
            "{o:?}"
        );
    }
}

#[cfg(feature = "animations")]
#[test]
fn animated_bar_chart_draws_the_same_bars() {
    use embedded_charts::{
        animation::Progress,
        chart::{traits::AnimatedChart, AnimatedBarChart},
    };

    let values = [30.0, -10.0, 0.0, 60.0, -30.0];
    for o in ORIENTATIONS {
        let chart: AnimatedBarChart<Rgb565> = AnimatedBarChart::builder()
            .orientation(o)
            .bar_width(BarWidth::Fixed(BAR))
            .spacing(SPACING)
            .build()
            .unwrap();
        let plot = plot(o, 90);
        let viewport = plot.offset(MARGIN as i32);
        let expected = [
            (0, 30, 60),
            (1, 20, 30),
            (2, 30, 31),
            (3, 30, 90),
            (4, 0, 30),
        ];

        let mut fills = Fills::default();
        chart
            .draw(&series(&values), &config(), viewport, &mut fills)
            .unwrap();
        assert_eq!(to_bars(o, plot, &fills), expected, "draw, {o:?}");

        let mut fills = Fills::default();
        chart
            .draw_animated(
                &series(&values),
                &config(),
                viewport,
                &mut fills,
                Progress::from(128u8),
            )
            .unwrap();
        assert_eq!(to_bars(o, plot, &fills), expected, "draw_animated, {o:?}");
    }
}
