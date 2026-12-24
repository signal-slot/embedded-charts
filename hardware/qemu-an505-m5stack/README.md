# Core Basic command set on an emulated Cortex-M33

Runs [chart-bench](../chart-bench/README.md)'s `m5stack-core-basic` commands
on QEMU `mps2-an505` and compares the lines with the host reference built from
the same commit, so the Core Basic checksums are checked on a small `no_std`
processor before a board is flashed. [`../qemu-an505`](../qemu-an505) does the
same for the FRDM-MCXA153 command set.

**This is not the board's processor.** The M5Stack Core Basic has an Xtensa
ESP32; the image here is `thumbv8m.main-none-eabi` (Cortex-M33). A pass shows
that 32-bit `no_std` code, without an allocator, makes the same draw calls as
the host. It says nothing about the Xtensa compiler back end, the ESP32, its
panel or the firmware around chart-bench, and it gives no timings. It is not
an on-board result.

## Run

```sh
hardware/qemu-an505-m5stack/check.sh             # compare
hardware/qemu-an505-m5stack/check.sh --selftest  # prove the check can fail
```

Needs `qemu-system-arm` (machine `mps2-an505`) and the Rust target
`thumbv8m.main-none-eabi` (`rustup target add thumbv8m.main-none-eabi`).
`QEMU_SYSTEM_ARM`, `QEMU_TIMEOUT` (seconds, default 60) and
`CARGO_TARGET_DIR` (for the image) are honoured.

## What is compared

The image runs the commands in `COMMANDS` (`src/main.rs`): `std`, then one
`run` each for line, bar and pie with non-default parameters. Its backend is
`floating-point`, as in the firmware.

The target is chart-bench's `NullTarget`: the 320x240 Rgb565 frame does not
fit a small RAM, and the board has no frame buffer either. So `draw=`, the
checksum of the draw calls, is compared, and `fnv=` and `lit=` are `-`.

For each command the `READY` banner, every `RUN` line and `END` are compared
whole, except the values of `cycles=`, `us=` and `stack=`. The script also
fails if one of the four kinds of command is missing, if a command does not
draw on the host (`ERR` or `ok=0`), on a panic and on a timeout.
`--selftest` puts a stand-in for QEMU in front of it that changes a `draw=`
value, drops a line, drops a command or never ends.

No CI workflow runs this check.
