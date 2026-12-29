# Allocator-free link guard

This crate builds `embedded-charts` into bare-metal programs that have no global
allocator (issue #50). If `alloc` gets into the build, the build fails.

It is a standalone crate. Run every command below in this directory. Cargo reads
`.cargo/config.toml` from the current directory, and that file passes the linker
script. Built from elsewhere, an ARM image links but is empty.

## What it proves

- The guard binaries build and link for the target with no global allocator.
- The library APIs that the binaries call can be used in such a program.
- The coverage check shows that code from the required modules is still in the
  linked images.

## What it does not prove

- **It never runs anything.** It says nothing about results, pixels, panics or
  stack use. [`../no-std-run/`](../no-std-run/README.md) runs code on emulators.
- It does not cover features that need `std` or `alloc`, such as
  `AxisScale::Custom`.
- A module name in the coverage check does not mean that every function of that
  module is called.
- It links release builds only.

## Setup

```sh
rustup target add thumbv6m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabi riscv32imac-unknown-none-elf
```

The symbol checks also need `llvm-nm`, `rust-nm` or `nm`.

Unset `RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS` and `CARGO_TARGET_DIR` before you
use `cargo` or `check-coverage.sh`. The first two replace the linker arguments.
The third moves the images away from where `check-coverage.sh` looks.

## Build

```sh
cargo build --release --target thumbv6m-none-eabi
cargo build --release --target thumbv6m-none-eabi --bin ring_buffer
```

Without `--target`, the target is `thumbv6m-none-eabi`. A warning about an
unused `cortex-m` dependency does not matter here.

## Which binary covers what

`src/main.rs` (the binary `no-alloc-link`) draws the basic path: line, heatmap,
box plot, error bars, interaction, gauge, scatter, stacked bars and lines,
curve, axes, grid and a legend.

`src/common.rs` is not a binary. All binaries include it. It has the panic
handler, a small 1-bit frame buffer and an `Rgb565` checksum target.

| File in `src/bin/` | Public API it calls |
| --- | --- |
| `aa_smooth.rs` | anti-aliased line, pie and scatter charts, `render::aa`, curve charts with every interpolation type (`floating-point` only) |
| `aggregation.rs` | `data::aggregation`: every strategy, group statistics, LTTB and uniform downsampling |
| `animations.rs` | animated charts, animators, easing, progress types, interpolation |
| `axes_grid.rs` | axis builders and presets, ranges, tick generators, grid builders, presets and `GridSystem` |
| `axis_scales.rs` | `axes::scale`: linear, logarithmic and `CustomScale`, also through `AxisScale` |
| `color_theme.rs` | colour palettes and themes |
| `custom_dashboard.rs` | `CustomChart` (builder only), dashboard layouts, `layout` |
| `fills.rs` | linear and radial gradients, pattern fills |
| `fluent_errors.rs` | `fluent` builders and `fluent::quick`, `Display` and `Debug` of the error types |
| `legends.rs` | legend builders, types, positions, styles and renderers |
| `pie_bar.rs` | pie, donut, bar (both orientations) and animated bar charts |
| `platform_render.rs` | `platform` kernels, `render::optimized` display renderers, `render` renderers, clipping, primitives and text |
| `prelude.rs` | a line and a bar chart using only `embedded_charts::prelude` from the library |
| `ring_buffer.rs` | `data::ring_buffer`: every overflow mode, events, bounds |
| `series_time.rs` | data series, points, bounds, chart layout, `time` providers |
| `streaming.rs` | `data::streaming`: buffer, source, pipeline, chart manager |

## Scripts

Exit status 0 means passed. Any other status means failed or not run.

The nightly (`scripts/ci/nightly.sh`) runs `check-coverage-selftest.sh`,
`check-backends.sh`, `check-backends-selftest.sh` and `check-negative.sh`; only
the weekly set (Mondays or by hand) gives the first one `--all`. It also runs
`check-coverage.sh` for `thumbv7m-none-eabi` and `riscv32imc-unknown-none-elf`.

### `check-coverage.sh`: are the modules still in the images?

```sh
bash ./check-coverage.sh thumbv6m-none-eabi
bash ./check-coverage.sh --list thumbv6m-none-eabi
bash ./check-coverage.sh
```

It builds the default backend (`floating-point`) and reads the symbols of all
binaries together. It fails if a required module or symbol name is nowhere.
The lists are `REQUIRED_MODULES` and `REQUIRED_SYMBOLS` in the script. The
comment above them says which modules cannot be listed, and why. A module that
is inlined away on one target only stays listed, and `INLINED_ON` excuses it for
that target, with the reason. `--list` prints each entry as found, missing or
inlined. With no target it checks the four targets of Setup.

The gate (`scripts/ci/gate.sh`, "no-allocator link") builds the guard and
runs this script.

### `check-coverage-selftest.sh`: can the coverage check fail?

```sh
bash ./check-coverage-selftest.sh
bash ./check-coverage-selftest.sh thumbv6m-none-eabi
bash ./check-coverage-selftest.sh --all
```

In a copy of the crate, it removes one binary at a time. The coverage check must
then fail and name the module or symbol given in `CASES`. Not every binary has a
case. The default target is `thumbv6m-none-eabi`. `--all` means the four targets.
It stops at the first target where the check fails with all binaries present.

### `check-backends.sh`: do the other maths backends link?

```sh
bash ./check-backends.sh thumbv6m-none-eabi
bash ./check-backends.sh integer-math thumbv6m-none-eabi
JOBS=2 bash ./check-backends.sh thumbv6m-none-eabi
bash ./check-backends.sh
```

It builds with `libm-math`, `fixed-point`, `integer-math` and `cordic-math`, one
at a time, without `floating-point`. With no arguments it does all four on all
four targets. `JOBS` sets how many backends build at once. For each build:

- `cargo tree` must show that only the chosen backend is on;
- every binary in `REQUIRED_BINS` must be built anew and have a `main` symbol
  (so it is not an empty image), and no other binary may appear.

It also fails if `src/bin/`, the features in `Cargo.toml` or the targets in
`.cargo/config.toml` have something that its lists lack. `aa_smooth` is left
out, because it needs `floating-point`. This script does not check module
symbols. Images and logs are in `target/backends/`.

### `check-backends-selftest.sh`: can the backend check fail?

```sh
bash ./check-backends-selftest.sh
```

It copies the repository, puts in one fault at a time and expects
`check-backends.sh` to fail. The faults include empty images, two backends on
and a missing or unlisted binary. It also checks that `RUSTFLAGS` in the
environment does no harm. It uses `integer-math` on `thumbv6m-none-eabi` and
takes no arguments.

### `check-negative.sh`: does an allocation really break the link?

```sh
bash ./check-negative.sh thumbv6m-none-eabi
KEEP=1 bash ./check-negative.sh thumbv6m-none-eabi
bash ./check-negative.sh
```

It needs `TMPDIR` to be set. In copies of the crate, it builds three cases:

| Case | Expected |
| --- | --- |
| `unchanged` | links |
| `alloc-use`: library feature `alloc` on, plus a binary that uses `Box` | fails, and the missing allocator is the only error |
| `alloc-only`: feature `alloc` on, nothing uses it | printed as a `note`; a link or the allocator error is accepted |

Today `alloc-only` does not link either. So the feature alone trips the guard.
With no arguments it checks `thumbv6m-none-eabi` and
`riscv32imac-unknown-none-elf`. `KEEP=1` keeps the copies and logs.

### `check-xtensa.sh`: the same guard for the ESP32

```sh
. ~/export-esp.sh
bash ./check-xtensa.sh
bash ./check-xtensa.sh --selftest
```

This one is optional. It needs the `esp` toolchain (install it with `espup`).
Exit status 2 means that it did not run.

It builds every binary for `xtensa-esp32-none-elf`. Each image must have code
and `embedded_charts` symbols, and `platform_render` must have `platform::esp32`
symbols. Then it adds a `Box` to a copy of `src/main.rs`, which must break the
link. `--selftest` runs something else: it shows that the script reports an
empty image and a missing binary.

## Add a binary for a new module

1. Create `src/bin/<name>.rs`, as one file. Cargo and the scripts find it there.

   ```rust
   //! No-alloc link guard: what this binary calls.
   #![no_std]
   #![no_main]

   #[path = "../common.rs"]
   mod common;

   use core::hint::black_box;

   #[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
   #[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
   fn main() -> ! {
       // Call the new API with black_box inputs and keep the results alive.
       black_box(0u32);
       loop {
           core::hint::spin_loop();
       }
   }
   ```

2. Call only public API. Pass inputs through `black_box`, and use the results
   (draw into a `common` target, or `black_box` a checksum). Otherwise the
   compiler may remove the calls.
3. If the module is behind a library feature, add the feature to the
   `embedded-charts` dependency in `Cargo.toml`. Do not add `std`, `alloc`,
   `capture`, `no_std`, `anti-aliasing` or `smooth-curves` there. The last three
   are already in the `floating-point` feature of this crate.
4. Add the name to `REQUIRED_BINS` in `check-backends.sh`. Without it that
   script fails. A binary that needs `floating-point` also needs a `[[bin]]`
   entry with `required-features` in `Cargo.toml`, and `check-backends.sh` must
   be told to skip it, as it skips `aa_smooth`.
5. Add the module to `REQUIRED_MODULES` in `check-coverage.sh`. If another
   binary already provides the module, the check cannot see yours go away. Then
   add a symbol name that only your binary has to `REQUIRED_SYMBOLS`.
6. Add a line to `CASES` in `check-coverage-selftest.sh`: your binary, and one
   module or symbol that must be missing without it.
7. Add the binary to the table above.
8. Run `check-coverage.sh`, `check-coverage-selftest.sh --all` and
   `check-backends.sh`.

## Read a failure

### Missing allocator

```text
error: no global memory allocator found but one is required
```

Something brought `alloc` into the build. Do not add an allocator to the guard.
Look for a new `extern crate alloc`, a dependency that uses `alloc`, or a change
that turns on the `alloc` or `std` feature. This shows the features that are on:

```sh
cargo tree --target thumbv6m-none-eabi -e features -i embedded-charts
```

The error does not depend on optimisation or on which code is called.

### Missing module or symbol

```text
FAIL <target>: no symbols for module(s) or name(s): ...
```

The build worked, but the coverage check found no symbol. Check in this order:

1. **Nearly everything is missing.** The images are empty or are not where the
   script looks. See Setup.
2. **The calls are gone.** A binary was removed or changed, or its inputs are no
   longer hidden by `black_box`, so the code was optimised away.
3. **The module is inlined away.** The calls are still there, but the compiler
   merged the code into its caller, so no symbol has the module's name. This can
   follow a change in the library or a new compiler, and on one target only.

To look for a module in one binary:

```sh
cargo build --release --target thumbv6m-none-eabi
nm -C target/thumbv6m-none-eabi/release/aggregation | grep 'embedded_charts::data::aggregation::'
```

For an inlined module, keep one call out of line in the binary, for example
through a `black_box` function pointer (see `fills.rs` and `fluent_errors.rs`).
Check all four targets. If no call can keep a symbol on one target, add the
module and that target to `INLINED_ON` in `check-coverage.sh`, with the reason.
If none can on any target, take the entry out of the list and add it to the
"Not listed" comment there, with the reason. A missing symbol alone does not
show that coverage was lost. Check the source of the binary before you decide.
