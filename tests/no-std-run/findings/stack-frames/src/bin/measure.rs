//! Prints the checksum, the peak stack and the instructions of every operation.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

use core::ptr::addr_of_mut;
use stack_frames::{frame::Frame, ops, platform, print_backend};

static mut FRAME: Frame = Frame::new();

#[cfg_attr(all(target_arch = "arm", target_os = "none"), cortex_m_rt::entry)]
#[cfg_attr(all(target_arch = "riscv32", target_os = "none"), riscv_rt::entry)]
fn main() -> ! {
    platform::run(|out| {
        // SAFETY: `main` runs once, and nothing else uses the frame.
        let frame = unsafe { &mut *addr_of_mut!(FRAME) };
        print_backend(out)?;
        platform::self_check(out)?;
        ops::run(out, frame)
    })
}
