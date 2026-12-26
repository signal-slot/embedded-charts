//! Runs the checks: a host program, and an image for QEMU mps2-an385.
//!
//! The host program takes `WxH` sizes, or none for the whole ladder, and
//! `--only <chart>`. The image checks 320x240.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image {
    use core::fmt::{self, Write};

    use cortex_m_semihosting::{debug, hio};
    use display_size::canvas::{buffer_len, NO_CALL};
    use display_size::{checks::CHECKS, Call, Canvas, Scratch, BACKEND, CALLS};

    const W: u32 = 320;
    const H: u32 = 240;

    static mut PIXELS: [u16; buffer_len(W, H)] = [0; buffer_len(W, H)];
    static mut RECORD: [Call; CALLS] = [NO_CALL; CALLS];
    static mut STACK: [u32; 8192] = [0; 8192];

    struct Out;

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            let mut out = hio::hstdout().map_err(|_| fmt::Error)?;
            out.write_all(s.as_bytes()).map_err(|_| fmt::Error)
        }
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        // SAFETY: `main` runs once and nothing else refers to the statics.
        let (pixels, record, stack) = unsafe {
            (
                &mut *core::ptr::addr_of_mut!(PIXELS),
                &mut *core::ptr::addr_of_mut!(RECORD),
                &mut *core::ptr::addr_of_mut!(STACK),
            )
        };
        let mut canvas = Canvas::new(pixels, record, W, H);
        let mut scratch = Scratch { stack };
        let mut ok = writeln!(Out, "BEGIN backend={BACKEND}").is_ok();
        for (chart, check) in CHECKS {
            let report = check(&mut canvas, &mut scratch);
            ok &= report.write(&mut Out, chart, (W, H)).is_ok();
        }
        ok &= writeln!(Out, "END count={}", CHECKS.len()).is_ok();
        exit(ok)
    }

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

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        let _ = writeln!(Out, "PANIC {info}");
        exit(false)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        exit(false)
    }
}

/// The ladder of display sizes.
#[cfg(not(target_os = "none"))]
const SIZES: [(u32, u32); 11] = [
    (128, 64),
    (320, 240),
    (480, 320),
    (800, 480),
    (1024, 1024),
    (1280, 1280),
    (1600, 1600),
    (2048, 2048),
    (2560, 2560),
    (3200, 3200),
    (4096, 4096),
];

#[cfg(not(target_os = "none"))]
fn main() {
    use display_size::canvas::{buffer_len, NO_CALL};
    use display_size::{checks::CHECKS, Canvas, Scratch, BACKEND, CALLS};

    let mut sizes = Vec::new();
    let mut only = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--only" {
            only = Some(args.next().expect("--only needs a chart"));
            continue;
        }
        let (w, h) = arg.split_once('x').expect("a size is WxH");
        sizes.push((w.parse().expect("width"), h.parse().expect("height")));
    }
    if sizes.is_empty() {
        sizes = SIZES.to_vec();
    }
    let checks: Vec<_> = CHECKS
        .iter()
        .filter(|(chart, _)| only.as_deref().is_none_or(|o| o == *chart))
        .collect();
    assert!(!checks.is_empty(), "no such chart");

    println!("BEGIN backend={BACKEND}");
    for &(w, h) in &sizes {
        let mut pixels = vec![0u16; buffer_len(w, h)];
        let mut record = Box::new([NO_CALL; CALLS]);
        let mut stack = vec![0u32; 1 << 22];
        let mut canvas = Canvas::new(&mut pixels, &mut record, w, h);
        let mut scratch = Scratch { stack: &mut stack };
        for (chart, check) in &checks {
            let report = check(&mut canvas, &mut scratch);
            let mut line = String::new();
            report
                .write(&mut line, chart, (w, h))
                .expect("writing to a String");
            print!("{line}");
        }
    }
    println!("END count={}", sizes.len() * checks.len());
}
