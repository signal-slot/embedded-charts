# msrv-images

Builds the board and emulator images with one Rust toolchain, by default 1.88.0
(`rust-version` in the root `Cargo.toml`), and fails if one of them is empty.

Cargo 1.88.0 silently ignores a quoted target table in `.cargo/config.toml`
whose name contains a dot, such as `[target."thumbv8m.main-none-eabi"]`. If the
linker script was named there, the build succeeds and the image has no code.
Use a `cfg()` table or `build.rs` instead.

## Usage

```sh
export TMPDIR=/some/directory/on/disk        # outside the repository
rustup target add --toolchain 1.88.0 thumbv6m-none-eabi thumbv7em-none-eabihf \
    thumbv8m.main-none-eabi thumbv8m.main-none-eabihf riscv32imac-unknown-none-elf

hardware/msrv-images/check.sh                # 1.88.0
hardware/msrv-images/check.sh stable
hardware/msrv-images/check.sh --self-test    # takes a toolchain too
```

Needs `cargo`, `rustup`, `git`, `tar` and `readelf` (binutils). A full run
builds in fresh directories under `TMPDIR`, from a copy of the working tree
without `.git` and `target` directories, and took about 10 minutes on 4 cores.

Each image needs code, and:

- Arm: a `.vector_table` of at least 8 bytes, and the entry point at `Reset`.
- RISC-V: the entry point at `_start`. There is no vector table to look for.

The table gives the bytes of code, read-only data, data and bss of each image.
No sizes are stored and none is compared. A complete image is not an on-board
result, and nothing here runs an image.

`--self-test` shows that an empty image, a wrong reset entry, a failed build and
a missing crate are each reported as a failure, and that a corrected FRDM crate
is tested as it is.

## What is built

The list is `IMAGES` in `check.sh`: the three `hardware/qemu-an505*` crates,
`hardware/frdm-mcxa153` (default and `shield`), `hardware/qemu-frdm-firmware`,
`tests/no-alloc-link` and the image crates under `tests/no-std-run`, including
those in `findings/`. A new image crate has to be added to the list; the check
does not find it by itself. Each crate is built with one maths backend
(floating-point) and, where its check script has image variants, only the
default one.

Left out: `hardware/m5stack-core-basic`, `tests/no-std-run/esp32-sweeps` and the
Xtensa image of `tests/no-alloc-link`. The ESP32 needs another toolchain.

## Exit status

| Status | Meaning |
| --- | --- |
| 0 | every image is complete (`--self-test`: every fault was reported) |
| 1 | a failed build, an incomplete image, a missing crate or a stale patch (`--self-test`: a case failed) |
| 2 | wrong usage, or a tool, toolchain or target is missing |

## The FRDM patch

`hardware/frdm-mcxa153` and `hardware/qemu-frdm-firmware` still have the quoted
table. Their images are not empty with 1.88.0, because their `build.rs` passes
`-Tlink.x`, but cargo 1.88.0 drops `-inline-threshold=75` and, in the firmware
crate, the `probe-rs` runner, so `cargo +1.88.0 run` tries to execute the image
on the host. While a crate has the table, `check.sh` reports a `KNOWN FAULT`
and applies `frdm-linker.patch` to its copy. To correct the crates:

```sh
git apply hardware/msrv-images/frdm-linker.patch
```

After that, `check.sh` tests the crates as they are, and the patch can be
deleted. If a crate still has the table and the patch does not apply, the check
fails.

With 1.88.0 the flag makes the images slightly larger, not smaller (default
firmware image: 740 bytes more code). The much larger size of the 1.88.0 image
compared with stable is not caused by the dropped flag. Stable sizes do not
change.
