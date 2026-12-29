//! Writes the `memory.x` of QEMU's mps2-an385 and passes the linker script. A
//! host build needs neither.
use std::{env, fs, path::PathBuf};

/// 4 MiB of SSRAM at 0 (vector table) and 4 MiB at 0x20000000.
const MPS2_AN385: &str = "MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  RAM   : ORIGIN = 0x20000000, LENGTH = 4M
}
";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "none" {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("memory.x"), MPS2_AN385).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
}
