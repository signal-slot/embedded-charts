//! Linker script of the emulated image, and the build faults of the self-test.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=SOAK_FAULT");
    let image = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("none");
    // `check.sh --self-test` only: a build that fails for one of the two sides.
    let fault = env::var("SOAK_FAULT").unwrap_or_default();
    if fault == if image { "build-target" } else { "build-host" } {
        panic!("injected by the self-test");
    }
    if image {
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        fs::copy("memory.x", out.join("memory.x")).unwrap();
        println!("cargo:rustc-link-search={}", out.display());
        // Here and not in .cargo/config.toml, which cargo reads only when it
        // is started inside this directory.
        println!("cargo:rustc-link-arg-bins=-Tlink.x");
    }
}
