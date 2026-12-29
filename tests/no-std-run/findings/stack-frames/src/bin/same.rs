//! Prints the checksums of results that the patch must not change.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

use stack_frames::{platform, print_backend, same};

#[cfg_attr(all(target_arch = "arm", target_os = "none"), cortex_m_rt::entry)]
#[cfg_attr(all(target_arch = "riscv32", target_os = "none"), riscv_rt::entry)]
fn main() -> ! {
    platform::run(|out| {
        print_backend(out)?;
        same::run(out)
    })
}
