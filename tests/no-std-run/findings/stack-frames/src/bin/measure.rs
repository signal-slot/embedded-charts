//! Prints the checksum, the peak stack and the instructions of every operation.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

use stack_frames::{ops, platform, print_backend};

#[cfg_attr(all(target_arch = "arm", target_os = "none"), cortex_m_rt::entry)]
#[cfg_attr(all(target_arch = "riscv32", target_os = "none"), riscv_rt::entry)]
fn main() -> ! {
    platform::run(|out| {
        print_backend(out)?;
        platform::self_check(out)?;
        ops::run(out)
    })
}
