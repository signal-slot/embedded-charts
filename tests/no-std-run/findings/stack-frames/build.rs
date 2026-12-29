//! Passes the linker script of the target. Neither is called memory.x here: the
//! linker would take it from this directory first.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=memory-arm.x");
    println!("cargo:rerun-if-changed=memory-riscv.x");
    let script = match env::var("TARGET").unwrap().as_str() {
        "thumbv6m-none-eabi" => "memory-arm.x",
        "riscv32imac-unknown-none-elf" => "memory-riscv.x",
        _ => return,
    };
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::copy(script, out.join("memory.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    // riscv-rt's link.x does not include memory.x; cortex-m-rt's does.
    if script == "memory-riscv.x" {
        println!("cargo:rustc-link-arg-bins=-Tmemory.x");
    }
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
}
