fn main() {
    // esp-hal's linker scripts; keep this the last linker argument.
    println!("cargo:rustc-link-arg=-Tlinkall.x");
}
