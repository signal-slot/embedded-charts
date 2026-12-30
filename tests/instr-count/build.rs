use std::{env, fs, path::PathBuf};

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    // ARMv6-M code runs on mps2-an385, whose memory map and clock differ.
    println!("cargo:rustc-check-cfg=cfg(armv6m)");
    let memory = if env::var("TARGET").unwrap() == "thumbv6m-none-eabi" {
        println!("cargo:rustc-cfg=armv6m");
        "memory-an385.x"
    } else {
        "memory-an505.x"
    };
    // No file of the crate itself may be called memory.x: the linker runs in
    // the crate directory and would take it before the one in OUT_DIR.
    fs::copy(memory, out.join("memory.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    // cortex-m-rt's linker script (it includes memory.x). Not passed from
    // .cargo/config.toml: cargo before 1.100 silently ignores a quoted target
    // table whose name contains a dot, and the image is then linked empty.
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
    println!("cargo:rerun-if-changed=memory-an505.x");
    println!("cargo:rerun-if-changed=memory-an385.x");
}
