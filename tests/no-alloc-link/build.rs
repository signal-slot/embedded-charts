//! Writes the `memory.x` that matches the target into OUT_DIR (for Xtensa the
//! complete `xtensa-link.x` instead).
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

// Xtensa: the whole linker script, at the ESP32's flash and DRAM addresses.
// Each literal pool has to stay in front of its code, hence one input pattern
// list for `.literal` and `.text`. For linking only: nothing sets up a stack or
// .bss, so the images cannot run.
const XTENSA: &str = "ENTRY(main)
MEMORY
{
  IROM : ORIGIN = 0x400D0000, LENGTH = 512K
  DROM : ORIGIN = 0x3F400000, LENGTH = 512K
  DRAM : ORIGIN = 0x3FFB0000, LENGTH = 64K
}
SECTIONS
{
  .text : { *(.literal .literal.* .text .text.*) } > IROM
  .rodata : { *(.rodata .rodata.*) } > DROM
  .data : { *(.data .data.*) } > DRAM AT > DROM
  .bss (NOLOAD) : { *(.bss .bss.* COMMON) } > DRAM
}
";

fn main() {
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let (name, text) = match arch.as_str() {
        "riscv32" => ("memory.x", RISCV),
        "xtensa" => ("xtensa-link.x", XTENSA),
        _ => ("memory.x", ARM),
    };
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join(name), text).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    // The other targets get their linker arguments from .cargo/config.toml
    // (thumbv8m.main-none-eabi: see below).
    // Xtensa (opt-in, check-xtensa.sh) has its entry point in common.rs, so
    // gcc's start files stay out.
    if arch == "xtensa" {
        println!("cargo:rustc-link-arg-bins=-Txtensa-link.x");
        println!("cargo:rustc-link-arg-bins=-nostartfiles");
    }
    // Not in .cargo/config.toml, see there.
    if env::var("TARGET").unwrap() == "thumbv8m.main-none-eabi" {
        println!("cargo:rustc-link-arg-bins=-Tlink.x");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
