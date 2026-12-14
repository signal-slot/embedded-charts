//! Writes the `memory.x` that matches the target into OUT_DIR.
//!
//! cortex-m-rt wants plain `MEMORY` regions; riscv-rt additionally wants the
//! `REGION_ALIAS` lines. Flash is 512K so later binaries fit.
use std::{env, fs, path::PathBuf};

const ARM: &str = "MEMORY
{
  FLASH : ORIGIN = 0x08000000, LENGTH = 512K
  RAM   : ORIGIN = 0x20000000, LENGTH = 64K
}
";

const RISCV: &str = "MEMORY
{
  FLASH : ORIGIN = 0x20000000, LENGTH = 512K
  RAM   : ORIGIN = 0x80000000, LENGTH = 64K
}
REGION_ALIAS(\"REGION_TEXT\", FLASH);
REGION_ALIAS(\"REGION_RODATA\", FLASH);
REGION_ALIAS(\"REGION_DATA\", RAM);
REGION_ALIAS(\"REGION_BSS\", RAM);
REGION_ALIAS(\"REGION_HEAP\", RAM);
REGION_ALIAS(\"REGION_STACK\", RAM);
";

fn main() {
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let text = if arch == "riscv32" { RISCV } else { ARM };
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("memory.x"), text).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rerun-if-changed=build.rs");
}
