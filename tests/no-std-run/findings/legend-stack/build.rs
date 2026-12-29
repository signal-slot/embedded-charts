//! Puts the memory map of the target's QEMU machine where cortex-m-rt's link.x
//! finds it, and links with link.x.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=memory");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("none") {
        let machine = match env::var("TARGET").as_deref() {
            Ok("thumbv6m-none-eabi") => "mps2-an385",
            Ok("thumbv8m.main-none-eabi") => "mps2-an505",
            other => panic!("no memory map for the target {other:?}"),
        };
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        fs::copy(format!("memory/{machine}.x"), out.join("memory.x")).unwrap();
        println!("cargo:rustc-link-search={}", out.display());
        println!("cargo:rustc-link-arg-bins=-Tlink.x");
    }
}
