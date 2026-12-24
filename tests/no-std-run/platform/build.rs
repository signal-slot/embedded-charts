//! Passes the linker script of the target to the linker.
use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rustc-link-search={}", out.display());
    match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "arm" => {
            // cortex-m-rt's link.x includes memory.x.
            fs::copy("mps2.x", out.join("memory.x")).unwrap();
            println!("cargo:rustc-link-arg-bins=-Tlink.x");
        }
        "riscv32" => {
            fs::copy("virt.ld", out.join("virt.ld")).unwrap();
            println!("cargo:rustc-link-arg-bins=-Tvirt.ld");
        }
        _ => {}
    }
    // check.sh sets a new id for every run and compares it with the image's.
    println!("cargo:rerun-if-env-changed=PLATFORM_BUILD_ID");
    println!("cargo:rerun-if-changed=mps2.x");
    println!("cargo:rerun-if-changed=virt.ld");
    println!("cargo:rerun-if-changed=build.rs");
}
