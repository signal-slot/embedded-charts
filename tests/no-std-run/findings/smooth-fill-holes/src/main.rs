//! Writes one line per picture, on the host and as an image for QEMU
//! mps2-an385; on the host also how often the fill reads the line.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod target {
    use core::{fmt::Write, ptr::addr_of_mut};

    use cortex_m_semihosting::{debug, hio};
    use smooth_fill_holes::{pictures, Frame, Series};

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
        exit(hio::hstdout().is_ok_and(|mut out| pictures(&mut series, frame, &mut out).is_ok()))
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

/// Counters that check.sh makes the area fill of its host copies of the library
/// call. In any other build nothing calls them and they stay 0.
#[cfg(not(target_os = "none"))]
mod count {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    static RUNS: AtomicU32 = AtomicU32::new(0);
    static POINTS: AtomicU32 = AtomicU32::new(0);

    /// The fill started to read the line.
    #[no_mangle]
    pub extern "Rust" fn smooth_fill_holes_run() {
        RUNS.fetch_add(1, Relaxed);
    }

    /// The fill read a point of the line.
    #[no_mangle]
    pub extern "Rust" fn smooth_fill_holes_point() {
        POINTS.fetch_add(1, Relaxed);
    }

    /// Both counts since the last call.
    pub fn take() -> (u32, u32) {
        (RUNS.swap(0, Relaxed), POINTS.swap(0, Relaxed))
    }
}

#[cfg(not(target_os = "none"))]
fn main() -> std::fmt::Result {
    use smooth_fill_holes::{draw, load, pictures, Frame, Series, DATA, KINDS};

    let mut series = Series::new();
    let mut frame = Frame::new();
    let mut out = String::new();
    pictures(&mut series, &mut frame, &mut out)?;
    print!("{out}");
    count::take();
    for (kind_name, kind) in KINDS {
        for (data_name, points) in DATA {
            load(points, &mut series);
            draw(kind, true, &series, &mut frame);
            let (runs, points) = count::take();
            println!("reads {kind_name}/{data_name} runs={runs} points={points}");
        }
    }
    Ok(())
}
