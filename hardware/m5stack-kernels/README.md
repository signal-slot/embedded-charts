# Kernel checksums of the M5Stack firmware

The [M5Stack Core Basic firmware](../m5stack-core-basic) prints a checksum
`fnv=` for every run of its kernel scenarios `k_sqrt`, `k_sin`, `k_cos`,
`k_line` and `k_rect`. This directory compares those checksums with values
computed on the host.

| File | Content |
|---|---|
| `expected.txt` | the 17 variants and their checksums |
| `commands.txt` | firmware commands that run all 17, twice each |
| `compare.sh` | compares a serial log with `expected.txt` |
| `compare-selftest.sh` | self-test of `compare.sh` (needs no board and no toolchain) |

The values are **computed on the host, not measured on a board**, and are valid
only for the `floating-point` math backend, the default. A match says that the
firmware computes what the host computes from the same source. It does not say
that the source is right, and it says nothing about time: `us=` is ignored.

## Use

1. Start the firmware and record its serial output, from the `READY` line on.
2. Send the lines of `commands.txt` in order, **one at a time, each after the
   `END` line of the one before**. Do not paste or pipe the file in one go: the
   firmware only has a small receive buffer. Settings stay on until changed, so
   keep the order.
3. Compare:

   ```sh
   hardware/m5stack-kernels/compare.sh serial.log
   ```

It prints `MATCH`, `DIFF` or `MISSING` per variant (`UNKNOWN` for a kernel
`RUN` line that `expected.txt` does not list) and a summary such as
`kernels: 17 match, 0 bad (0 missing)`. Every `RUN` line of a variant must
match, not only the last one.

Exit code 0: all 17 present and equal. 1: a difference, a missing or an unknown
variant. 2: wrong arguments, an unreadable file, or a `READY` line that names
another backend. A log without a `READY` line is compared with a warning.

## Regenerate the values

Only after an intended change of a kernel, of `ESP32Platform`,
`GenericPlatform`, `TFTRenderer`, the math backend or their dependencies. A
difference you did not expect is a finding, not a reason to regenerate.

The steps build the kernel code of
[`switches.rs`](../m5stack-core-basic/src/switches.rs), unchanged, for the host.
`ESP32Platform` is compiled only for Xtensa and in the library's own tests, so
they remove that condition **in a copy** under `target/`; the repository's
sources stay as they are. The copy is of `HEAD`, so commit the change first.

Run in the repository root, in `bash`:

```sh
W=$PWD/target/kernel-host
S=hardware/m5stack-core-basic/src/switches.rs
rm -rf "$W" && mkdir -p "$W/repo" "$W/harness/src"
git archive HEAD | tar -x -C "$W/repo"
sed -i '/^#\[cfg(any(target_arch = "xtensa", test))\]$/d' "$W/repo/src/platform/mod.rs"
cp hardware/m5stack-core-basic/Cargo.lock "$W/harness/Cargo.lock"
cat >"$W/harness/Cargo.toml" <<'END'
[package]
name = "kernel-host"
version = "0.0.0"
edition = "2021"
[dependencies]
chart-bench = { path = "../repo/hardware/chart-bench", default-features = false, features = ["floating-point"] }
embedded-charts = { path = "../repo", default-features = false }
embedded-graphics = { version = "0.8", default-features = false }
[workspace]
END
{
cat <<'END'
use chart_bench::{Fnv1a, NullTarget};
use core::convert::Infallible;
use embedded_charts::data::Point2D;
use embedded_charts::math::Math;
use embedded_charts::platform::esp32::ESP32Platform;
use embedded_charts::platform::{GenericPlatform, PlatformOptimized};
use embedded_charts::render::{OptimizedRenderer, TFTRenderer};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scn { KSqrt, KSin, KCos, KLine, KRect }
END
grep -E '^const (KERNEL_N|LINES|RECTS|KCOLOR)' "$S"
sed -n '/^\/\/ -* pixel hash$/,/^\/\/ -* session$/p' "$S"
cat <<'END'
#[derive(Clone, Copy)]
enum Plat { Native, Generic, Math }

fn main() {
    use Plat::*;
    assert_eq!(chart_bench::BACKEND, "floating-point");
    for (name, s) in [("k_sqrt", Scn::KSqrt), ("k_sin", Scn::KSin), ("k_cos", Scn::KCos), ("k_line", Scn::KLine), ("k_rect", Scn::KRect)] {
        let shape = matches!(s, Scn::KLine | Scn::KRect);
        for (pn, p) in [("native", Native), ("generic", Generic), ("math", Math)] {
            let mut hash = Fnv1a::new();
            match (shape, p) {
                (true, Native) => shapes_platform::<ESP32Platform>(s, &mut hash),
                (true, Generic) => shapes_platform::<GenericPlatform>(s, &mut hash),
                (true, Math) => shapes_math(s, &mut hash),
                (false, Native) => scalar_platform::<ESP32Platform>(s, &mut hash),
                (false, Generic) => scalar_platform::<GenericPlatform>(s, &mut hash),
                (false, Math) => scalar_math(s, &mut hash),
            }
            let r = if shape { "none" } else { "-" };
            println!("scn={name} platform={pn} renderer={r} fnv={:08x}", hash.value());
        }
        if shape {
            let mut hash = Fnv1a::new();
            shapes_tft(s, &mut hash);
            println!("scn={name} platform=- renderer=tft fnv={:08x}", hash.value());
        }
    }
}
END
} >"$W/harness/src/main.rs"
(cd "$W/harness" && CARGO_TARGET_DIR="$W/target" cargo run --release) >"$W/values" &&
{ grep '^#' hardware/m5stack-kernels/expected.txt; cat "$W/values"; } >"$W/expected.txt" &&
cp "$W/expected.txt" hardware/m5stack-kernels/expected.txt
git diff hardware/m5stack-kernels/expected.txt
rm -rf "$W"
```

Then run `bash hardware/m5stack-kernels/compare-selftest.sh` and, if the
toolchain is at hand, compare a log of the rebuilt firmware.

The steps repeat what `Switches::run_once` in `switches.rs` dispatches and take
the code between its `pixel hash` and `session` comments. A new kernel or
variant, or a moved helper, needs the same change here, in `commands.txt` and,
for the count of 17, in `compare-selftest.sh`.
