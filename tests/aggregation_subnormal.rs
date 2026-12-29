//! LTTB on values below the normal `f32` range: it must select the same points
//! as for the same data scaled up, which `f32` holds with all its bits.

use embedded_charts::data::{
    aggregation::{DataAggregation, DownsamplingConfig},
    Point2D, StaticDataSeries,
};

/// The x values that LTTB keeps of the points `(i, y[i] * unit)`.
fn selected(y: [f32; 5], unit: f32) -> Vec<f32> {
    let mut series: StaticDataSeries<Point2D, 5> = StaticDataSeries::new();
    for (i, y) in y.iter().enumerate() {
        series.push(Point2D::new(i as f32, y * unit)).unwrap();
    }
    let config = DownsamplingConfig::new()
        .with_max_points(4)
        .with_min_reduction_ratio(1.0);
    let out: StaticDataSeries<Point2D, 4> = series.downsample_lttb(&config).unwrap();
    out.iter().map(|p| p.x).collect()
}

/// y values of a few times 2^-149, the smallest `f32`.
#[test]
fn lttb_selects_the_same_points_for_subnormal_values() {
    let y = [2.0, 1.0, 3.0, 0.0, 0.0];
    assert_eq!(selected(y, f32::from_bits(1)), selected(y, 1.0));
}

/// The average of the next bucket is 2^-126 - 2^-150, which rounds up to the
/// smallest normal number. The x values are large, so that no area is tiny.
#[test]
fn lttb_selects_the_same_points_when_an_average_rounds_to_the_smallest_normal() {
    let y = [0.0, 6_710_883.0, 3_355_446.0, 13_421_769.0, 0.0];
    let width = 2f32.powi(40);
    let selected = |unit: f32| {
        let mut series: StaticDataSeries<Point2D, 5> = StaticDataSeries::new();
        for (i, y) in y.iter().enumerate() {
            series
                .push(Point2D::new(i as f32 * width, y * unit))
                .unwrap();
        }
        let config = DownsamplingConfig::new()
            .with_max_points(4)
            .with_min_reduction_ratio(1.0);
        let out: StaticDataSeries<Point2D, 4> = series.downsample_lttb(&config).unwrap();
        out.iter().map(|p| p.x / width).collect::<Vec<_>>()
    };
    assert_eq!(selected(f32::from_bits(1)), selected(1.0));
}
