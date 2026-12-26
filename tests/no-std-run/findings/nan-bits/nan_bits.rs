//! NaN sign bit of the moving average and the aggregation mean, host against
//! thumbv6m-none-eabi. Finding: ../nan-bits.md. Not a Cargo target.
//!
//! How to run, from the repository root (bash; BACKEND is `floating-point` or
//! `libm-math`). The scratch crate is built below $TMPDIR:
//!
//! ```sh
//! ROOT=$PWD; W=$(mktemp -d "${TMPDIR:?}/nan-bits.XXXXXX"); mkdir -p "$W/src"
//! cp tests/no-std-run/findings/nan-bits/nan_bits.rs "$W/src/main.rs"
//! cp hardware/qemu-an505/build.rs "$W/"
//! # QEMU mps2-an385: code at 0, data at 0x20000000
//! printf 'MEMORY\n{\n FLASH : ORIGIN = 0x00000000, LENGTH = 512K\n RAM : ORIGIN = 0x20000000, LENGTH = 512K\n}\n' >"$W/memory.x"
//! cat >"$W/Cargo.toml" <<END
//! [package]
//! name = "nan-bits"
//! version = "0.0.0"
//! edition = "2021"
//! [dependencies]
//! embedded-charts = { path = "$ROOT", default-features = false }
//! [target.'cfg(target_os = "none")'.dependencies]
//! cortex-m = { version = "0.7", features = ["critical-section-single-core"] }
//! cortex-m-rt = "0.7"
//! cortex-m-semihosting = "0.5"
//! [features]
//! floating-point = ["embedded-charts/floating-point"]
//! libm-math = ["embedded-charts/libm-math"]
//! [workspace]
//! [profile.release]
//! panic = "abort"
//! END
//! cd "$W"
//! for BACKEND in floating-point libm-math; do
//!   # host (no `std` feature of the library; only this program uses std)
//!   timeout 60 cargo run -q --release --features $BACKEND </dev/null
//!   RUSTFLAGS='-C link-arg=-Tlink.x' cargo build -q --release \
//!     --features $BACKEND --target thumbv6m-none-eabi
//!   timeout 60 qemu-system-arm -machine mps2-an385 -nographic \
//!     -semihosting-config enable=on,target=native \
//!     -kernel target/thumbv6m-none-eabi/release/nan-bits </dev/null
//! done
//! ```
//!
//! mps2-an385 is a Cortex-M3; it runs this Cortex-M0 (ARMv6-M) code.
#![cfg_attr(target_os = "none", no_std, no_main)]

use core::fmt::Write;
use core::hint::black_box;
use embedded_charts::data::aggregation::{AggregationConfig, AggregationStrategy, DataAggregation};
use embedded_charts::data::{Point2D, PointRingBuffer, StaticDataSeries};

fn report(out: &mut impl Write) -> core::fmt::Result {
    // black_box: a constant-folded `inf + -inf` would give 7fc00000 on the
    // host too and hide the difference.
    let inf = black_box(f32::INFINITY);
    let points = [Point2D::new(0.0, inf), Point2D::new(1.0, -inf)];

    // src/data/ring_buffer.rs, RingBuffer::moving_average
    let mut ring: PointRingBuffer<4> = PointRingBuffer::new();
    for p in points {
        ring.push_point(p).unwrap();
    }
    let avg = ring.moving_average(2).unwrap();
    writeln!(
        out,
        "moving_average y={} bits={:08x}",
        avg.y,
        avg.y.to_bits()
    )?;

    // src/data/aggregation.rs, calculate_group_stats
    let mut series: StaticDataSeries<Point2D, 4> = StaticDataSeries::new();
    for p in points {
        series.push(p).unwrap();
    }
    let mean = series.calculate_group_stats(&points).unwrap().mean_y;
    writeln!(
        out,
        "group_stats mean_y={} bits={:08x}",
        mean,
        mean.to_bits()
    )?;

    // The same value through AggregationStrategy::Mean
    let one_group = |strategy| {
        AggregationConfig::new()
            .with_strategy(strategy)
            .with_target_points(1)
            .with_preserve_endpoints(false)
    };
    let out_mean: StaticDataSeries<Point2D, 4> = series
        .aggregate(&one_group(AggregationStrategy::Mean))
        .unwrap();
    let y = out_mean.iter().next().unwrap().y;
    writeln!(out, "aggregate(Mean) y={} bits={:08x}", y, y.to_bits())?;

    // Visible effect: Median orders by `total_cmp`, where the sign of a NaN
    // decides whether it sorts first or last.
    for (name, nan) in [("computed average", avg.y), ("f32::NAN", f32::NAN)] {
        let mut s: StaticDataSeries<Point2D, 4> = StaticDataSeries::new();
        for (x, y) in [(0.0, nan), (1.0, 1.0), (2.0, 2.0)] {
            s.push(Point2D::new(x, y)).unwrap();
        }
        let m: StaticDataSeries<Point2D, 4> = s
            .aggregate(&one_group(AggregationStrategy::Median))
            .unwrap();
        let y = m.iter().next().unwrap().y;
        writeln!(out, "median of [{name}, 1, 2] y={y}")?;
    }
    Ok(())
}

#[cfg(not(target_os = "none"))]
fn main() {
    let mut s = String::new();
    report(&mut s).unwrap();
    print!("{s}");
}

#[cfg(target_os = "none")]
mod target {
    use cortex_m_semihosting::{debug, hio};

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let ok = hio::hstdout()
            .ok()
            .is_some_and(|mut out| super::report(&mut out).is_ok());
        debug::exit(if ok {
            debug::EXIT_SUCCESS
        } else {
            debug::EXIT_FAILURE
        });
        loop {}
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        debug::exit(debug::EXIT_FAILURE);
        loop {}
    }
}
