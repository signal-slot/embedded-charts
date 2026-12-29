//! One use of each changed part, for images whose size is measured.

use core::hint::black_box;

use embedded_charts::data::streaming::UnifiedStreamingBuffer;
use embedded_charts::data::{
    AggregationConfig, AggregationStrategy, DownsamplingConfig, Point2D, StaticDataSeries,
};

fn series() -> StaticDataSeries<Point2D, 64> {
    let mut series = StaticDataSeries::new();
    for _ in 0..64 {
        let _ = series.push(black_box(Point2D::new(1.0, 2.0)));
    }
    series
}

pub fn median() {
    let mut out = StaticDataSeries::<Point2D, 16>::new();
    let config = AggregationConfig::new()
        .with_strategy(AggregationStrategy::Median)
        .with_target_points(black_box(16));
    let _ = black_box(series().aggregate_into(&config, &mut out));
    black_box(out.as_slice());
}

pub fn lttb() {
    let mut out = StaticDataSeries::<Point2D, 16>::new();
    let config = DownsamplingConfig::new().with_max_points(black_box(16));
    let _ = black_box(series().downsample_lttb_into(&config, &mut out));
    black_box(out.as_slice());
}

pub fn stream() {
    let mut buffer = UnifiedStreamingBuffer::<32>::new();
    loop {
        let _ = black_box(buffer.push(black_box(Point2D::new(1.0, 2.0))));
        black_box(buffer.bounds());
        for point in buffer.data() {
            black_box(point);
        }
    }
}

/// The program around one of these functions.
#[macro_export]
macro_rules! image {
    ($use:path) => {
        #[cfg(target_os = "none")]
        mod image {
            #[cortex_m_rt::entry]
            fn main() -> ! {
                loop {
                    $use();
                }
            }

            #[panic_handler]
            fn panic(_: &core::panic::PanicInfo) -> ! {
                loop {
                    cortex_m::asm::nop();
                }
            }
        }

        #[cfg(not(target_os = "none"))]
        fn main() {
            eprintln!("build it for thumbv6m-none-eabi");
        }
    };
}
