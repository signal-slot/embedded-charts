//! Passes the linker script of the emulated machine.
use std::{env, fs, path::PathBuf};

fn main() {
    // QEMU's mps2-an386 has the memory map of mps2-an385 (hw/arm/mps2.c), so
    // the script of ../sweep-charts serves both.
    let memory = "../sweep-charts/memory/mps2-an385.x";
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={memory}");
    if env::var("TARGET").unwrap() != "thumbv7em-none-eabihf" {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::copy(memory, out.join("memory.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
}
