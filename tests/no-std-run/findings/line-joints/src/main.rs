//! Writes one line per picture, on the host and as an image for QEMU
//! mps2-an385; on the host also the number of pixels open at the corners.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod target {
    use core::{fmt::Write, ptr::addr_of_mut};

    use cortex_m_semihosting::{debug, hio};
    use line_joints::{pictures, Frame, Series};

    static mut FRAME: Frame = Frame::new();

    fn exit(success: bool) -> ! {
        debug::exit(if success {
            debug::EXIT_SUCCESS
        } else {
            debug::EXIT_FAILURE
        });
        loop {
            cortex_m::asm::nop();
        }
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let mut series = Series::new();
        // SAFETY: `main` runs once, and nothing else uses the frame.
        let frame = unsafe { &mut *addr_of_mut!(FRAME) };
        exit(
            hio::hstdout().is_ok_and(|mut out| {
                pictures(&mut series, frame, &mut out, |_, _, _, _| "").is_ok()
            }),
        )
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        if let Ok(mut out) = hio::hstdout() {
            let _ = writeln!(out, "{info}");
        }
        exit(false)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        exit(false)
    }
}

/// Pixels that show the background although they lie in the wedge of a joint,
/// more than a pixel inside the straight edge between its outer corners. The
/// same rule as in the regression tests, in `f64`.
#[cfg(not(target_os = "none"))]
fn open_pixels(points: &line_joints::Points, width: u32, frame: &line_joints::Frame) -> usize {
    use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
    use line_joints::{MARGIN, SIDE};

    let place = |(x, y): (f32, f32)| {
        (
            f64::from(MARGIN) + f64::from(x),
            f64::from(SIDE - 1 - MARGIN) - f64::from(y),
        )
    };
    let unit = |a: (f64, f64), b: (f64, f64)| {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        (x / x.hypot(y), y / x.hypot(y))
    };
    let mut open = 0;
    for joint in points.windows(3) {
        let (a, at, b) = (place(joint[0]), place(joint[1]), place(joint[2]));
        let (d1, d2) = (unit(a, at), unit(at, b));
        let side = (d1.0 * d2.1 - d1.1 * d2.0).signum();
        // Direction of the middle of the wedge, and how far its edge is.
        let (x, y) = (side * (d1.1 + d2.1), -side * (d1.0 + d2.0));
        let middle = (x / x.hypot(y), y / x.hypot(y));
        let depth = f64::from(width) / 2.0 * side * (d1.1 * middle.0 - d1.0 * middle.1);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let q = (f64::from(x) - at.0, f64::from(y) - at.1);
                let out = q.0 * middle.0 + q.1 * middle.1;
                let in_wedge = q.0 * d1.0 + q.1 * d1.1 >= 0.0
                    && q.0 * d2.0 + q.1 * d2.1 <= 0.0
                    && out > 0.0
                    && depth - out > 1.0;
                open += usize::from(in_wedge && frame.at(x, y) == Rgb565::BLACK);
            }
        }
    }
    open
}

#[cfg(not(target_os = "none"))]
fn main() -> std::fmt::Result {
    use line_joints::{pictures, Frame, Kind, Series};

    let mut out = String::new();
    pictures(
        &mut Series::new(),
        &mut Frame::new(),
        &mut out,
        |kind, points, width, frame| match kind {
            // A curve does not turn at the data points, and a dashed line is
            // open in its gaps.
            Kind::SmoothedLine | Kind::Curve | Kind::ScatterDashed => " open=-".to_string(),
            _ => format!(" open={}", open_pixels(points, width, frame)),
        },
    )?;
    print!("{out}");
    Ok(())
}
