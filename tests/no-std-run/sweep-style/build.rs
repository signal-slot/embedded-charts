//! Writes the `memory.x` of the emulated machine into OUT_DIR and passes the
//! linker scripts. A host build needs neither.
use std::{env, fs, path::PathBuf};

/// QEMU mps2-an385: 4 MiB of SSRAM at 0 (vector table) and 4 MiB at 0x20000000.
const MPS2_AN385: &str = "MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  RAM   : ORIGIN = 0x20000000, LENGTH = 4M
}
";

/// QEMU riscv32 virt: DRAM at 0x80000000, where `-bios none` starts.
const RISCV_VIRT: &str = "MEMORY
{
  FLASH : ORIGIN = 0x80000000, LENGTH = 4M
  RAM   : ORIGIN = 0x80400000, LENGTH = 4M
}
REGION_ALIAS(\"REGION_TEXT\", FLASH);
REGION_ALIAS(\"REGION_RODATA\", FLASH);
REGION_ALIAS(\"REGION_DATA\", RAM);
REGION_ALIAS(\"REGION_BSS\", RAM);
REGION_ALIAS(\"REGION_HEAP\", RAM);
REGION_ALIAS(\"REGION_STACK\", RAM);
";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "none" {
        return;
    }
    let text = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "riscv32" => {
            // riscv-rt does not include memory.x itself: pass it before link.x.
            println!("cargo:rustc-link-arg-bins=-Tmemory.x");
            RISCV_VIRT
        }
        _ => MPS2_AN385,
    };
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("memory.x"), text).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
}
