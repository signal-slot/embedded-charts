//! The host program runs every case. The image runs the 16 KiB example, or what
//! the `image-*` feature says, and also reports its stack.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image {
    use core::fmt::{Arguments, Write};
    use core::ptr::addr_of;

    use cortex_m_rt::{entry, exception, ExceptionFrame};
    use cortex_m_semihosting::{debug, heprintln, hio};
    use stacked_stack::{print_backend, Frame, Platform};

    // From the linker script and cortex-m-rt's link.x; only the addresses mean something.
    extern "C" {
        static _stack_end: u32;
        static _stack_start: u32;
        static __sdata: u32;
        static __euninit: u32;
    }

    const PAINT: u32 = 0xC5C5_C5C5;

    /// Address of the deepest stack word written since the last painting.
    fn deepest() -> u32 {
        let top = addr_of!(_stack_start);
        let mut p = addr_of!(_stack_end);
        // SAFETY: aligned reads inside the STACK region.
        while p < top && unsafe { p.read_volatile() } == PAINT {
            p = p.wrapping_add(1);
        }
        p as u32
    }

    struct Image {
        out: hio::HostStream,
        /// Stack pointer when the current case began.
        begin: u32,
        /// Deepest address of all cases and of the code between them.
        deepest: u32,
    }

    impl Platform for Image {
        #[inline(never)]
        fn paint(&mut self) {
            self.deepest = self.deepest.min(deepest());
            self.begin = cortex_m::register::msp::read();
            // Kept clear of this function's own frame.
            let end = self.begin - 64;
            let mut p = addr_of!(_stack_end).cast_mut();
            while (p as u32) < end {
                // SAFETY: aligned RAM of the STACK region below the stack
                // pointer, which nothing uses; no interrupt is enabled.
                unsafe {
                    p.write_volatile(PAINT);
                    p = p.add(1);
                }
            }
        }

        #[inline(never)]
        fn peak(&mut self) -> Option<u32> {
            Some(self.begin.saturating_sub(deepest()))
        }

        #[inline(never)]
        fn print(&mut self, line: Arguments) {
            if writeln!(self.out, "{line}").is_err() {
                exit(false);
            }
        }
    }

    #[entry]
    fn main() -> ! {
        // cortex-m-rt makes these `&'static mut`.
        static mut FRAME: Frame = Frame::new();
        static mut MEMORY: chosen::Memory = chosen::empty();
        let Ok(out) = hio::hstdout() else { exit(false) };
        let mut image = Image {
            out,
            begin: 0,
            deepest: u32::MAX,
        };
        image.paint();
        // The first painting has nothing before it to look at.
        image.deepest = u32::MAX;
        print_backend(&mut image);
        chosen::cases(&mut image, FRAME, MEMORY);

        let deepest = image.deepest.min(deepest());
        let top = addr_of!(_stack_start) as u32;
        image.print(format_args!(
            "SIZE static={} stack={} stack_free={}",
            addr_of!(__euninit) as u32 - addr_of!(__sdata) as u32,
            top - deepest,
            deepest - addr_of!(_stack_end) as u32
        ));
        exit(true)
    }

    /// The 16 KiB example.
    #[cfg(not(any(feature = "image-24k", feature = "image-256k")))]
    mod chosen {
        use core::mem::MaybeUninit;
        use stacked_stack::example::Series;
        pub use stacked_stack::run_example as cases;

        pub type Memory = [MaybeUninit<Series>; 3];
        pub const fn empty() -> Memory {
            [const { MaybeUninit::uninit() }; 3]
        }
    }

    /// The library's stacked charts, with their data written in place.
    #[cfg(all(feature = "image-24k", not(feature = "image-24k-trap")))]
    mod chosen {
        use core::mem::MaybeUninit;
        use stacked_stack::{measured, run_stacked, Frame, Platform};

        pub type Memory = MaybeUninit<measured::Stack>;
        pub const fn empty() -> Memory {
            MaybeUninit::uninit()
        }

        pub fn cases(image: &mut impl Platform, frame: &mut Frame, memory: &mut Memory) {
            run_stacked(image, frame, measured::init_write(memory));
        }
    }

    /// The initialisation trap.
    #[cfg(feature = "image-24k-trap")]
    mod chosen {
        pub use stacked_stack::run_trap as cases;

        pub type Memory = Option<stacked_stack::measured::Stack>;
        pub const fn empty() -> Memory {
            None
        }
    }

    /// Every case.
    #[cfg(feature = "image-256k")]
    mod chosen {
        pub use stacked_stack::{run_all as cases, Slots as Memory};

        pub const fn empty() -> Memory {
            Memory::new()
        }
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

    /// After a stack overflow there is no stack for this handler either: the
    /// processor locks up.
    #[exception]
    unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
        heprintln!("HARDFAULT pc={:#010x}", frame.pc());
        exit(false)
    }
}

#[cfg(not(target_os = "none"))]
struct Host;

#[cfg(not(target_os = "none"))]
impl stacked_stack::Platform for Host {
    fn paint(&mut self) {}

    fn peak(&mut self) -> Option<u32> {
        None
    }

    fn print(&mut self, line: core::fmt::Arguments) {
        println!("{line}");
    }
}

#[cfg(not(target_os = "none"))]
fn main() {
    let mut frame = stacked_stack::Frame::new();
    let mut slots = Box::new(stacked_stack::Slots::new());
    stacked_stack::print_backend(&mut Host);
    stacked_stack::run_all(&mut Host, &mut frame, &mut slots);
}
