//! One binary for both sides: on bare metal the image for QEMU's mps2-an505
//! (Cortex-M33, output through semihosting), elsewhere the host program. Both
//! print `READY`, one `CMD` line per command of [`COMMANDS`], one `PIC` line
//! per picture and `END pictures=<n>`.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

use chart_bench::{write_banner, write_dec, FrameBuffer, Sink, FRDM_MCXA153};
use qemu_an505_shield_check::{report, Buffers, Panel, Picture, COMMANDS};

/// Draws and reports every picture. `before` runs ahead of a picture's report
/// and returns false to leave the line out; only the self-test's faults use it.
fn run<S: Sink>(
    buffers: &mut Buffers,
    out: &mut S,
    mut before: impl FnMut(&[u8], &mut Panel<'_>) -> bool,
) {
    write_banner(FRDM_MCXA153.board, out);
    // check.sh compares these with the lines of `hardware/qemu-an505`.
    for cmd in COMMANDS {
        out.write(b"CMD ");
        out.write(cmd);
        out.write(b"\n");
    }
    let mut fb = FrameBuffer::new();
    let mut lines = 0u32;
    for picture in Picture::all() {
        let mut panel = Panel::new(buffers);
        let ok = picture.draw(&mut fb, &mut panel);
        if before(picture.name().as_bytes(), &mut panel) {
            report(&picture, ok, &fb, &mut panel, out);
            lines += 1;
        }
    }
    out.write(b"END pictures=");
    write_dec(out, u64::from(lines));
    out.write(b"\n");
}

#[cfg(not(target_os = "none"))]
fn main() {
    struct Out;
    impl Sink for Out {
        fn write(&mut self, bytes: &[u8]) {
            use std::io::Write;
            std::io::stdout().write_all(bytes).expect("stdout");
        }
    }
    let mut buffers = Box::new(Buffers::new());
    run(&mut buffers, &mut Out, |_, _| true);
}

#[cfg(target_os = "none")]
mod image {
    use super::{run, Buffers, Panel, Sink};
    use cortex_m_rt::entry;
    use cortex_m_semihosting::{debug, hio};
    use embedded_graphics::{
        draw_target::DrawTarget, geometry::Point, pixelcolor::Rgb565, pixelcolor::RgbColor, Pixel,
    };

    /// Semihosting stdout.
    struct Out(hio::HostStream);

    impl Sink for Out {
        fn write(&mut self, bytes: &[u8]) {
            if self.0.write_all(bytes).is_err() {
                exit(debug::EXIT_FAILURE);
            }
        }
    }

    fn exit(status: debug::ExitStatus) -> ! {
        debug::exit(status);
        loop {
            core::hint::spin_loop();
        }
    }

    /// The faults of `check.sh --selftest`; none without a `fault-*` feature.
    fn fault(name: &[u8], panel: &mut Panel<'_>) -> bool {
        if cfg!(feature = "fault-checksum") && name == b"line32" {
            let _ = panel.draw_iter([Pixel(Point::new(0, 239), Rgb565::RED)]);
        }
        if cfg!(feature = "fault-panic") && name == b"bar6" {
            panic!("fault-panic");
        }
        if cfg!(feature = "fault-hang") && name == b"bar6" {
            loop {
                core::hint::spin_loop();
            }
        }
        !(cfg!(feature = "fault-missing") && name == b"pie5r28")
    }

    // Too large for the stack, and the machine has the RAM (memory.x).
    static mut BUFFERS: Buffers = Buffers::new();

    #[entry]
    fn main() -> ! {
        let Ok(stdout) = hio::hstdout() else {
            exit(debug::EXIT_FAILURE);
        };
        // SAFETY: `main` runs once and is the only user of `BUFFERS`.
        let buffers = unsafe { &mut *core::ptr::addr_of_mut!(BUFFERS) };
        run(buffers, &mut Out(stdout), fault);
        exit(debug::EXIT_SUCCESS);
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        if let Ok(mut err) = hio::hstderr() {
            let _ = err.write_all(b"PANIC\n");
        }
        exit(debug::EXIT_FAILURE);
    }
}
