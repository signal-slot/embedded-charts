//! Runs [`draw_fail::run`] on the host, or on the emulated processor.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg(target_os = "none")]
mod image;

#[cfg(not(target_os = "none"))]
fn main() {
    struct Stdout;
    impl core::fmt::Write for Stdout {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            print!("{s}");
            Ok(())
        }
    }
    let mut frame = [0; draw_fail::PIXELS];
    draw_fail::run(&mut frame, &mut Stdout).expect("stdout");
}
