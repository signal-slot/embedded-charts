//! Puts memory.x where cortex-m-rt's link.x finds it, links with link.x, and
//! turns scenarios.txt into the array `NAMES` of this backend's scenarios.
use std::{collections::BTreeSet, env, fs, path::PathBuf};

const BACKENDS: [&str; 5] = [
    "floating-point",
    "libm-math",
    "fixed-point",
    "cordic-math",
    "integer-math",
];

/// The names of scenarios.txt that the enabled backend runs. The format is the
/// one of ../compare.sh: a name and, optionally, the only backend that has it.
fn names(list: &str) -> Vec<&str> {
    let mut seen = BTreeSet::new();
    let mut names = Vec::new();
    for line in list.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let (name, only) = match words[..] {
            [] => continue,
            [name] => (name, None),
            [name, only] => (name, Some(only)),
            _ => panic!("scenarios.txt: more than two words: {line}"),
        };
        assert!(seen.insert(name), "scenarios.txt: {name} is listed twice");
        if let Some(only) = only {
            assert!(
                BACKENDS.contains(&only),
                "scenarios.txt: no such backend: {line}"
            );
            let feature = only.to_uppercase().replace('-', "_");
            if env::var_os(format!("CARGO_FEATURE_{feature}")).is_none() {
                continue;
            }
        }
        names.push(name);
    }
    assert!(!names.is_empty(), "scenarios.txt names no scenario");
    names
}

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::copy("memory.x", out.join("memory.x")).unwrap();

    let list = fs::read_to_string("scenarios.txt").unwrap();
    let names = names(&list);
    let code = format!("const NAMES: [&str; {}] = {names:?};\n", names.len());
    fs::write(out.join("names.rs"), code).unwrap();

    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=scenarios.txt");
    println!("cargo:rerun-if-changed=build.rs");
}
