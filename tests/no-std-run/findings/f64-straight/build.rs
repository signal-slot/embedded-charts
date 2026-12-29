//! Linker script of the images; nothing to do for the host program.
use std::{env, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=link.x");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("none") {
        let script = Path::new(&env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("link.x");
        println!("cargo:rustc-link-arg-bins=-T{}", script.display());
    }
}
