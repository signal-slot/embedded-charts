//! Gives the emulated image its memory layout. Host builds need nothing.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("arm") {
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        fs::copy("memory.x", out.join("memory.x")).unwrap();
        println!("cargo:rustc-link-search={}", out.display());
        // Here and not in .cargo/config.toml, which depends on the directory
        // cargo is started from.
        println!("cargo:rustc-link-arg-bins=-Tlink.x");
    }
}
