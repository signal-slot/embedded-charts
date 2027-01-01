//! Copies the counting code out of the firmware's main.rs, so that the
//! reproduction runs the real code. `FIRMWARE_MAIN_RS` names another main.rs
//! (check.sh: a copy of the commit, with or without the interrupt enable).
use std::{env, fs, path::PathBuf};

/// The text from `start` to the first `end` after it, both included.
/// `start` must occur exactly once.
fn take<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
    assert_eq!(
        src.matches(start).count(),
        1,
        "not once in main.rs: {start}"
    );
    let from = src.find(start).unwrap();
    let len = src[from..]
        .find(end)
        .unwrap_or_else(|| panic!("no end of: {start}"));
    &src[from..from + len + end.len()]
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::copy("memory.x", out.join("memory.x")).unwrap();
    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=build.rs");

    let path = env::var("FIRMWARE_MAIN_RS")
        .unwrap_or_else(|_| "../../frdm-mcxa153/src/main.rs".to_string());
    println!("cargo:rerun-if-env-changed=FIRMWARE_MAIN_RS");
    println!("cargo:rerun-if-changed={path}");
    let src = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));

    let mut code = String::new();
    for (start, end) in [
        ("const RELOAD: u32", ";\n"),
        ("static WRAPS: AtomicU32", ";\n"),
        ("static DWT_CLOCK: AtomicBool", ";\n"),
        ("#[exception]\nfn SysTick() {", "\n}\n"),
        ("fn now() -> u32 {", "\n}\n"),
        ("fn since(t0: u32) -> u32 {", "\n}\n"),
    ] {
        code += take(&src, start, end);
    }
    // The part of the firmware's `main` that starts the clock.
    code += "fn start_clock(mut cp: cortex_m::Peripherals) {\n";
    code += take(&src, "    cp.DCB.enable_trace();\n", "\n    }\n");
    code += "}\n";
    fs::write(out.join("clock.rs"), code).unwrap();
}
