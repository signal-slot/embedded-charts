//! The library's ARM and ESP32 kernels, which it compiles only for their own
//! targets (and in its own tests).

pub use embedded_charts::platform::PlatformOptimized;

#[path = "../../../src/platform/arm.rs"]
pub mod arm;
#[path = "../../../src/platform/esp32.rs"]
pub mod esp32;
