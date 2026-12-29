//! The smallest firmware that draws one filled, smoothed line chart: only its
//! size matters.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod target {
    use core::{hint::black_box, ptr::addr_of_mut};

    use fill_cost::{cases, Frame};

    static mut FRAME: Frame = Frame::new();

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let mut series = cases::Series::new();
        cases::load(black_box(&cases::UNEVEN), &mut series);
        // SAFETY: `main` runs once, and nothing else uses the frame.
        let frame = unsafe { &mut *addr_of_mut!(FRAME) };
        black_box(cases::draw(
            &series,
            &cases::Look::filled(128, 64, 8),
            frame,
        ));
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
