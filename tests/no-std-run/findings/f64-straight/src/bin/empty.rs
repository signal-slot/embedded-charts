//! Nothing: what every image has.
#![cfg_attr(target_os = "none", no_std, no_main)]
f64_straight::image!(image::draw);

#[cfg(target_os = "none")]
mod image {
    pub fn draw(_: &mut f64_straight::image::Frame) -> bool {
        true
    }
}
