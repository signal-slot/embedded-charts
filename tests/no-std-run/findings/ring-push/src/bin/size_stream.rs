//! Firmware whose size matters only; see `ring_push::size::stream`.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image {
    use embedded_charts::data::PointRingBuffer;

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let mut ring = PointRingBuffer::new();
        loop {
            ring_push::size::stream(&mut ring);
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
    eprintln!("build it for thumbv6m-none-eabi");
}
