//! The smallest firmware that draws one line chart: only its size matters.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image {
    use core::hint::black_box;

    use large_x_fix::{Along, Painter};

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let mut painter = Painter::new();
        painter.load(Along::X, black_box(100));
        black_box(painter.draw());
        black_box(&painter.frame);
        loop {
            cortex_m::asm::nop();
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
    eprintln!("size: build it for thumbv6m-none-eabi");
}
