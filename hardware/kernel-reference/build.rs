//! Writes the kernel code of both firmwares to `OUT_DIR`, so nothing is
//! copied by hand. Stops the build if a text marker is missing.

#[path = "src/extract.rs"]
mod extract;

use std::{env, fs, path::Path};

fn read(file: &str) -> String {
    println!("cargo:rerun-if-changed={file}");
    fs::read_to_string(file)
        .unwrap_or_else(|e| fail(&format!("kernel-reference: cannot read {file}: {e}")))
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1);
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/extract.rs");
    let out = env::var("OUT_DIR").expect("OUT_DIR is set by cargo");
    let out = Path::new(&out);

    let source = read(extract::FRDM_FILE);
    let frdm = extract::frdm(&source).unwrap_or_else(|e| fail(&e));
    fs::write(out.join("frdm.rs"), frdm).expect("write frdm.rs");

    let m5 = extract::m5(&read(extract::M5_FILE)).unwrap_or_else(|e| fail(&e));
    fs::write(out.join("switches.rs"), m5).expect("write switches.rs");
}
