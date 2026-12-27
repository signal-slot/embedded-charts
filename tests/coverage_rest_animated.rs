//! `extract_animated_data` and `create_transition_animator` of the animated
//! charts.
//!
//! The extracted data is the chart's data. The animator shows the first state
//! at progress 0, the second at 100 and, with linear easing, the midpoint at
//! 50. As `Interpolatable` documents, series are paired by index, only the
//! shorter length is kept at every progress, and the result has no label.

#![cfg(all(
    feature = "animations",
    any(
        feature = "line",
        feature = "bar",
        feature = "stacked-bars",
        feature = "stacked-lines"
    )
))]

use embedded_charts::animation::EasingFunction;
use embedded_charts::chart::traits::AnimatedChart;
use embedded_charts::data::{point::Point2D, series::StaticDataSeries, DataSeries};

type Series = StaticDataSeries<Point2D, 256>;

fn series(label: &str, points: &[(f32, f32)]) -> Series {
    let mut series = Series::with_label(label);
    for &(x, y) in points {
        series.push(Point2D::new(x, y)).unwrap();
    }
    series
}

fn points(series: &Series) -> Vec<(f32, f32)> {
    series.iter().map(|p| (p.x, p.y)).collect()
}

const FROM: [(f32, f32); 3] = [(0.0, 10.0), (1.0, -20.0), (2.0, 30.0)];
const TO: [(f32, f32); 3] = [(4.0, 50.0), (5.0, 20.0), (6.0, 30.0)];
const HALF: [(f32, f32); 3] = [(2.0, 30.0), (3.0, 0.0), (4.0, 30.0)];

/// A chart whose animated data is one series.
fn check_series_chart<C>(chart: &C)
where
    C: AnimatedChart<embedded_graphics::pixelcolor::Rgb565, Data = Series, AnimatedData = Series>,
{
    let from = chart.extract_animated_data(&series("from", &FROM)).unwrap();
    let to = chart.extract_animated_data(&series("to", &TO)).unwrap();
    assert_eq!(points(&from), FROM);
    assert_eq!(points(&to), TO);
    assert_eq!(from.label(), Some("from"));

    let animator =
        chart.create_transition_animator(from.clone(), to.clone(), EasingFunction::Linear);
    for (progress, expected) in [(0, FROM), (50, HALF), (100, TO)] {
        let value = animator.value_at(progress).unwrap();
        assert_eq!(points(&value), expected, "progress {progress}");
        assert_eq!(value.label(), None, "progress {progress}");
    }

    // The easing function is the one given: ease-in reaches a quarter of the
    // way at half the time.
    let eased = chart.create_transition_animator(from.clone(), to, EasingFunction::EaseIn);
    assert_eq!(eased.easing(), EasingFunction::EaseIn);
    assert_eq!(
        points(&eased.value_at(50).unwrap()),
        [(1.0, 20.0), (2.0, -10.0), (3.0, 30.0)]
    );

    // Different lengths: the shorter one, whichever side it is on.
    let short = series("short", &TO[..2]);
    for (a, b, ends) in [(&from, &short, (FROM, TO)), (&short, &from, (TO, FROM))] {
        let animator =
            chart.create_transition_animator(a.clone(), b.clone(), EasingFunction::Linear);
        for (progress, expected) in [(0, &ends.0), (50, &HALF), (100, &ends.1)] {
            let value = animator.value_at(progress).unwrap();
            assert_eq!(points(&value), expected[..2], "progress {progress}");
        }
    }

    // Without points: nothing to animate, on either side or both.
    let empty = chart.extract_animated_data(&Series::new()).unwrap();
    assert!(empty.is_empty());
    for (a, b) in [(&empty, &from), (&from, &empty), (&empty, &empty)] {
        let animator =
            chart.create_transition_animator(a.clone(), b.clone(), EasingFunction::Linear);
        for progress in [0, 50, 100] {
            assert!(animator.value_at(progress).unwrap().is_empty());
        }
    }
}

#[cfg(feature = "line")]
#[test]
fn animated_line_chart() {
    use embedded_charts::chart::AnimatedLineChart;
    check_series_chart(&AnimatedLineChart::new());
}

#[cfg(feature = "bar")]
#[test]
fn animated_bar_chart() {
    use embedded_charts::chart::AnimatedBarChart;
    check_series_chart(&AnimatedBarChart::new());
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked {
    use super::*;
    use embedded_charts::chart::{AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData};
    use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

    type Stack = StackedData<Point2D, 256>;

    const LAYERS: [(&str, Rgb565); 2] = [("low", Rgb565::RED), ("high", Rgb565::GREEN)];

    /// A stack of the given layers, named and coloured as in [`LAYERS`].
    fn stack(layers: &[&[(f32, f32)]]) -> Stack {
        let mut stack = Stack::new();
        for (points, (label, color)) in layers.iter().zip(LAYERS) {
            stack
                .add_layer(series("series", points), label, color)
                .unwrap();
        }
        stack
    }

    /// The points of every layer; also checks each layer's name and colour.
    fn layers(stack: &Stack) -> Vec<Vec<(f32, f32)>> {
        (0..stack.layer_count())
            .map(|i| {
                assert_eq!(stack.label(i), Some(LAYERS[i].0));
                assert_eq!(stack.color(i), Some(LAYERS[i].1));
                points(stack.layer(i).unwrap())
            })
            .collect()
    }

    fn check_stacked_chart<C>(chart: &C)
    where
        C: AnimatedChart<Rgb565, Data = Stack, AnimatedData = Stack>,
    {
        let from = chart.extract_animated_data(&stack(&[&FROM, &TO])).unwrap();
        let to = chart.extract_animated_data(&stack(&[&TO, &FROM])).unwrap();
        assert_eq!(layers(&from), [FROM, TO]);
        assert_eq!(layers(&to), [TO, FROM]);

        let animator = chart.create_transition_animator(from.clone(), to, EasingFunction::Linear);
        for (progress, expected) in [(0, [FROM, TO]), (50, [HALF, HALF]), (100, [TO, FROM])] {
            let value = animator.value_at(progress).unwrap();
            assert_eq!(layers(&value), expected, "progress {progress}");
        }

        // Fewer layers, and a shorter series in the layer that is left.
        let less = stack(&[&TO[..2]]);
        for (a, b, ends) in [(&from, &less, (FROM, TO)), (&less, &from, (TO, FROM))] {
            let animator =
                chart.create_transition_animator(a.clone(), b.clone(), EasingFunction::Linear);
            for (progress, expected) in [(0, &ends.0), (50, &HALF), (100, &ends.1)] {
                let value = animator.value_at(progress).unwrap();
                assert_eq!(layers(&value), [&expected[..2]], "progress {progress}");
            }
        }

        // Layers without points stay, empty.
        let bare = chart.extract_animated_data(&stack(&[&[], &[]])).unwrap();
        assert_eq!(layers(&bare), [[(0.0, 0.0); 0]; 2]);
        let animator = chart.create_transition_animator(bare, from.clone(), EasingFunction::Linear);
        for progress in [0, 50, 100] {
            let value = animator.value_at(progress).unwrap();
            assert_eq!(layers(&value), [[(0.0, 0.0); 0]; 2]);
        }

        // Without layers.
        let none = chart.extract_animated_data(&Stack::new()).unwrap();
        assert_eq!(none.layer_count(), 0);
        let animator = chart.create_transition_animator(from, none, EasingFunction::Linear);
        for progress in [0, 50, 100] {
            assert_eq!(animator.value_at(progress).unwrap().layer_count(), 0);
        }
    }

    #[test]
    fn animated_stacked_bar_chart() {
        check_stacked_chart(&AnimatedStackedBarChart::<Rgb565>::new());
    }

    #[test]
    fn animated_stacked_line_chart() {
        check_stacked_chart(&AnimatedStackedLineChart::<Rgb565>::new());
    }
}
