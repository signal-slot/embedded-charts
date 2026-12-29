//! Linker script of the emulated image.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=build.rs");
    // Read by src/image.rs, for `check.sh --self-test` only.
    println!("cargo:rerun-if-env-changed=INTERRUPTS_FAULT");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("none") {
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        fs::copy("memory.x", out.join("memory.x")).unwrap();
        println!("cargo:rustc-link-search={}", out.display());
        // Here and not in .cargo/config.toml, which cargo reads only when it
        // is started inside this directory.
        println!("cargo:rustc-link-arg-bins=-Tlink.x");
    }
}
