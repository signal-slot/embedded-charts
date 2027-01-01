//! Copies the firmware source to the output directory and replaces the register
//! access in the copy's `shield/mcu.rs` (the bodies of `wr` and `rd`) with
//! calls to the recorder. The firmware itself is only read.
use std::{env, fs, path::Path, path::PathBuf};

const FIRMWARE: &str = "../frdm-mcxa153/src";

/// (text in mcu.rs, its replacement). Each text must be there exactly once.
const REPLACED: [(&str, &str); 2] = [
    (
        "unsafe { write_volatile(addr as *mut u32, v) }",
        "rtt_target::recorder::wr(addr, v)",
    ),
    (
        "unsafe { read_volatile(addr as *const u32) }",
        "rtt_target::recorder::rd(addr)",
    ),
];

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());

    let firmware = out.join("firmware");
    if firmware.exists() {
        fs::remove_dir_all(&firmware).unwrap();
    }
    copy(Path::new(FIRMWARE), &firmware);
    let mcu = firmware.join("shield/mcu.rs");
    let mut text = fs::read_to_string(&mcu).unwrap();
    for (old, new) in REPLACED {
        let found = text.matches(old).count();
        assert!(
            found == 1,
            "{FIRMWARE}/shield/mcu.rs: expected `{old}` exactly once, found it {found} times. \
             The register access of the driver has changed: adapt REPLACED in build.rs."
        );
        text = text.replace(old, new);
    }
    // Any other access would go past the recorder.
    for (number, line) in text.lines().enumerate() {
        let code = line.split("//").next().unwrap_or("");
        assert!(
            !code.contains("unsafe"),
            "{FIRMWARE}/shield/mcu.rs:{}: unsafe code outside `wr` and `rd` is not recorded: {}",
            number + 1,
            line.trim()
        );
    }
    fs::write(&mcu, text).unwrap();
    // src/main.rs includes this file; the path is relative to it.
    fs::write(
        out.join("firmware.rs"),
        "#[path = \"firmware/main.rs\"]\nmod firmware;\n",
    )
    .unwrap();

    // As in ../frdm-mcxa153/build.rs.
    fs::copy("memory.x", out.join("memory.x")).unwrap();
    fs::write(out.join("device.x"), "").unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
    println!("cargo:rerun-if-changed={FIRMWARE}");
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=build.rs");
}
