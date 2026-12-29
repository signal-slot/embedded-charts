//! Writes one line per picture, on the host and as an image for QEMU
//! mps2-an385; on the host also how often the curve is evaluated.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod target {
    use core::ptr::addr_of_mut;

    use fill_cost::{backend, cases, image, Frame};

    static mut FRAME: Frame = Frame::new();

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let mut out = image::Out::new();
        let mut series = cases::Series::new();
        // SAFETY: `main` runs once, and nothing else uses the frame.
        let frame = unsafe { &mut *addr_of_mut!(FRAME) };
        let done = backend(&mut out)
            .and_then(|()| cases::pictures(&mut series, frame, &mut out))
            .and_then(|()| out.flush());
        image::exit(done.is_ok())
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        image::panicked(info)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        image::exit(false)
    }
}

#[cfg(not(target_os = "none"))]
fn main() -> std::fmt::Result {
    use fill_cost::{backend, calls, cases, Frame};
    use std::fmt::Write;

    let mut out = String::new();
    let mut series = cases::Series::new();
    let mut frame = Frame::new();
    // What the fill alone reads: the chart with it, less the chart without it.
    let mut fill_calls = |series: &cases::Series, look: &cases::Look| {
        let (curve, placed) = calls::count(|| {
            cases::draw(series, look, &mut frame);
        });
        let bare = cases::Look {
            fill: false,
            ..*look
        };
        let (bare_curve, bare_placed) = calls::count(|| {
            cases::draw(series, &bare, &mut frame);
        });
        (curve - bare_curve, placed - bare_placed)
    };
    let command = std::env::args().nth(1).unwrap_or_default();
    match command.as_str() {
        "pictures" => {
            backend(&mut out)?;
            cases::pictures(&mut series, &mut Frame::new(), &mut out)?;
        }
        // One line per picture.
        "calls" => cases::for_each(&mut series, |name, series, look| {
            let (curve, placed) = fill_calls(series, look);
            writeln!(out, "calls {name} curve={curve} points={placed}")
        })?,
        // Three points at x = 0, 1 and 1 + gap, smoothed, 128 pixels wide.
        "gaps" => {
            for gap in 1..=40 {
                cases::load(
                    &[(0.0, 0.0), (1.0, 5.0), (1.0 + gap as f32, 1.0)],
                    &mut series,
                );
                write!(out, "gap {gap}")?;
                for smooth in [8, 16] {
                    let look = cases::Look::filled(128, 64, smooth);
                    write!(out, " {}", fill_calls(&series, &look).0)?;
                }
                writeln!(out)?;
            }
        }
        _ => {
            eprintln!("usage: fill-cost pictures | calls | gaps");
            std::process::exit(2);
        }
    }
    print!("{out}");
    Ok(())
}
