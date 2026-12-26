//! Cuts the kernel code out of the firmware sources. Used by the build
//! script, and by tests/markers.rs.

/// The FRDM source, as named in messages (relative to this crate).
pub const FRDM_FILE: &str = "../frdm-mcxa153/src/main.rs";
/// The M5Stack source, as named in messages (relative to this crate).
pub const M5_FILE: &str = "../m5stack-core-basic/src/switches.rs";

/// First text of the FRDM part.
pub const FRDM_START: &str = "const SCNS";
/// The comment that ends the FRDM part (not included).
pub const FRDM_END: &str = "/// `1..=1000`, digits only.";
/// The M5Stack import that is redirected to the included esp32.rs.
pub const M5_IMPORT: &str = "use embedded_charts::platform::esp32::ESP32Platform;";

fn missing(file: &str, marker: &str) -> String {
    format!("kernel-reference: text marker \"{marker}\" not found in {file}")
}

/// The part of the FRDM main.rs from [`FRDM_START`] up to [`FRDM_END`].
pub fn frdm(source: &str) -> Result<&str, String> {
    let start = source
        .find(FRDM_START)
        .ok_or_else(|| missing(FRDM_FILE, FRDM_START))?;
    let len = source[start..]
        .find(FRDM_END)
        .ok_or_else(|| missing(FRDM_FILE, FRDM_END))?;
    Ok(&source[start..start + len])
}

/// The whole switches.rs with [`M5_IMPORT`] replaced, and without its inner
/// doc comments, which `include!` does not accept.
pub fn m5(source: &str) -> Result<String, String> {
    if !source.contains(M5_IMPORT) {
        return Err(missing(M5_FILE, M5_IMPORT));
    }
    Ok(source
        .replace(M5_IMPORT, "use crate::platform::esp32::ESP32Platform;")
        .lines()
        .filter(|line| !line.starts_with("//!"))
        .map(|line| format!("{line}\n"))
        .collect())
}
