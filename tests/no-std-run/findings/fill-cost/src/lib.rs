//! Charts that show what the area fill of `LineChart` costs, and that a patch
//! for it changes no picture. See README.md. No allocator, no `std`.
#![no_std]

pub mod cases;
mod frame;

use core::fmt::{self, Write};

pub use frame::Frame;

use embedded_charts::math::{Math, Number};

/// Writes which number type and which provider the library uses.
pub fn backend(out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "backend number={} provider={}",
        core::any::type_name::<Number>(),
        core::any::type_name_of_val(&Math::backend())
    )
}

/// Counters that check.sh makes its host copies of the library call. In any
/// other build nothing calls them and they stay 0.
#[cfg(not(target_os = "none"))]
pub mod calls {
    use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

    static CURVE: AtomicU32 = AtomicU32::new(0);
    static PLACED: AtomicU32 = AtomicU32::new(0);

    /// `InterpolationIter::next` was called.
    #[no_mangle]
    pub extern "Rust" fn fill_cost_curve() {
        CURVE.fetch_add(1, Relaxed);
    }

    /// `LineView::transform_point` was called: one point of the line was read.
    #[no_mangle]
    pub extern "Rust" fn fill_cost_placed() {
        PLACED.fetch_add(1, Relaxed);
    }

    /// Both counts of `f`: curve iterator calls, points read.
    pub fn count(f: impl FnOnce()) -> (u32, u32) {
        CURVE.store(0, Relaxed);
        PLACED.store(0, Relaxed);
        f();
        (CURVE.load(Relaxed), PLACED.load(Relaxed))
    }
}

/// Output and exit of an image, over semihosting.
#[cfg(target_os = "none")]
pub mod image {
    use core::fmt::{self, Write};

    use cortex_m_semihosting::{debug, hio};

    /// Collects the text: a semihosting call for every fragment is slow.
    pub struct Out {
        text: [u8; 1024],
        used: usize,
    }

    impl Out {
        pub const fn new() -> Self {
            Self {
                text: [0; 1024],
                used: 0,
            }
        }

        pub fn flush(&mut self) -> fmt::Result {
            let mut out = hio::hstdout().map_err(|_| fmt::Error)?;
            out.write_all(&self.text[..self.used])
                .map_err(|_| fmt::Error)?;
            self.used = 0;
            Ok(())
        }
    }

    impl Default for Out {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Write for Out {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            for part in s.as_bytes().chunks(self.text.len()) {
                if self.used + part.len() > self.text.len() {
                    self.flush()?;
                }
                self.text[self.used..self.used + part.len()].copy_from_slice(part);
                self.used += part.len();
            }
            Ok(())
        }
    }

    pub fn exit(success: bool) -> ! {
        debug::exit(if success {
            debug::EXIT_SUCCESS
        } else {
            debug::EXIT_FAILURE
        });
        loop {
            cortex_m::asm::nop();
        }
    }

    pub fn panicked(info: &core::panic::PanicInfo) -> ! {
        let mut out = Out::new();
        let _ = writeln!(out, "{info}");
        let _ = out.flush();
        exit(false)
    }
}
