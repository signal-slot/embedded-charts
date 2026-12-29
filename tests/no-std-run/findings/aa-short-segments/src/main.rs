//! Draws all pictures: a host program, and an image for QEMU mps2-an385 that
//! also counts instructions and stack.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image {
    use core::arch::asm;
    use core::fmt::{Arguments, Write};
    use core::ptr::with_exposed_provenance_mut as at;

    use aa_short_segments::{run, Cost, Frame, Platform};
    use cortex_m_semihosting::{debug, heprintln, hio};

    /// Timer 0 of the CMSDK: control, value and reload register. It counts down
    /// at 25 MHz.
    const TIMER: usize = 0x4000_0000;
    const PAINT: u32 = 0xC5C5_C5C5;
    /// Stack that is painted before each picture. The frame is at the other end
    /// of 4 MiB of RAM.
    const PAINTED: usize = 64 * 1024;

    fn start_timer() {
        // SAFETY: registers of the emulated machine, which nothing else uses.
        unsafe {
            at::<u32>(TIMER + 8).write_volatile(u32::MAX);
            at::<u32>(TIMER + 4).write_volatile(u32::MAX);
            at::<u32>(TIMER).write_volatile(1);
        }
    }

    fn timer() -> u32 {
        // SAFETY: as above.
        unsafe { at::<u32>(TIMER + 4).read_volatile() }
    }

    /// Instructions since the timer read `begin`. QEMU runs with `-icount
    /// shift=6`: an instruction takes 64 ns, which is 8/5 of a tick.
    fn instructions_since(begin: u32) -> u32 {
        (u64::from(begin.wrapping_sub(timer())) * 5 / 8) as u32
    }

    struct Image(hio::HostStream);

    impl Platform for Image {
        #[inline(never)]
        fn measure(&mut self, draw: impl FnOnce()) -> Option<Cost> {
            let top = cortex_m::register::msp::read() as usize;
            let mut stack = (top - PAINTED..top).step_by(4);
            // Kept clear of this function's own frame.
            for address in stack.clone().take_while(|&address| address < top - 64) {
                // SAFETY: aligned RAM below the stack pointer, which nothing
                // uses; no interrupt is enabled.
                unsafe { at::<u32>(address).write_volatile(PAINT) }
            }
            let begin = timer();
            draw();
            let instructions = instructions_since(begin);
            // SAFETY: as above.
            let deepest =
                stack.find(|&address| unsafe { at::<u32>(address).read_volatile() } != PAINT);
            Some(Cost {
                instructions,
                stack: (top - deepest.unwrap_or(top)) as u32,
            })
        }

        fn print(&mut self, line: Arguments) {
            if writeln!(self.0, "{line}").is_err() {
                exit(false);
            }
        }
    }

    /// Counts a loop of 200 000 instructions, so that check.sh can see that
    /// instructions are counted right.
    #[inline(never)]
    fn count_loop() -> u32 {
        let begin = timer();
        // SAFETY: only counts a register down.
        unsafe {
            asm!("2:", "subs {n}, #1", "bne 2b", n = inout(reg) 100_000_u32 => _);
        }
        instructions_since(begin)
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        // cortex-m-rt makes it `&'static mut`.
        static mut FRAME: Frame = Frame::new();
        let Ok(out) = hio::hstdout() else { exit(false) };
        let mut image = Image(out);
        start_timer();
        let counted = count_loop();
        image.print(format_args!("COUNTED {counted}"));
        exit(run(&mut image, FRAME))
    }

    fn exit(success: bool) -> ! {
        loop {
            debug::exit(if success {
                debug::EXIT_SUCCESS
            } else {
                debug::EXIT_FAILURE
            });
        }
    }

    #[panic_handler]
    fn panic(info: &core::panic::PanicInfo) -> ! {
        heprintln!("PANIC {}", info);
        exit(false)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(frame: &cortex_m_rt::ExceptionFrame) -> ! {
        heprintln!("HARDFAULT pc={:#010x}", frame.pc());
        exit(false)
    }
}

#[cfg(not(target_os = "none"))]
struct Host;

#[cfg(not(target_os = "none"))]
impl aa_short_segments::Platform for Host {
    fn measure(&mut self, draw: impl FnOnce()) -> Option<aa_short_segments::Cost> {
        draw();
        None
    }

    fn print(&mut self, line: core::fmt::Arguments) {
        println!("{line}");
    }
}

#[cfg(not(target_os = "none"))]
fn main() {
    let good = aa_short_segments::run(&mut Host, &mut aa_short_segments::Frame::new());
    std::process::exit(i32::from(!good));
}
