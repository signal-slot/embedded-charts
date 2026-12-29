//! What every image shares: a one-bit frame buffer, a vector table and the
//! start code. The images are linked to look at their size and symbols, never
//! run, so nothing is printed.
#![cfg_attr(target_os = "none", no_std)]

#[cfg(target_os = "none")]
pub mod image;

/// Makes `$draw`, a `fn(&mut Frame) -> bool`, the program of an image.
#[macro_export]
macro_rules! image {
    ($draw:path) => {
        #[cfg(target_os = "none")]
        #[no_mangle]
        extern "C" fn start() -> ! {
            $crate::image::show($draw)
        }
        #[cfg(not(target_os = "none"))]
        fn main() {}
    };
}
