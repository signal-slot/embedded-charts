//! The soak run as a program: on the host it prints the reference lines, on
//! `thumbv6m-none-eabi` it is the image for QEMU's mps2-an385.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod image;

#[cfg(not(target_os = "none"))]
fn main() {
    struct Host;
    impl soak::Probe for Host {
        fn line(&mut self, _: soak::Line, text: core::fmt::Arguments) {
            println!("{text}");
        }
    }
    soak::run(&mut Box::new(soak::Storage::new()), &mut Host);
}
