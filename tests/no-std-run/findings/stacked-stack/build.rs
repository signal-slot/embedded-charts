//! Passes the linker script for the chosen RAM size to the image. None of them is
//! called memory.x here: the linker would take it from this directory first.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for script in ["memory-16k.x", "memory-24k.x", "memory-256k.x"] {
        println!("cargo:rerun-if-changed={script}");
    }
    if env::var("TARGET").unwrap() != "thumbv6m-none-eabi" {
        return;
    }
    let script = if env::var_os("CARGO_FEATURE_IMAGE_256K").is_some() {
        "memory-256k.x"
    } else if env::var_os("CARGO_FEATURE_IMAGE_24K").is_some() {
        "memory-24k.x"
    } else {
        "memory-16k.x"
    };
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::copy(script, out.join("memory.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
}
