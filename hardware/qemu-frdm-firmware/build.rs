use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::copy("memory.x", out.join("memory.x")).unwrap();
    // cortex-m-rt's "device" feature includes device.x for weak interrupt
    // handler aliases; the one-entry table in main.rs needs none.
    fs::write(out.join("device.x"), "").unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    // The linker script goes here, not into .cargo/config.toml rustflags:
    // cargo 1.88.0 does not pass the [target.*] rustflags of this crate's
    // config to rustc, which silently links an empty ELF (exit 0).
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=build.rs");
}
