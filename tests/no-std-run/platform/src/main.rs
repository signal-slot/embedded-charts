//! Runs the platform code that `embedded_charts::platform::get_platform` picks
//! for this target, and judges it on the target itself. See ../README.md.

#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(not(target_os = "none"))]
compile_error!("this crate is an image for an emulated processor: run check.sh");

#[cfg(feature = "fault-build")]
compile_error!("deliberate fault for selftest.sh");

#[macro_use]
mod rt;
mod draw;
mod math;

use embedded_charts::platform::{self, PlatformOptimized};

/// Id that check.sh gives each build, so that it can refuse an older image.
const BUILD_ID: &str = match option_env!("PLATFORM_BUILD_ID") {
    Some(id) => id,
    None => "none",
};

/// Counts the groups that printed a line.
#[derive(Default)]
pub struct Report {
    pub groups: u32,
}

fn run() {
    #[cfg(not(feature = "fault-platform"))]
    run_on(platform::get_platform());
    #[cfg(feature = "fault-platform")]
    run_on(platform::GenericPlatform);
}

/// `_platform` only fixes `P`: the trait has no methods that take `self`.
fn run_on<P: PlatformOptimized>(_platform: P) {
    let full = core::any::type_name::<P>();
    let name = full.rsplit("::").next().unwrap_or(full);
    line!(
        "build id={BUILD_ID} platform={name} selected={}",
        platform::SELECTED_PLATFORM_NAME
    );
    let mut report = Report::default();
    math::run::<P>(name, &mut report);
    if cfg!(feature = "fault-panic") {
        panic!("deliberate fault for selftest.sh");
    }
    while cfg!(feature = "fault-hang") {
        core::hint::spin_loop();
    }
    draw::run::<P>(name, &mut report);
    if !cfg!(feature = "fault-no-end") {
        line!("end groups={}", report.groups);
    }
}
