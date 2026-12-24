//! The two known differences between processors, printed as `INFO` lines.
//! check.sh shows them for host and image and does not compare them.

use core::fmt::{self, Write};
use core::hint::black_box;
use embedded_charts::data::aggregation::{AggregationConfig, AggregationStrategy, DataAggregation};
use embedded_charts::data::bounds::DataBounds;
use embedded_charts::data::ring_buffer::PointRingBuffer;
use embedded_charts::data::{Point2D, StaticDataSeries};

/// Number of `INFO` lines [`write_all`] prints.
pub const COUNT: usize = 2;

pub fn write_all(out: &mut impl Write) -> fmt::Result {
    zero_sign(out)?;
    nan_sign(out)
}

/// `f32::min` and `f32::max` leave the sign of a zero result unspecified:
/// `DataBounds::include` in src/data/ring_buffer.rs and `nice_axis` in
/// src/data/bounds.rs.
fn zero_sign(out: &mut impl Write) -> fmt::Result {
    write!(out, "INFO zero_sign")?;
    for (first, second) in [(0.0, -0.0), (-0.0, 0.0)] {
        let mut ring = PointRingBuffer::<2>::new();
        for v in black_box([first, second]) {
            ring.push_point(Point2D::new(v, v))
                .map_err(|_| fmt::Error)?;
        }
        let b = ring.bounds().ok_or(fmt::Error)?;
        write!(
            out,
            " ring[{first:?},{second:?}]:min={:?},max={:?}",
            b.min_y, b.max_y
        )?;
    }
    let (zero, ten) = black_box((-0.0, 10.0));
    let b = DataBounds::new(zero, ten, -ten, zero).map_err(|_| fmt::Error)?;
    writeln!(out, " nice_bounds:max={:?}", b.nice_bounds().max_y)
}

/// The sign bit of `inf + -inf` in `moving_average` (src/data/ring_buffer.rs),
/// and what `Median` (`total_cmp`, src/data/aggregation.rs) makes of it.
fn nan_sign(out: &mut impl Write) -> fmt::Result {
    let inf = black_box(f32::INFINITY);
    let mut ring = PointRingBuffer::<2>::new();
    for v in [inf, -inf] {
        ring.push_point(Point2D::new(0.0, v))
            .map_err(|_| fmt::Error)?;
    }
    let nan = ring.moving_average(2).ok_or(fmt::Error)?.y;
    let mut data = StaticDataSeries::<Point2D, 4>::new();
    for (x, y) in [(0.0, nan), (1.0, 1.0), (2.0, 2.0)] {
        data.push(Point2D::new(x, y)).map_err(|_| fmt::Error)?;
    }
    let config = AggregationConfig::new()
        .with_strategy(AggregationStrategy::Median)
        .with_target_points(1)
        .with_preserve_endpoints(false);
    let median: StaticDataSeries<Point2D, 4> = data.aggregate(&config).map_err(|_| fmt::Error)?;
    let median = median.iter().next().ok_or(fmt::Error)?.y;
    writeln!(
        out,
        "INFO nan_sign moving_average[inf,-inf]:bits={:08x} median[it,1,2]={median}",
        nan.to_bits()
    )
}
